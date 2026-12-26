use acloud_core::files::{Condition, Put, Target};
use futures_util::stream;
use serde_json::json;

use crate::args::Args;
use crate::ctx::{Ctx, describe};
use crate::outcome::{Done, Outcome, Refused};

const MAX_UPLOAD: usize = 256 * 1024;

pub async fn create_folder(ctx: &Ctx<'_>, args: &Args<'_>) -> Outcome {
    let parent = args.int("parent_id")?;
    let name = args.text("name")?;
    ctx.allow(parent).await?;
    let made = ctx.cloud.files.create_dir(ctx.user(), parent, name).await?;
    Ok(Done {
        text: format!("Created folder {} with id {}.", made.name, made.node.id),
        data: describe(&made),
        audit: format!("folder {} in {parent}", made.node.id),
    })
}

pub async fn upload_text(ctx: &Ctx<'_>, args: &Args<'_>) -> Outcome {
    let parent = args.int("parent_id")?;
    let name = args.text("name")?;
    let content = args.text("content")?;
    if content.len() > MAX_UPLOAD {
        return Err(Refused::Invalid(format!(
            "content may be at most {MAX_UPLOAD} bytes"
        )));
    }
    ctx.allow(parent).await?;
    let chunks = stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::copy_from_slice(
        content.as_bytes(),
    ))]);
    let (blob, ()) = ctx.cloud.files.blobs().store(chunks, None, ()).await?;
    let mut put = Put::new(parent, name, blob);
    if !args.flag("overwrite") {
        put.condition = Condition::MustNotExist;
    }
    let written = ctx.cloud.files.put(ctx.user(), put).await?;
    let verb = if written.is_created {
        "Created"
    } else {
        "Replaced (the old content is kept as a version)"
    };
    Ok(Done {
        text: format!(
            "{verb} {} with id {}.",
            written.entry.name, written.entry.node.id
        ),
        data: json!({"created": written.is_created, "file": describe(&written.entry)}),
        audit: format!(
            "file {} in {parent}, {} bytes",
            written.entry.node.id,
            content.len()
        ),
    })
}

pub async fn move_file(ctx: &Ctx<'_>, args: &Args<'_>) -> Outcome {
    let id = args.int("file_id")?;
    let parent = args.int("new_parent_id")?;
    ctx.allow_below(id).await?;
    let current = ctx.entry(id).await?;
    ctx.allow(parent).await?;
    let name = args
        .opt_text("new_name")?
        .map_or_else(|| current.name.clone(), str::to_owned);
    let target = Target {
        parent_id: parent,
        name,
        is_overwrite: false,
    };
    let moved = ctx.cloud.files.relocate(ctx.user(), id, target).await?;
    Ok(Done {
        text: format!("Moved to {} in folder {parent}.", moved.entry.name),
        data: describe(&moved.entry),
        audit: format!("file {id} to {parent}"),
    })
}

pub async fn trash(ctx: &Ctx<'_>, args: &Args<'_>) -> Outcome {
    let id = args.int("file_id")?;
    ctx.allow_below(id).await?;
    let entry = ctx.entry(id).await?;
    ctx.cloud.files.trash(ctx.user(), id).await?;
    Ok(Done {
        text: format!(
            "Moved {} to the trash. It can be restored from there.",
            entry.name
        ),
        data: json!({"trashed": id}),
        audit: format!("file {id}"),
    })
}
