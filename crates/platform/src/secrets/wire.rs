use crate::OwnKeys;
use async_trait::async_trait;

use crate::capability::{About, Answer, Capability, Shown, Turn, calls};

calls! { pub(crate) enum SecretCall {
    "set" => Set { name: String, value: String, host: String },
    "set-mine" => SetMine { name: String, value: String, host: String },
    reading "is-set" => IsSet { name: String },
    "remove" => Remove { name: String },
    reading "sign-jwt" => SignJwt { name: String, claims: String },
    reading "sign" => Sign { name: String, content: Vec<u8> },
    "public-key" => PublicKey { name: String },
} }

pub(crate) struct Secrets {
    pub(crate) secrets: super::Secrets,
    pub(crate) keys: OwnKeys,
}

#[async_trait]
impl Capability for Secrets {
    const ABOUT: About = About {
        name: "secrets",
        wit: include_str!("../../wit/secrets.wit"),
    };
    type Call = SecretCall;

    async fn call(&self, turn: &mut Turn<'_>, call: SecretCall) -> Answer {
        let asking = turn.call;
        let said = match call {
            SecretCall::Set { name, value, host } => {
                turn.transaction.set_secret(&name, &value, &host).await?;
                None
            }
            SecretCall::SetMine { name, value, host } => {
                turn.transaction
                    .set_secret_of_person(&name, &value, &host)
                    .await?;
                None
            }
            SecretCall::IsSet { name } => Some(turn.transaction.has_secret(&name).await?.show()),
            SecretCall::Remove { name } => {
                turn.transaction.remove_secret(&name).await?;
                None
            }
            SecretCall::SignJwt { name, claims } => {
                Some(self.secrets.sign_jwt(asking, &name, &claims).await?.show())
            }
            SecretCall::Sign { name, content } => {
                *turn.answered = Some(self.keys.sign(asking, &name, content).await?);
                None
            }
            SecretCall::PublicKey { name } => Some(self.keys.public(asking, &name).await?.show()),
        };
        Ok(said)
    }
}
