use crate::acloud::platform::package_files;
use crate::failed;

pub(crate) fn brought(step: &[&str]) -> Option<Result<String, String>> {
    Some(match step {
        ["brought-list", after, limit] => {
            let after = Some(*after).filter(|after| !after.is_empty());
            package_files::list(after, limit.parse().unwrap_or_default())
                .map(|found| {
                    let paths: Vec<String> = found.into_iter().map(|file| file.path).collect();
                    paths.join(",")
                })
                .map_err(errors!(package_files))
        }
        ["brought", path] => package_files::get(path)
            .map(|file| format!("{} {} {}", file.path, file.size, file.edition))
            .map_err(errors!(package_files)),
        ["brought-read", path, edition, offset, length] => {
            let offset = offset.parse().unwrap_or_default();
            package_files::read(path, edition, offset, length.parse().unwrap_or_default())
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                .map_err(errors!(package_files))
        }
        _ => return None,
    })
}
