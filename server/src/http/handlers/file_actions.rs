use std::collections::{HashMap, HashSet};

use acloud_api::FilesAction;
use acloud_base::Error;
use acloud_core::Cloud;
use acloud_files::{
    Entry, Of, Permissions, Relocation, Target, Which, paths, purge, relocate, restore,
    set_my_stars, trash,
};
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::http::{Failure, Result};
use crate::support::{Account, drive};

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct Chosen {
    #[validate(required.message("required"))]
    action: serde_json::Value,
    #[validate(required.message("required"), max_items(5000))]
    ids: Vec<i64>,
    parent_id: Option<i64>,
    names: Option<Vec<String>>,
}

struct Request<'a> {
    cloud: &'a Cloud,
    user: i64,
    action: FilesAction,
    parent: Option<Entry>,
    found: HashMap<i64, Entry>,
}

struct Step {
    id: i64,
    name: String,
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    Valid(chosen): Valid<Chosen>,
) -> Result<Redirect> {
    let request = prepared(&cloud, account.user.id, &chosen).await?;
    let mut steps = Vec::with_capacity(chosen.ids.len());
    let mut refused = Vec::new();
    for (index, &id) in chosen.ids.iter().enumerate() {
        let name = chosen.names.as_ref().and_then(|names| names.get(index));
        match request.checked(id, name) {
            Ok(step) => steps.push(step),
            Err(error) => refused.push((id, code_of(error)?)),
        }
    }
    all_or_named(refused)?;
    if request.takes_what_is_inside() {
        let inside = inside_chosen(&cloud, account.user.id, &chosen.ids).await?;
        steps.retain(|step| !inside.contains(&step.id));
    }
    let mut failed = Vec::new();
    for step in steps {
        let id = step.id;
        if let Err(error) = request.run(step).await {
            failed.push((id, code_of(error)?));
        }
    }
    all_or_named(failed)?;

    Ok(Redirect::back())
}

async fn prepared<'a>(cloud: &'a Cloud, user: i64, chosen: &Chosen) -> Result<Request<'a>> {
    let action: FilesAction = serde_json::from_value(chosen.action.clone())
        .map_err(|_| Failure::invalid("action", "invalid"))?;
    let parent = match (action, chosen.parent_id) {
        (FilesAction::Move | FilesAction::Copy, Some(id)) => {
            Some(drive::entry(cloud, user, id).await?)
        }
        (FilesAction::Move | FilesAction::Copy, None) => {
            return Err(Failure::invalid("parentId", "required"));
        }
        _ => None,
    };
    let found = match action {
        FilesAction::Restore | FilesAction::Purge => drive::all(cloud, user, Of::Trashed).await?,
        _ => drive::entries(cloud, user, Which::Ids(&chosen.ids)).await?,
    };
    Ok(Request {
        cloud,
        user,
        action,
        parent,
        found: found
            .into_iter()
            .map(|entry| (entry.node.id, entry))
            .collect(),
    })
}

async fn inside_chosen(
    cloud: &Cloud,
    user: i64,
    chosen: &[i64],
) -> acloud_base::Result<HashSet<i64>> {
    let mut c = cloud.base.connection().await?;
    let trails = paths(&mut c, &drive::person(cloud, user), chosen).await?;
    let chosen: HashSet<i64> = chosen.iter().copied().collect();
    Ok(trails
        .into_iter()
        .filter(|(id, trail)| {
            let mut above = trail.iter().filter(|crumb| crumb.id != *id);
            above.any(|crumb| chosen.contains(&crumb.id))
        })
        .map(|(id, _)| id)
        .collect())
}

impl Request<'_> {
    fn checked(&self, id: i64, name: Option<&String>) -> acloud_base::Result<Step> {
        let entry = self.found.get(&id).ok_or(Error::NotFound)?;
        if !matches!(self.action, FilesAction::Restore | FilesAction::Purge) {
            if entry.node.trashed_at.is_some() {
                return Err(Error::NotFound);
            }
            if !self.allows(entry) {
                return Err(Error::Forbidden);
            }
        }
        let name = name.unwrap_or(&entry.name).clone();
        Ok(Step { id, name })
    }

    fn takes_what_is_inside(&self) -> bool {
        matches!(
            self.action,
            FilesAction::Trash | FilesAction::Purge | FilesAction::Move | FilesAction::Copy
        )
    }

    fn allows(&self, entry: &Entry) -> bool {
        let takes_new = self
            .parent
            .as_ref()
            .is_none_or(|parent| parent.permissions.allows(Permissions::CREATE));
        let may_delete = entry.permissions.allows(Permissions::DELETE);
        match self.action {
            FilesAction::Trash => entry.is_mount || may_delete,
            FilesAction::Move => {
                let stays = entry.node.parent_id == self.parent.as_ref().map(|to| to.node.id);
                !entry.is_mount && (stays || may_delete && takes_new)
            }
            FilesAction::Copy => takes_new,
            _ => true,
        }
    }

    async fn run(&self, step: Step) -> acloud_base::Result<()> {
        let ctx = drive::person(self.cloud, self.user);
        let ids = [step.id];
        let target = Target {
            folder: self.parent.as_ref().map_or(0, |parent| parent.node.id),
            name: Some(&step.name),
            is_overwrite: false,
        };
        let mut tx = self.cloud.base.begin();
        match self.action {
            FilesAction::Star => set_my_stars(&mut tx, &ctx, &ids, true).await?,
            FilesAction::Unstar => set_my_stars(&mut tx, &ctx, &ids, false).await?,
            FilesAction::Trash => trash(&mut tx, &ctx, &ids).await?,
            FilesAction::Restore => drop(restore(&mut tx, &ctx, &ids).await?),
            FilesAction::Purge => purge(&mut tx, &ctx, &ids).await?,
            FilesAction::Move => {
                drop(relocate(&mut tx, &ctx, &ids, &target, Relocation::Move).await?);
            }
            FilesAction::Copy => {
                drop(relocate(&mut tx, &ctx, &ids, &target, Relocation::Copy).await?);
            }
        }
        tx.commit().await
    }
}

fn code_of(error: Error) -> Result<&'static str> {
    Ok(match error {
        Error::NotFound => "not_found",
        Error::Forbidden => "forbidden",
        Error::AlreadyExists(_) => "already_exists",
        Error::Locked => "locked",
        Error::QuotaExceeded | Error::TeamFolderFull(_) => "quota_exceeded",
        Error::Invalid { .. } => "invalid",
        other => return Err(other.into()),
    })
}

fn all_or_named(refused: Vec<(i64, &'static str)>) -> Result<()> {
    if refused.is_empty() {
        return Ok(());
    }
    let named = refused
        .into_iter()
        .fold(InvalidInput::new(), |input, (id, code)| {
            input.with(format!("files.{id}"), code)
        });
    Err(Failure::from(laravel::Error::from(named)))
}
