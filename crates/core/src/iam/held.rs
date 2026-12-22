use super::Iam;
use super::catalogue::{self, RoleDef};
use super::model::{Kind, Ladder, Resource};
use crate::{Error, Result};

#[derive(Clone, Copy, Debug)]
pub struct Held {
    pub role: Option<&'static RoleDef>,
    pub container: Option<Resource>,
    pub bits: Option<i32>,
}

impl Held {
    pub const NONE: Self = Self {
        role: None,
        container: None,
        bits: None,
    };

    pub fn wiki(rank: i32, space: i64) -> Self {
        Self {
            role: catalogue::role_at(Ladder::Wiki, rank),
            container: Some(Resource::space(space)),
            bits: None,
        }
    }

    pub fn project(level: i32) -> Self {
        Self {
            role: catalogue::role_at(Ladder::Projects, level),
            container: None,
            bits: None,
        }
    }

    pub fn at(ladder: Ladder, level: i32, container: Option<Resource>) -> Self {
        Self {
            role: catalogue::role_at(ladder, level),
            container,
            bits: None,
        }
    }

    pub fn site(is_admin: bool) -> Self {
        let level = if is_admin { 2 } else { 1 };
        Self {
            role: catalogue::role_at(Ladder::Site, level),
            container: None,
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
            container: None,
            bits: Some(bits),
        }
    }
}

impl Iam {
    pub async fn held(&self, user: i64, resource: Resource) -> Result<Held> {
        self.counters().lookup();
        match resource.kind {
            Kind::System => self.held_site(user).await,
            Kind::Space => {
                let rank: i32 = sqlx::query_scalar("SELECT wiki_space_role($1, $2)")
                    .bind(resource.id)
                    .bind(user)
                    .fetch_one(&self.db)
                    .await?;
                Ok(Held::wiki(rank, resource.id))
            }
            Kind::Page => self.held_page(user, resource.id).await,
            Kind::Project => {
                let level: i32 = sqlx::query_scalar("SELECT project_role($1, $2)")
                    .bind(user)
                    .bind(resource.id)
                    .fetch_one(&self.db)
                    .await?;
                Ok(Held::project(level))
            }
            Kind::Node => {
                let bits: Option<i32> = sqlx::query_scalar(
                    "SELECT CASE WHEN owner_id = $1 THEN 31 ELSE share_bits($1, id, $2) END FROM nodes WHERE id = $3",
                )
                .bind(user)
                .bind(crate::secret::unix_now())
                .bind(resource.id)
                .fetch_optional(&self.db)
                .await?;
                Ok(Held::files(bits.unwrap_or(0)))
            }
            Kind::Collection => {
                let level = crate::collections::level_of(&self.db, resource.id, user).await?;
                Ok(Held::at(Ladder::Collections, level, None))
            }
            Kind::Call => {
                let owner: Option<i64> =
                    sqlx::query_scalar("SELECT owner_id FROM call_rooms WHERE id = $1")
                        .bind(resource.id)
                        .fetch_optional(&self.db)
                        .await?;
                Ok(if owner == Some(user) {
                    Held::at(Ladder::Calls, 2, None)
                } else {
                    Held::NONE
                })
            }
            Kind::Room | Kind::Mailbox | Kind::Plugin => Err(Error::invalid(
                "resource",
                "this app supplies its grants itself and checks through require_held",
            )),
        }
    }

    async fn held_site(&self, user: i64) -> Result<Held> {
        let admin: Option<bool> = sqlx::query_scalar("SELECT is_admin FROM users WHERE id = $1")
            .bind(user)
            .fetch_optional(&self.db)
            .await?;
        Ok(admin.map_or(Held::NONE, Held::site))
    }

    async fn held_page(&self, user: i64, page: i64) -> Result<Held> {
        let found: Option<(i64, Option<i32>)> =
            sqlx::query_as("SELECT space_id, wiki_page_role(id, $2) FROM wiki_pages WHERE id = $1")
                .bind(page)
                .bind(user)
                .fetch_optional(&self.db)
                .await?;
        Ok(match found {
            Some((space, rank)) => Held::wiki(rank.unwrap_or(0), space),
            None => Held::NONE,
        })
    }
}
