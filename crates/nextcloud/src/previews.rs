use std::pin::Pin;

use acloud_files::Node;
use axum::http::HeaderMap;
use axum::response::Response;

pub type Painted<'a> = Pin<Box<dyn Future<Output = laravel::Result<Response>> + Send + 'a>>;

#[derive(Clone, Copy, Debug)]
pub struct Wanted<'a> {
    pub person: i64,
    pub node: &'a Node,
    pub size: u32,
    pub headers: &'a HeaderMap,
}

pub trait Previews: Send + Sync {
    fn can_paint(&self, node: &Node) -> bool;
    fn paint<'a>(&'a self, wanted: Wanted<'a>) -> Painted<'a>;
}
