use std::sync::Arc;

use acloud_core::Cloud;
use acloud_core::users::User;
use axum::http::HeaderMap;
use axum::http::request::Parts;
use tokio::sync::OnceCell;

use crate::declared::Discovery;
use crate::error::DavError;
use crate::ifheader::IfHeader;
use crate::instance::instance_id;
use crate::path::Route;

pub(crate) struct Dav {
    pub cloud: Cloud,
    instance: OnceCell<String>,
    pub discovery: Option<Arc<dyn Discovery>>,
}

impl Dav {
    pub(crate) fn new(cloud: Cloud) -> Self {
        Self {
            cloud,
            instance: OnceCell::new(),
            discovery: None,
        }
    }

    pub(crate) fn discovering(self, discovery: Arc<dyn Discovery>) -> Self {
        Self {
            discovery: Some(discovery),
            ..self
        }
    }

    pub(crate) async fn instance(&self) -> Result<&str, DavError> {
        self.instance
            .get_or_try_init(|| instance_id(&self.cloud))
            .await
            .map(String::as_str)
            .map_err(DavError::from)
    }
}

pub(crate) struct Call {
    pub dav: Arc<Dav>,
    pub user: Arc<User>,
    pub route: Route,
    pub parts: Parts,
    pub if_header: Option<IfHeader>,
}

impl Call {
    pub(crate) fn cloud(&self) -> &Cloud {
        &self.dav.cloud
    }

    pub(crate) fn files(&self) -> acloud_core::files::Files {
        let tokens = self
            .if_header
            .as_ref()
            .map(IfHeader::tokens)
            .unwrap_or_default();
        self.dav.cloud.files.holding(tokens)
    }

    pub(crate) fn transfer(&self) -> Result<acloud_core::transfers::TransferGuard, DavError> {
        let address = self
            .parts
            .extensions
            .get::<crate::ClientAddress>()
            .map_or("unknown", |address| address.0.as_str());

        Ok(self
            .dav
            .cloud
            .transfers
            .acquire(Some(self.user.id), address)?)
    }

    pub(crate) fn holder(&self) -> acloud_core::locks::Holder {
        let tokens = self
            .if_header
            .as_ref()
            .map(IfHeader::tokens)
            .unwrap_or_default();
        acloud_core::locks::Holder::tokens(tokens)
    }

    pub(crate) fn user_id(&self) -> i64 {
        self.user.id
    }

    pub(crate) fn headers(&self) -> &HeaderMap {
        &self.parts.headers
    }

    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        self.parts
            .headers
            .get(name)
            .and_then(|value| value.to_str().ok())
    }
}
