//! Project-owned script and CAN database discovery.
use m1_workspace::{DBC_EXT, PROJECT_FILE, SCRIPT_EXT};
use std::io;
use std::path::{Path, PathBuf};

// Compatibility with m1-workspace v0.14.1. Replace this adapter and its
// result type with m1_workspace::discover_project_files after its release.
#[derive(Default)]
pub struct ProjectFiles {
    pub scripts: Vec<PathBuf>,
    pub dbcs: Vec<PathBuf>,
}

pub fn discover_project_files(root: &Path) -> io::Result<ProjectFiles> {
    let mut files = ProjectFiles::default();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        // Check the entire directory for a marker before accepting any file.
        let entries = std::fs::read_dir(&dir)
            .and_then(|entries| entries.collect::<io::Result<Vec<_>>>())
            .map_err(|e| at_path(&dir, e))?;
        if dir != root && project_marker(&entries)?.is_some() {
            continue;
        }
        for entry in entries {
            if entry.file_name().eq_ignore_ascii_case(".git") {
                continue;
            }
            let path = entry.path();
            let kind = entry.file_type().map_err(|e| at_path(&path, e))?;
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file()
                && let Some(ext) = path.extension()
            {
                if ext.eq_ignore_ascii_case(SCRIPT_EXT) {
                    files.scripts.push(path);
                } else if ext.eq_ignore_ascii_case(DBC_EXT) {
                    files.dbcs.push(path);
                }
            }
        }
    }
    files.scripts.sort();
    files.dbcs.sort();
    Ok(files)
}

pub(crate) fn at_path(path: &Path, error: io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}

fn project_marker(entries: &[std::fs::DirEntry]) -> io::Result<Option<PathBuf>> {
    let mut marker = None;
    for entry in entries {
        let name = entry.file_name();
        if name.eq_ignore_ascii_case(PROJECT_FILE)
            && entry
                .file_type()
                .map_err(|e| at_path(&entry.path(), e))?
                .is_file()
        {
            let path = entry.path();
            if name == PROJECT_FILE {
                return Ok(Some(path));
            }
            if marker.as_ref().is_none_or(|best| &path < best) {
                marker = Some(path);
            }
        }
    }
    Ok(marker)
}

pub fn nearest_project(start: &Path) -> Option<PathBuf> {
    for dir in start.ancestors() {
        let entries = std::fs::read_dir(dir)
            .ok()?
            .collect::<io::Result<Vec<_>>>()
            .ok()?;
        if let Some(project) = project_marker(&entries).ok()? {
            return Some(project);
        }
    }
    None
}
