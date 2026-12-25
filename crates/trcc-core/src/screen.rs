//! Local state shared by the two processes. No file polling.
use crate::Error;
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::{fs, path::Path};

pub fn observe(
    path: &Path,
    change: impl Fn() + Send + 'static,
) -> Result<RecommendedWatcher, Error> {
    let name = path.to_owned();
    let err = |e: notify::Error| Error::Config(e.to_string());
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if let Ok(e) = event
            && !e.kind.is_access()
            && e.paths.contains(&name)
        {
            change();
        }
    })
    .map_err(err)?;
    watcher
        .watch(
            path.parent()
                .ok_or_else(|| Error::Config("缺少目录".into()))?,
            RecursiveMode::NonRecursive,
        )
        .map_err(err)?;
    Ok(watcher)
}

pub fn publish(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, data)?;
    fs::rename(tmp, path)
}

#[must_use]
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 40 && id.bytes().all(|b| b.is_ascii_digit())
}

#[must_use]
pub fn active(dir: &Path) -> Option<String> {
    fs::read_to_string(dir.join("active"))
        .ok()
        .filter(|s| valid_id(s))
}
