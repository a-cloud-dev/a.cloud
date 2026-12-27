use acloud_api::FilesAction;
use acloud_base::Error;
use acloud_core::Cloud;
use acloud_files::Relocation;
use acloud_files::chosen::{Act, Chosen, Plan, Step, plan};
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::http::{Failure, Result};
use crate::support::{Account, drive};

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct ActionInput {
    #[validate(required.message("required"))]
    action: serde_json::Value,
    #[validate(required.message("required"), max_items(5000))]
    ids: Vec<i64>,
    parent_id: Option<i64>,
    names: Option<Vec<String>>,
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<ActionInput>,
) -> Result<Redirect> {
    let person = account.user.id;
    let chosen = Chosen {
        act: asked(&input)?,
        ids: &input.ids,
        names: input.names.as_deref().unwrap_or_default(),
    };
    let Plan { steps, refused } = planned(&cloud, person, &chosen).await?;
    let refused = refused
        .into_iter()
        .map(|(id, error)| Ok((id, code_of(error)?)));
    all_or_named(refused.collect::<Result<_>>()?)?;
    let mut failed = Vec::new();
    for step in steps {
        if let Err(error) = run(&cloud, person, &step).await {
            failed.push((step.id, code_of(error)?));
        }
    }
    all_or_named(failed)?;

    Ok(Redirect::back())
}

fn asked(input: &ActionInput) -> Result<Act> {
    let action: FilesAction = serde_json::from_value(input.action.clone())
        .map_err(|_| Failure::invalid("action", "invalid"))?;
    let to = |how| {
        let folder = input.parent_id;
        let folder = folder.ok_or_else(|| Failure::invalid("parentId", "required"))?;
        Ok(Act::Relocate { folder, how })
    };
    match action {
        FilesAction::Star => Ok(Act::Star(true)),
        FilesAction::Unstar => Ok(Act::Star(false)),
        FilesAction::Trash => Ok(Act::Trash),
        FilesAction::Restore => Ok(Act::Restore),
        FilesAction::Purge => Ok(Act::Purge),
        FilesAction::Move => to(Relocation::Move),
        FilesAction::Copy => to(Relocation::Copy),
    }
}

async fn planned(cloud: &Cloud, person: i64, chosen: &Chosen<'_>) -> acloud_base::Result<Plan> {
    let mut c = cloud.base.connection().await?;
    plan(&mut c, &drive::person(cloud, person), chosen).await
}

async fn run(cloud: &Cloud, person: i64, step: &Step) -> acloud_base::Result<()> {
    let mut tx = cloud.base.begin();
    step.run(&mut tx, &drive::person(cloud, person)).await?;
    tx.commit().await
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

fn all_or_named(refused: Vec<(i64, &str)>) -> Result<()> {
    if refused.is_empty() {
        return Ok(());
    }
    let mut named = InvalidInput::new();
    for (id, code) in refused {
        named = named.with(format!("files.{id}"), code);
    }
    Err(Failure::from(laravel::Error::from(named)))
}
