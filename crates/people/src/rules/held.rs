use super::Iam;
use super::catalogue::{self, RoleDef};
use super::model::{Kind, Ladder, Resource};
use acloud_base::{Error, Result};

#[derive(Clone, Copy, Debug)]
pub struct Held {
    pub role: Option<&'static RoleDef>,
    pub bits: Option<i32>,
}

impl Held {
    pub const NONE: Self = Self {
        role: None,
        bits: None,
    };

    pub fn site(is_admin: bool) -> Self {
        let level = if is_admin { 2 } else { 1 };
        Self {
            role: catalogue::role_at(Ladder::Site, level),
            bits: None,
        }
    }

    pub fn files(bits: i32) -> Self {
        let level = match bits {
            0 => return Self::NONE,
            b if b & !1 == 0 => 1,
            b if b & !15 == 0 => 2,
            _ => 3,
        };
        Self {
            role: catalogue::role_at(Ladder::Files, level),
            bits: Some(bits),
        }
    }
}

impl Iam {
    pub async fn held(&self, user: i64, resource: Resource) -> Result<Held> {
        self.counters().lookup();
        match resource.kind {
            Kind::System => self.held_site(user).await,
            Kind::Node => {
                let mut c = self.db.connection().await?;
                let bits = self.targets.file_bits(&mut c, user, resource.id).await?;
                Ok(Held::files(bits))
            }
            Kind::Plugin => Err(Error::invalid(
                "resource",
                "this app supplies its grants itself and checks through require_held",
            )),
        }
    }

    async fn held_site(&self, user: i64) -> Result<Held> {
        let admin: Option<bool> = sqlx::query_scalar("SELECT is_admin FROM users WHERE id = $1")
            .bind(user)
            .fetch_optional(&mut *self.db.connection().await?)
            .await?;
        Ok(admin.map_or(Held::NONE, Held::site))
    }
}
