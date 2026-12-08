use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::LaunchError;

pub const STARTER_EXE_NAME: &str = "Games.exe";
pub const LAUNCHER_EXE_NAME: &str = "Launcher.exe";
pub const GAME_EXE_NAME: &str = "Endfield.exe";

fn is_plain_version(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.ends_with('.')
        && !name.contains("..")
        && name.chars().all(|c| c.is_ascii_digit() || c == '.')
}

fn version_key(name: &str) -> Vec<u64> {
    name.split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

fn file_name_eq_ignore_ascii_case(path: &Path, expected: &str) -> bool {
    path.file_name()
        .and_then(OsStr::to_str)
        .is_some_and(|name| name.eq_ignore_ascii_case(expected))
}

fn find_file_in_dir(dir: &Path, file_name: &str) -> Option<PathBuf> {
    let direct = dir.join(file_name);
    if direct.is_file() {
        return Some(direct);
    }
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.is_file() && file_name_eq_ignore_ascii_case(path, file_name))
}

/// Looks in `dir` for `Games.exe`: directly in `dir`, then in the
/// highest-numbered version folder (`<dir>/<ver>/Games.exe`), then in any
/// immediate subdirectory.
fn find_games_exe_in_dir(dir: &Path) -> Option<PathBuf> {
    if let Some(exe) = find_file_in_dir(dir, STARTER_EXE_NAME) {
        return Some(exe);
    }

    let subdirs: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            path.is_dir()
                .then(|| (entry.file_name().to_string_lossy().into_owned(), path))
        })
        .collect();

    if let Some((_, exe)) = subdirs
        .iter()
        .filter_map(|(name, path)| {
            is_plain_version(name)
                .then(|| {
                    find_file_in_dir(path, STARTER_EXE_NAME).map(|exe| (version_key(name), exe))
                })
                .flatten()
        })
        .max_by(|a, b| a.0.cmp(&b.0))
    {
        return Some(exe);
    }

    subdirs
        .iter()
        .find_map(|(_, path)| find_file_in_dir(path, STARTER_EXE_NAME))
}

/// Turns a starter path into `Games.exe`.
///
/// Accepts `Games.exe`, `Launcher.exe`, the launcher folder, or any other
/// executable path.
pub fn resolve_starter_exe(path: &Path) -> Result<PathBuf, LaunchError> {
    if path.is_dir() {
        return find_games_exe_in_dir(path)
            .ok_or_else(|| LaunchError::StarterNotFound(path.to_path_buf()));
    }

    if path.is_file() {
        if file_name_eq_ignore_ascii_case(path, LAUNCHER_EXE_NAME) {
            return path
                .parent()
                .and_then(find_games_exe_in_dir)
                .ok_or_else(|| LaunchError::StarterNotFound(path.to_path_buf()));
        }
        return Ok(path.to_path_buf());
    }

    Err(LaunchError::StarterNotFound(path.to_path_buf()))
}

/// Turns a game path into `Endfield.exe`.
pub fn resolve_game_exe(path: &Path) -> Result<PathBuf, LaunchError> {
    if path.is_file() {
        return Ok(path.to_path_buf());
    }
    if path.is_dir()
        && let Some(exe) = find_file_in_dir(path, GAME_EXE_NAME)
    {
        return Ok(exe);
    }
    Err(LaunchError::GameNotFound(path.to_path_buf()))
}

fn launcher_root_candidates(starter_path: &Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let base = if starter_path.is_dir() {
        Some(starter_path.to_path_buf())
    } else {
        starter_path.parent().map(Path::to_path_buf)
    };

    if let Some(dir) = base {
        let is_ver_dir = dir
            .file_name()
            .and_then(OsStr::to_str)
            .is_some_and(is_plain_version);
        if is_ver_dir && let Some(parent) = dir.parent() {
            roots.push(parent.to_path_buf());
        }
        roots.push(dir);
    }

    roots
}

fn find_endfield_in_subdirs(parent: &Path) -> Option<PathBuf> {
    std::fs::read_dir(parent)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_dir()
                && path
                    .file_name()
                    .and_then(OsStr::to_str)
                    .is_some_and(|name| name.to_ascii_lowercase().contains("endfield"))
        })
        .find_map(|dir| find_file_in_dir(&dir, GAME_EXE_NAME))
}

/// Finds `Endfield.exe` under `<launcher_root>/games/*endfield*` or
/// `<launcher_root>/*endfield*`. Folder names are matched without regard to case.
pub fn find_default_game_exe(starter_path: &Path) -> Option<PathBuf> {
    for root in launcher_root_candidates(starter_path) {
        if let Ok(entries) = std::fs::read_dir(&root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir()
                    && file_name_eq_ignore_ascii_case(&path, "games")
                    && let Some(exe) = find_endfield_in_subdirs(&path)
                {
                    return Some(exe);
                }
            }
        }
        if let Some(exe) = find_endfield_in_subdirs(&root) {
            return Some(exe);
        }
    }
    None
}
