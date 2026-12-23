use std::net::IpAddr;
use std::time::Instant;

use acloud_core::mail::MailChange;
use acloud_core::users::User;
use tokio::sync::{broadcast, watch};
use tokio::time::MissedTickBehavior;
use tokio_rustls::TlsAcceptor;

use super::command::Command;
use super::conn::{Conn, Next, RawRequest, ReadError};
use super::context::{ImapContext, IpSlot, UserSlot};
use super::gating::{Need, need, sync_plan};
use super::parse::parse_command;
use super::response::Reply;
use super::view::Selected;

#[derive(Clone, Copy, Debug, Default)]
pub struct Enabled {
    pub condstore: bool,
    pub qresync: bool,
    pub rev2: bool,
}

pub struct Account {
    pub user: User,
    pub token_id: i64,
    pub _slot: UserSlot,
}

pub enum Stop {
    Closed,
    Bye(String),
    Logout(Reply),
    FailThenBye(Reply),
}

impl From<std::io::Error> for Stop {
    fn from(_: std::io::Error) -> Self {
        Self::Closed
    }
}

impl From<ReadError> for Stop {
    fn from(error: ReadError) -> Self {
        match error {
            ReadError::Closed => Self::Closed,
            ReadError::Bye(text) => Self::Bye(text.to_owned()),
        }
    }
}

pub type Handled = Result<Reply, Stop>;

pub struct Connection {
    pub ctx: ImapContext,
    pub conn: Conn,
    pub peer: IpAddr,
    pub out: Vec<u8>,
    pub account: Option<Account>,
    pub selected: Option<Selected>,
    pub enabled: Enabled,
    pub failures: u32,
    pub changes: broadcast::Receiver<MailChange>,
    pub stop: watch::Receiver<bool>,
    pub ticker: tokio::time::Interval,
    window: (Instant, u32),
    revocations: (u64, Instant),
    _slot: IpSlot,
}

impl Connection {
    pub fn new(
        ctx: ImapContext,
        conn: Conn,
        peer: IpAddr,
        slot: IpSlot,
        stop: watch::Receiver<bool>,
    ) -> Self {
        let changes = ctx.hub.subscribe();
        let mut ticker = tokio::time::interval(ctx.limits.revocation_interval);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        Self {
            ctx,
            conn,
            peer,
            out: Vec::new(),
            account: None,
            selected: None,
            enabled: Enabled::default(),
            failures: 0,
            changes,
            stop,
            ticker,
            window: (Instant::now(), 0),
            revocations: (u64::MAX, Instant::now()),
            _slot: slot,
        }
    }

    pub fn user_id(&self) -> Option<i64> {
        self.account.as_ref().map(|account| account.user.id)
    }

    pub async fn run(mut self, acceptor: Option<TlsAcceptor>) {
        let outcome = self.session(acceptor.as_ref()).await;
        match outcome {
            Err(Stop::Bye(text)) => {
                self.out.extend_from_slice(
                    format!("* BYE {}\r\n", super::response::clean_text(&text)).as_bytes(),
                );
            }
            Err(Stop::FailThenBye(_) | Stop::Logout(_) | Stop::Closed) | Ok(()) => {}
        }
        let _ = self.conn.send(&mut self.out).await;
    }

    async fn session(&mut self, acceptor: Option<&TlsAcceptor>) -> Result<(), Stop> {
        let greeting = format!(
            "OK [CAPABILITY {}] a.cloud IMAP ready",
            self.capability_text()
        );
        self.out
            .extend_from_slice(format!("* {greeting}\r\n").as_bytes());
        self.conn.send(&mut self.out).await?;
        loop {
            match self.next_request().await? {
                Next::Rejected { tag, reply } => {
                    match tag {
                        Some(tag) => reply.write(&mut self.out, &tag),
                        None => reply.write_untagged(&mut self.out),
                    }
                    self.conn.send(&mut self.out).await?;
                }
                Next::Request(raw) => {
                    self.process(raw, acceptor).await?;
                }
            }
        }
    }

    async fn next_request(&mut self) -> Result<Next, Stop> {
        if self.conn.rbuf.is_empty() {
            self.wait_for_input().await?;
        }
        Ok(self.conn.read_request(self.account.is_some()).await?)
    }

