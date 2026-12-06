//! Writes the bundle. Only plain directories are used (no symlinks), stale `*.json` files are
//! removed first, and every file is written to a temporary name and renamed into place.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::build::Bundle;
use crate::error::{Error, Result};
use crate::snapshot::DASHBOARD_UID;

fn io_err(path: &Path) -> impl FnOnce(std::io::Error) -> Error + '_ {
    move |source| Error::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// Creates the directory if needed and refuses anything that is not a real directory.
fn ensure_plain_dir(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir).map_err(io_err(dir))?;
    let meta = fs::symlink_metadata(dir).map_err(io_err(dir))?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(Error::UnsafeOutput(dir.to_path_buf()));
    }
    Ok(())
}

/// Removes regular `*.json` files so a group deleted from code is not provisioned any more.
/// Symlinks and other entries are left alone and reported.
fn remove_stale_json(dir: &Path) -> Result<()> {
    for entry in fs::read_dir(dir).map_err(io_err(dir))? {
        let path = entry.map_err(io_err(dir))?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let meta = fs::symlink_metadata(&path).map_err(io_err(&path))?;
        if !meta.is_file() {
            return Err(Error::UnsafeOutput(path));
        }
        fs::remove_file(&path).map_err(io_err(&path))?;
    }
    Ok(())
}

/// Pretty JSON with a trailing newline, written atomically.
fn write_json<T: Serialize>(dir: &Path, stem: &str, value: &T) -> Result<PathBuf> {
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    let target = dir.join(format!("{stem}.json"));
    let temp = dir.join(format!(".{stem}.json.tmp"));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(io_err(&temp))?;
    file.write_all(&bytes).map_err(io_err(&temp))?;
    file.sync_all().map_err(io_err(&temp))?;
    drop(file);
    fs::rename(&temp, &target).map_err(io_err(&target))?;
    Ok(target)
}

/// Writes every file and returns the written paths.
pub(crate) fn write(bundle: &Bundle, out_dir: &Path, dashboards_dir: &Path) -> Result<Vec<PathBuf>> {
    ensure_plain_dir(out_dir)?;
    ensure_plain_dir(dashboards_dir)?;
    remove_stale_json(out_dir)?;
    let mut written = Vec::new();
    for (stem, file) in &bundle.files {
        written.push(write_json(out_dir, stem, file)?);
    }
    written.push(write_json(dashboards_dir, DASHBOARD_UID, &bundle.dashboard)?);
    Ok(written)
}
