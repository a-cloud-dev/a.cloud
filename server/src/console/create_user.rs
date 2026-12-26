use std::collections::BTreeMap;

use acloud_base::audit::{Event, Outcome};
use acloud_core::Cloud;
use acloud_core::users::{NewUser, User};
use laravel::console::{Console, clap, command};
use laravel::prelude::Inject;

#[derive(clap::Parser)]
#[command(
    name = "user:create",
    about = "Create a user, or the first administrator"
)]
pub(super) struct CreateUser {
    #[arg(help = "The login name")]
    username: String,
    #[arg(long, help = "Shown in the interface, defaults to the login name")]
    display_name: Option<String>,
    #[arg(long)]
    email: Option<String>,
    #[arg(long, help = "Make the user an administrator")]
    admin: bool,
    #[arg(long, help = "Asked for when left out")]
    password: Option<String>,
}

async fn note(cloud: &Cloud, user: &User) {
    let event = Event {
        actor_id: None,
        actor_name: "console".to_owned(),
        action: "admin.user.create".to_owned(),
        outcome: Outcome::Ok,
        object_type: "user".to_owned(),
        object_id: user.id.to_string(),
        object_label: user.username.clone(),
        ip: String::new(),
        user_agent: String::new(),
        details: BTreeMap::from([("isAdmin".to_owned(), user.is_admin.to_string())]),
    };
    if let Err(error) = acloud_base::audit::note(&cloud.base, event).await {
        tracing::error!(%error, "a user was created, but the audit does not say so");
    }
}

#[command]
impl CreateUser {
    async fn handle(self, cloud: Inject<Cloud>, console: &mut Console) -> laravel::Result<u8> {
        let password = match self.password {
            Some(password) => password,
            None => console.password("Password").await?,
        };
        let new = NewUser {
            display_name: self.display_name.unwrap_or_default(),
            username: self.username,
            email: self.email,
            password,
            is_admin: self.admin,
            quota_bytes: None,
        };
        match cloud
            .users
            .create(&acloud_core::iam::By::System("console"), new)
            .await
        {
            Ok(user) => {
                note(&cloud, &user).await;
                console.success(format!("User `{}` created.", user.username));
                Ok(0)
            }
            Err(error) => {
                console.error(error.to_string());
                Ok(1)
            }
        }
    }
}
