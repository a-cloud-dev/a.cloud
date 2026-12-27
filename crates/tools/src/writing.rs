use acloud_base::only;
use acloud_files::{
    Clash, Condition, Put, Relocation, Target, To, create_folders, put, relocate, trash as to_trash,
};
use futures_util::stream;
use serde_json::json;

use crate::args::Args;
use crate::caller::{Caller, describe};
use crate::outcome::{Done, Outcome, Refused};

const MAX_UPLOAD: usize = 256 * 1024;

pub async fn create_folder(caller: &Caller<'_>, args: &Args<'_>) -> Outcome {
    let parent = args.int("parent_id")?;
    let name = args.text("name")?;
    caller.allow(parent).await?;
    let mut tx = caller.cloud.base.begin();
    let paths = [vec![name.to_owned()]];
    let made = create_folders(&mut tx, &caller.acting(), parent, &paths, Clash::Refuse).await?;
    let made = only(made)?;
    tx.commit().await?;
    Ok(Done {
        text: format!("Created folder {} with id {}.", made.name, made.node.id),
        data: describe(&made),
        audit: format!("folder {} in {parent}", made.node.id),
        pictures: Vec::new(),
    })
}

pub async fn upload_text(caller: &Caller<'_>, args: &Args<'_>) -> Outcome {
    let parent = args.int("parent_id")?;
    let name = args.text("name")?;
    let content = args.text("content")?;
    if content.len() > MAX_UPLOAD {
        return Err(Refused::Invalid(format!(
            "content may be at most {MAX_UPLOAD} bytes"
        )));
    }
    caller.allow(parent).await?;
    let chunks = stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::copy_from_slice(
        content.as_bytes(),
    ))]);
    let (blob, ()) = caller.cloud.blobs.store(chunks, None, ()).await?;
    let text = Put {
        to: To::Folder {
            id: parent,
            name,
            clash: if args.flag("overwrite") {
                Clash::Reuse
            } else {
                Clash::Refuse
            },
        },
        blob: &blob,
        mtime: None,
        checksum: None,
        condition: Condition::None,
        draft: None,
    };
    let mut tx = caller.cloud.base.begin();
    let written = put(&mut tx, &caller.acting(), &text).await?;
    tx.commit().await?;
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
        pictures: Vec::new(),
    })
}

pub async fn move_file(caller: &Caller<'_>, args: &Args<'_>) -> Outcome {
    let id = args.int("file_id")?;
    let parent = args.int("new_parent_id")?;
    caller.allow_below(id).await?;
    let current = caller.entry(id).await?;
    caller.allow(parent).await?;
    let name = args.opt_text("new_name")?.unwrap_or(&current.name);
    let target = Target {
        folder: parent,
        name: Some(name),
        is_overwrite: false,
    };
    let mut tx = caller.cloud.base.begin();
    let moved = relocate(&mut tx, &caller.acting(), &[id], &target, Relocation::Move).await?;
    let moved = only(moved)?;
    tx.commit().await?;
    Ok(Done {
        text: format!("Moved to {} in folder {parent}.", moved.entry.name),
        data: describe(&moved.entry),
        audit: format!("file {id} to {parent}"),
        pictures: Vec::new(),
    })
}

pub async fn trash(caller: &Caller<'_>, args: &Args<'_>) -> Outcome {
    let id = args.int("file_id")?;
    caller.allow_below(id).await?;
    let entry = caller.entry(id).await?;
    let mut tx = caller.cloud.base.begin();
    to_trash(&mut tx, &caller.acting(), &[id]).await?;
    tx.commit().await?;
    Ok(Done {
        text: format!(
            "Moved {} to the trash. It can be restored from there.",
            entry.name
        ),
        data: json!({"trashed": id}),
        audit: format!("file {id}"),
        pictures: Vec::new(),
    })
}
