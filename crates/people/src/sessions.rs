use sqlx::{PgConnection, PgPool};

use crate::By;
use crate::identity::Step;
use crate::tokens::{EndedAccess, end_access_of};
use crate::users::Credentials;
use acloud_base::rights::commit_rights;
use acloud_base::secret::{random_token, unix_now};
use acloud_base::{Error, Result};

mod marks;

pub use marks::{mark_of, stays_listed_until};

const TOKEN_LENGTH: usize = 48;
const TOUCH_EVERY: i64 = 60;
const MAX_TEXT: usize = 300;
const IDLE_LIMIT: i64 = 30 * 86_400;

#[derive(Clone, Debug)]
pub struct SsoSession {
    pub provider_id: i64,
    pub issuer: String,
    pub subject: String,
    pub provider_sid: Option<String>,
    pub id_token_sealed: Option<String>,
}

#[derive(Clone, Debug)]
pub struct NewLoginSession {
    pub user_id: i64,
    pub method: String,
    pub ip: String,
    pub user_agent: String,
    pub sso: Option<SsoSession>,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct LoginSession {
    pub id: i64,
    pub method: String,
    pub ip: String,
    pub user_agent: String,
    pub created_at: i64,
    pub last_seen_at: i64,
    pub is_sso: bool,
}

#[derive(Clone, Debug, sqlx::FromRow)]
pub struct SessionEnd {
    pub provider_id: Option<i64>,
    pub id_token_sealed: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct ConnectedApp {
    pub id: i64,
    pub name: String,
    pub created_at: i64,
    pub last_used_at: Option<i64>,
    pub last_ip: Option<String>,
}

#[derive(sqlx::FromRow)]
pub struct Listed {
    session_id: i64,
    last_seen_at: i64,
    #[sqlx(flatten)]
    pub person: Credentials,
}

#[derive(Clone)]
pub struct LoginSessions {
    db: PgPool,
}

impl LoginSessions {
    pub const fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn create(&self, new: NewLoginSession) -> Result<String> {
        self.keep(new, None).await
    }

    pub async fn create_remembered(
        &self,
        new: NewLoginSession,
        remember_token: &str,
    ) -> Result<String> {
        self.keep(new, Some(remember_token)).await
    }

    async fn keep(&self, new: NewLoginSession, remember_token: Option<&str>) -> Result<String> {
        let token = random_token(TOKEN_LENGTH);
        let now = unix_now();
        let sso = new.sso.as_ref();
        let kept = sqlx::query(
            "WITH person AS (
               SELECT id FROM users
               WHERE id = $1 AND ($12::text IS NULL OR remember_token = $12) FOR SHARE)
             INSERT INTO login_sessions
               (user_id, token_hash, method, ip, user_agent, created_at, last_seen_at,
                provider_id, issuer, subject, provider_sid, id_token_sealed)
             SELECT id,$2,$3,$4,$5,$6,$6,$7,$8,$9,$10,$11 FROM person",
        )
        .bind(new.user_id)
        .bind(hash(&token).as_slice())
        .bind(clip(&new.method))
        .bind(clip(&new.ip))
        .bind(clip(&new.user_agent))
        .bind(now)
        .bind(sso.map(|sso| sso.provider_id))
        .bind(sso.map(|sso| sso.issuer.as_str()))
        .bind(sso.map(|sso| sso.subject.as_str()))
        .bind(sso.and_then(|sso| sso.provider_sid.as_deref()))
        .bind(sso.and_then(|sso| sso.id_token_sealed.as_deref()))
        .bind(remember_token)
        .execute(&self.db)
        .await?;
        if kept.rows_affected() == 0 {
            return Err(Error::Unauthorized);
        }
        Ok(token)
    }

    pub async fn touch(&self, user_id: i64, token: &str) -> Result<Option<i64>> {
        let listed = self.listed(token).await?;
        Ok(listed
            .filter(|listed| listed.person.user.id == user_id)
            .map(|listed| listed.session_id))
    }

