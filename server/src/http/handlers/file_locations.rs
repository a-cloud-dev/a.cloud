use acloud_api::{FileLocation, LocationTop};
use acloud_base::Error;
use acloud_core::Cloud;
use acloud_files::{Location, Top, locations};
use laravel::prelude::*;

use crate::http::Result;
use crate::support::{Account, drive};

const MOST_ASKED: usize = 200;

#[laravel::query]
pub struct Asked {
    ids: String,
}

fn parse(text: &str) -> std::result::Result<Vec<i64>, Error> {
    let mut ids: Vec<i64> = Vec::new();
    for part in text.split(',').filter(|part| !part.is_empty()) {
        let id = part
            .parse()
            .map_err(|_| Error::invalid("ids", "ids are numbers separated by commas"))?;
        if !ids.contains(&id) {
            ids.push(id);
        }
        if ids.len() > MOST_ASKED {
            break;
        }
    }
    if ids.is_empty() || ids.len() > MOST_ASKED {
        return Err(Error::invalid("ids", "ask for between 1 and 200 files"));
    }

    Ok(ids)
}

fn view(found: Location) -> FileLocation {
    FileLocation {
        id: found.id,
        top: match found.top {
            Top::Own => LocationTop::Own,
            Top::Shared => LocationTop::Shared,
            Top::Team => LocationTop::Team,
        },
        folders: found.folders,
    }
}

pub(crate) async fn index(
    Authenticated(account): Authenticated<Account>,
    Query(asked): Query<Asked>,
    cloud: Inject<Cloud>,
) -> Result<Json<Vec<FileLocation>>> {
    let ids = parse(&asked.ids)?;
    let mut c = cloud.base.connection().await?;
    let ctx = drive::person(&cloud, account.user.id);
    let found = locations(&mut c, &ctx, &ids).await?;

    Ok(Json(found.into_iter().map(view).collect()))
}
