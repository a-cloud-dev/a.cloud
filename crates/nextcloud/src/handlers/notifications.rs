use laravel::prelude::*;

use crate::ocs::Ocs;

pub async fn index(ocs: Ocs) -> Response {
    ocs.ok(Vec::<String>::new())
}
