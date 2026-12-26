use std::sync::Arc;

use acloud_core::Cloud;
use acloud_files::Node;
use acloud_nextcloud::{Painted, Previews, Wanted};

use super::{Thumbnails, Visitor};
use crate::http::handlers::file_thumbnails::{Rendition, thumbnail_response};
use crate::support::thumbnails::can_thumbnail;

pub struct ClientPreviews {
    pub cloud: Arc<Cloud>,
    pub thumbnails: Arc<Thumbnails>,
}

impl Previews for ClientPreviews {
    fn can_paint(&self, node: &Node) -> bool {
        node.content().is_ok() && can_thumbnail(&node.mime, node.size)
    }

    fn paint<'a>(&'a self, wanted: Wanted<'a>) -> Painted<'a> {
        Box::pin(async move {
            let rendition = Rendition {
                size: Some(wanted.size),
                v: None,
            };
            let by = (&*self.thumbnails, Visitor::Person(wanted.person));
            thumbnail_response(&self.cloud, by, wanted.node, &rendition, wanted.headers)
                .await
                .map_err(laravel::Error::from)
        })
    }
}
