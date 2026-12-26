use std::collections::HashSet;

use acloud_api::FilesAction;
use acloud_base::Error;
use acloud_core::Cloud;
use acloud_core::files::{Entry, Permissions, Target};
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::http::{Failure, Result};
use crate::support::Account;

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
    binned: HashSet<i64>,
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
        match request.checked(id, name).await {
            Ok(step) => steps.push(step),
            Err(error) => refused.push((id, code_of(error)?)),
        }
    }
    all_or_named(refused)?;
    if request.takes_what_is_inside() {
        let inside = cloud.files.inside_chosen(&chosen.ids).await?;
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
            Some(cloud.files.find(user, id).await?)
        }
        (FilesAction::Move | FilesAction::Copy, None) => {
            return Err(Failure::invalid("parentId", "required"));
        }
        _ => None,
    };
    let binned = match action {
        FilesAction::Restore | FilesAction::Purge => {
            let entries = cloud.files.trashed(user).await?;
            entries.iter().map(|entry| entry.node.id).collect()
        }
        _ => HashSet::new(),
    };
    Ok(Request {
        cloud,
        user,
        action,
        parent,
        binned,
    })
}

impl Request<'_> {
    async fn checked(&self, id: i64, name: Option<&String>) -> acloud_base::Result<Step> {
        if matches!(self.action, FilesAction::Restore | FilesAction::Purge) {
            let name = String::new();
            return match self.binned.contains(&id) {
                true => Ok(Step { id, name }),
                false => Err(Error::NotFound),
            };
        }
        let entry = self.cloud.files.find(self.user, id).await?;
        if entry.node.trashed_at.is_some() {
            return Err(Error::NotFound);
        }
        if !self.allows(&entry) {
            return Err(Error::Forbidden);
        }
        let name = name.cloned().unwrap_or(entry.name);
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
        let (files, user, id) = (&self.cloud.files, self.user, step.id);
        let target = |name: String| Target {
            parent_id: self.parent.as_ref().map_or(0, |parent| parent.node.id),
            name,
            is_overwrite: false,
        };
        match self.action {
            FilesAction::Star => files.set_starred(user, id, true).await,
            FilesAction::Unstar => files.set_starred(user, id, false).await,
            FilesAction::Trash => files.trash(user, id).await,
            FilesAction::Restore => files.restore(user, id).await.map(drop),
            FilesAction::Purge => files.purge(user, id).await,
            FilesAction::Move => files.relocate(user, id, target(step.name)).await.map(drop),
            FilesAction::Copy => files.copy(user, id, target(step.name)).await.map(drop),
        }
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