    pub async fn listed(&self, token: &str) -> Result<Option<Listed>> {
        let now = unix_now();
        let found: Option<Listed> = sqlx::query_as(
            "SELECT s.id AS session_id, s.last_seen_at, u.*
             FROM login_sessions s JOIN users u ON u.id = s.user_id WHERE s.token_hash = $1",
        )
        .bind(hash(token).as_slice())
        .fetch_optional(&self.db)
        .await?;
        if let Some(listed) = &found
            && now - listed.last_seen_at >= TOUCH_EVERY
        {
            sqlx::query("UPDATE login_sessions SET last_seen_at = $2 WHERE id = $1")
                .bind(listed.session_id)
                .bind(now)
                .execute(&self.db)
                .await?;
        }
        Ok(found)
    }

    pub async fn stands(&self, user_id: i64, token: &str) -> Result<bool> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM login_sessions s JOIN users u ON u.id = s.user_id
             WHERE s.token_hash = $1 AND s.user_id = $2 AND NOT u.is_disabled)",
        )
        .bind(hash(token).as_slice())
        .bind(user_id)
        .fetch_one(&self.db)
        .await?)
    }

    pub async fn list(&self, user_id: i64) -> Result<Vec<LoginSession>> {
        Ok(sqlx::query_as(
            "SELECT id, method, ip, user_agent, created_at, last_seen_at, provider_id IS NOT NULL AS is_sso
             FROM login_sessions WHERE user_id = $1 ORDER BY last_seen_at DESC, id DESC",
        )
        .bind(user_id)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn end(&self, user_id: i64, id: i64) -> Result<()> {
        let mut tx = self.db.begin().await?;
        end_one(&mut tx, user_id, id).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn end_others(&self, user_id: i64, keep_id: Option<i64>) -> Result<u64> {
        let mut tx = self.db.begin().await?;
        let ended = end_but(&mut tx, user_id, keep_id).await?;
        tx.commit().await?;
        Ok(ended)
    }

    pub async fn end_of(&self, by: &By<'_>, user_id: i64, id: i64) -> Result<()> {
        let (mut tx, _) = by.begin_administering(&self.db).await?;
        end_one(&mut tx, user_id, id).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn end_others_of(&self, by: &By<'_>, user_id: i64) -> Result<u64> {
        let (mut tx, _) = by.begin_administering(&self.db).await?;
        let ended = end_but(&mut tx, user_id, None).await?;
        tx.commit().await?;
        Ok(ended)
    }

    pub async fn end_for_subject(
        &self,
        issuer: &str,
        subject: Option<&str>,
        provider_sid: Option<&str>,
    ) -> Result<u64> {
        let mut tx = self.db.begin().await?;
        let people: Vec<i64> = sqlx::query_scalar(
            "SELECT DISTINCT user_id FROM login_sessions WHERE issuer = $1
               AND ($2::text IS NULL OR subject = $2)
               AND ($3::text IS NULL OR provider_sid = $3)",
        )
        .bind(issuer)
        .bind(subject)
        .bind(provider_sid)
        .fetch_all(&mut *tx)
        .await?;
        end_what_remembers(&mut tx, &people).await?;
        let removed = sqlx::query(
            "DELETE FROM login_sessions WHERE issuer = $1
               AND ($2::text IS NULL OR subject = $2)
               AND ($3::text IS NULL OR provider_sid = $3)",
        )
        .bind(issuer)
        .bind(subject)
        .bind(provider_sid)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "DELETE FROM sign_in_steps WHERE kind = $4 AND content #>> '{sso,issuer}' = $1
               AND ($2::text IS NULL OR content #>> '{sso,subject}' = $2)
               AND ($3::text IS NULL OR content #>> '{sso,provider_sid}' = $3)",
        )
        .bind(issuer)
        .bind(subject)
        .bind(provider_sid)
        .bind(Step::SecondFactor.name())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(removed.rows_affected())
    }

    pub async fn take(&self, user_id: i64, token: &str) -> Result<Option<SessionEnd>> {
        let ended: Option<SessionEnd> = sqlx::query_as(
            "DELETE FROM login_sessions WHERE token_hash = $1 AND user_id = $2
             RETURNING provider_id, id_token_sealed",
        )
        .bind(hash(token).as_slice())
        .bind(user_id)
        .fetch_optional(&self.db)
        .await?;
        Ok(ended)
    }

    pub async fn id_token_hint(&self, user_id: i64, id: i64) -> Result<Option<String>> {
        Ok(sqlx::query_scalar(
            "SELECT id_token_sealed FROM login_sessions WHERE id = $1 AND user_id = $2",
        )
        .bind(id)
        .bind(user_id)
        .fetch_optional(&self.db)
        .await?
        .flatten())
    }

    pub async fn apps(&self, user_id: i64) -> Result<Vec<ConnectedApp>> {
        Ok(sqlx::query_as(
            "SELECT id, name, created_at, last_used_at, last_ip FROM app_tokens
             WHERE user_id = $1 ORDER BY coalesce(last_used_at, created_at) DESC, id DESC",
        )
        .bind(user_id)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn end_all_apps(&self, user_id: i64) -> Result<u64> {
        let mut tx = self.db.begin().await?;
        let removed = sqlx::query("DELETE FROM app_tokens WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM agent_tokens WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        commit_rights(tx).await?;
        Ok(removed.rows_affected())
    }

    pub async fn prune_idle(&self) -> Result<u64> {
        let removed = sqlx::query("DELETE FROM login_sessions WHERE last_seen_at < $1")
            .bind(unix_now() - IDLE_LIMIT)
            .execute(&self.db)
            .await?;
        Ok(removed.rows_affected())
    }
}

pub async fn end_everyone_except(db: &PgPool, by: &By<'_>, keep_user: i64) -> Result<u64> {
    let (mut tx, _) = by.begin_administering(db).await?;
    let people: Vec<i64> = sqlx::query_scalar("SELECT id FROM users WHERE id <> $1 ORDER BY id")
        .bind(keep_user)
        .fetch_all(&mut *tx)
        .await?;
    end_what_remembers(&mut tx, &people).await?;
    let removed = sqlx::query("DELETE FROM login_sessions WHERE user_id <> $1")
        .bind(keep_user)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(removed.rows_affected())
}

async fn end_one(c: &mut PgConnection, user_id: i64, id: i64) -> Result<()> {
    end_what_remembers(c, &[user_id]).await?;
    let removed = sqlx::query("DELETE FROM login_sessions WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user_id)
        .execute(c)
        .await?;
    if removed.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

async fn end_but(c: &mut PgConnection, user_id: i64, keep_id: Option<i64>) -> Result<u64> {
    end_what_remembers(c, &[user_id]).await?;
    let removed = sqlx::query(
        "DELETE FROM login_sessions WHERE user_id = $1 AND ($2::bigint IS NULL OR id <> $2)",
    )
    .bind(user_id)
    .bind(keep_id)
    .execute(c)
    .await?;
    Ok(removed.rows_affected())
}

pub async fn end_all(c: &mut PgConnection, person: i64) -> Result<EndedAccess> {
    end_sign_ins(c, person).await?;
    end_access_of(c, person).await
}

pub async fn end_sign_ins(c: &mut PgConnection, person: i64) -> Result<()> {
    end_what_remembers(c, &[person]).await?;
    sqlx::query("DELETE FROM login_sessions WHERE user_id = $1")
        .bind(person)
        .execute(&mut *c)
        .await?;
    sqlx::query("DELETE FROM login_flows WHERE user_id = $1")
        .bind(person)
        .execute(c)
        .await?;
    Ok(())
}

pub async fn end_all_and_forget_keys(c: &mut PgConnection, person: i64) -> Result<()> {
    end_all(c, person).await?;
    sqlx::query("DELETE FROM agent_tokens WHERE user_id = $1")
        .bind(person)
        .execute(c)
        .await?;
    Ok(())
}

pub async fn end_what_remembers(conn: &mut PgConnection, people: &[i64]) -> Result<()> {
    sqlx::query("UPDATE users SET remember_token = NULL WHERE id = ANY($1)")
        .bind(people)
        .execute(&mut *conn)
        .await?;
    sqlx::query("DELETE FROM sign_in_steps WHERE user_id = ANY($1)")
        .bind(people)
        .execute(conn)
        .await?;
    Ok(())
}

fn hash(token: &str) -> [u8; 32] {
    acloud_base::secret::digest(token)
}

fn clip(text: &str) -> String {
    text.chars().take(MAX_TEXT).collect()
}
