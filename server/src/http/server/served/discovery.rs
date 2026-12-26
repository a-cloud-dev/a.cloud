use std::collections::HashMap;

use acloud_core::plugins::{self, DEFAULT_COMPONENT_SCOPE, PrincipalClaim};
use acloud_core::users::User;
use acloud_nextcloud::dav::{Claimed, Discovery};
use axum::http::request::Parts;

use super::Served;
use crate::services::component_runtime::ComponentRuntime;

impl Discovery for Served {
    fn claims<'a>(&'a self, user: &'a User, parts: &'a Parts) -> Claimed<'a> {
        Box::pin(self.open_claims(user, parts))
    }
}

impl Served {
    async fn claims(&self) -> Result<Vec<PrincipalClaim>, acloud_base::Error> {
        let mut c = self.cloud.connection().await?;
        plugins::principal_claims(&mut c, DEFAULT_COMPONENT_SCOPE).await
    }

    async fn open_claims(&self, user: &User, parts: &Parts) -> Vec<PrincipalClaim> {
        let claims = match self.claims().await {
            Ok(claims) if claims.is_empty() => return claims,
            Ok(claims) => claims,
            Err(error) => {
                tracing::error!(%error, "cannot read what apps add to a principal");
                return Vec::new();
            }
        };
        let Ok(caller) = self.caller(parts, user.id).await else {
            return Vec::new();
        };
        let runtime = self.app.resolve::<ComponentRuntime>().await;
        let Ok(flight) = runtime.flight().await else {
            return Vec::new();
        };
        let mut may = HashMap::new();
        for claim in &claims {
            if !may.contains_key(&claim.plugin) {
                let open = flight.may_serve(&claim.plugin, &caller).await;
                may.insert(claim.plugin.clone(), open);
            }
        }
        claims
            .into_iter()
            .filter(|claim| may.get(&claim.plugin) == Some(&true))
            .collect()
    }
}
