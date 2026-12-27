use std::path::Path;

pub fn disk_space(directory: &Path) -> std::io::Result<(u64, u64)> {
    let stat = rustix::fs::statvfs(directory)?;
    let unit = stat.f_frsize;
    Ok((
        stat.f_bavail.saturating_mul(unit),
        stat.f_blocks.saturating_mul(unit),
    ))
}
