use laravel::prelude::*;

use crate::avatars::Avatars;

pub async fn show(
    Params((user, size)): Params<(String, u32)>,
    avatars: Inject<Avatars>,
) -> laravel::Result<Response> {
    let png = avatars
        .get(&user, size)
        .await
        .ok_or_else(|| laravel::abort(503))?;

    Ok((
        [
            ("content-type", "image/png"),
            ("cache-control", "private, max-age=86400"),
        ],
        png.as_ref().clone(),
    )
        .into_response())
}