    async fn wait_for_input(&mut self) -> Result<(), Stop> {
        let limit = if self.account.is_some() {
            self.ctx.limits.authenticated_timeout
        } else {
            self.ctx.limits.unauthenticated_timeout
        };
        let deadline = tokio::time::sleep(limit);
        tokio::pin!(deadline);
        loop {
            tokio::select! {
                read = self.conn.fill() => return Ok(read?),
                () = &mut deadline => return Err(Stop::Bye("idle timeout".to_owned())),
                _ = self.ticker.tick() => self.check_revocation().await?,
                _ = self.stop.changed() => return Err(Stop::Bye("server shutting down".to_owned())),
            }
        }
    }

    pub async fn check_revocation(&mut self) -> Result<(), Stop> {
        let Some(account) = &self.account else {
            return Ok(());
        };
        let tokens = &self.ctx.cloud.tokens;
        let seen = tokens.revocations();
        let (known, checked) = self.revocations;
        if known == seen && checked.elapsed() < self.ctx.limits.revocation_safety {
            return Ok(());
        }
        let checked = tokens
            .is_app_token_active(account.user.id, account.token_id)
            .await;
        self.revocations = (seen, Instant::now());
        match checked {
            Ok(true) => Ok(()),
            Ok(false) => Err(Stop::Bye("session revoked".to_owned())),
            Err(error) => {
                tracing::warn!(%error, "a session ends because its app password cannot be checked");
                Err(Stop::Bye("sign-in cannot be checked, try again".to_owned()))
            }
        }
    }

    fn count_request(&mut self) -> Result<(), Stop> {
        if self.window.0.elapsed().as_secs() >= 60 {
            self.window = (Instant::now(), 0);
        }
        self.window.1 += 1;
        if self.window.1 > self.ctx.limits.requests_per_minute {
            return Err(Stop::Bye("too many requests".to_owned()));
        }
        Ok(())
    }

    async fn process(
        &mut self,
        raw: RawRequest,
        acceptor: Option<&TlsAcceptor>,
    ) -> Result<(), Stop> {
        self.count_request()?;
        self.check_revocation().await?;
        let RawRequest {
            tag,
            tokens,
            permits,
        } = raw;
        let command = match parse_command(&tokens, &self.ctx.limits) {
            Ok(command) => command,
            Err(reply) => return self.write_tagged(&tag, &reply).await,
        };
        drop(tokens);
        let _held = permits;
        let reply = match self.state_check(&command) {
            Some(reply) => reply,
            None => {
                if matches!(command, Command::StartTls) {
                    return self.starttls(&tag, acceptor).await;
                }
                let plan = sync_plan(&command);
                if plan.before {
                    self.sync(true).await?;
                }
                let outcome = self.dispatch(&tag, command).await;
                if let (Ok(_), Some(allow_expunge)) = (&outcome, plan.after) {
                    self.sync(allow_expunge).await?;
                }
                match outcome {
                    Ok(reply) => reply,
                    Err(Stop::Logout(reply)) => {
                        self.out.extend_from_slice(b"* BYE logging out\r\n");
                        reply.write(&mut self.out, &tag);
                        self.conn.send(&mut self.out).await?;
                        return Err(Stop::Closed);
                    }
                    Err(Stop::FailThenBye(reply)) => {
                        self.write_tagged(&tag, &reply).await?;
                        return Err(Stop::Bye("too many authentication failures".to_owned()));
                    }
                    Err(other) => return Err(other),
                }
            }
        };
        self.write_tagged(&tag, &reply).await
    }

    fn state_check(&self, command: &Command) -> Option<Reply> {
        let authenticated = self.account.is_some();
        let invalid = |text: &str| Some(Reply::bad(text));
        match need(command) {
            Need::Any => None,
            Need::Unauthenticated if authenticated => invalid("already authenticated"),
            Need::Unauthenticated => None,
            Need::Authenticated if !authenticated => invalid("authenticate first"),
            Need::Authenticated => None,
            Need::Selected if self.selected.is_none() => invalid("no mailbox selected"),
            Need::Selected => None,
        }
    }

    pub async fn write_tagged(&mut self, tag: &str, reply: &Reply) -> Result<(), Stop> {
        reply.write(&mut self.out, tag);
        self.conn.send(&mut self.out).await?;
        Ok(())
    }

    async fn starttls(&mut self, tag: &str, acceptor: Option<&TlsAcceptor>) -> Result<(), Stop> {
        let allowed =
            self.ctx.mode == super::context::TlsMode::StartTls && !self.conn.stream.is_tls();
        let Some(acceptor) = acceptor.filter(|_| allowed) else {
            return self
                .write_tagged(tag, &Reply::bad("STARTTLS is not available"))
                .await;
        };
        self.write_tagged(tag, &Reply::ok("Begin TLS negotiation now"))
            .await?;
        self.conn.upgrade(acceptor).await?;
        Ok(())
    }
}
