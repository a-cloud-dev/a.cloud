use acloud_apps::{ArtifactRef, ComponentEdge};

use super::releases::{TestResult, World, spec};

pub const QUERY: &str = "vendor:data/query@1.0.0";
pub const STORE: &str = "vendor:data/store@1.0.0";

pub struct Chain {
    pub app: ArtifactRef,
    pub middle: ArtifactRef,
    pub base: ArtifactRef,
    pub query: ComponentEdge,
    pub store: ComponentEdge,
}

impl Chain {
    pub fn all(&self) -> [&ArtifactRef; 3] {
        [&self.app, &self.middle, &self.base]
    }
}

pub async fn chain(world: &World) -> TestResult<Chain> {
    let app = world.stage(spec("app").needs(QUERY)).await?;
    let middle = world
        .stage(spec("middle").offers(QUERY).needs(STORE))
        .await?;
    let base = world.stage(spec("base").offers(STORE)).await?;
    let query = world.approve(&app, QUERY, &middle).await?;
    let store = world.approve(&middle, STORE, &base).await?;
    Ok(Chain {
        app,
        middle,
        base,
        query,
        store,
    })
}
