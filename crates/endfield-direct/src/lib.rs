//! Starts Arknights: Endfield without opening the launcher window. The signed
//! starter (`Games.exe`) is created suspended, and `Endfield.exe` runs with
//! that process as its parent (`PROC_THREAD_ATTRIBUTE_PARENT_PROCESS`).

mod ffi;
mod path;
mod win32;

use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};

pub use ffi::{
    ENDFIELD_DIRECT_ERR_GAME_NOT_FOUND, ENDFIELD_DIRECT_ERR_INVALID_UTF8,
    ENDFIELD_DIRECT_ERR_NULL_POINTER, ENDFIELD_DIRECT_ERR_PANIC,
    ENDFIELD_DIRECT_ERR_STARTER_NOT_FOUND, ENDFIELD_DIRECT_OK, endfield_direct_launch,
};
pub use path::{
    GAME_EXE_NAME, LAUNCHER_EXE_NAME, STARTER_EXE_NAME, find_default_game_exe, resolve_game_exe,
    resolve_starter_exe,
};

/// Win32 `ERROR_ELEVATION_REQUIRED` (`740`). `Endfield.exe` asked for
/// administrator rights and this process is not elevated.
pub const ERROR_ELEVATION_REQUIRED: u32 = 740;

#[derive(Debug)]
pub enum LaunchError {
    StarterNotFound(PathBuf),
    GameNotFound(PathBuf),
    Win32 { step: &'static str, code: u32 },
}

impl LaunchError {
    pub(crate) fn win32(step: &'static str) -> Self {
        Self::Win32 {
            step,
            code: win32::last_win32_error(),
        }
    }

    pub fn win32_code(&self) -> Option<u32> {
        match *self {
            Self::Win32 { code, .. } => Some(code),
            _ => None,
        }
    }

    pub fn requires_elevation(&self) -> bool {
        self.win32_code() == Some(ERROR_ELEVATION_REQUIRED)
    }
}

impl fmt::Display for LaunchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StarterNotFound(path) => {
                write!(
                    f,
                    "starter executable (Games.exe) not found at: {}",
                    path.display()
                )
            }
            Self::GameNotFound(path) => {
                write!(
                    f,
                    "game executable (Endfield.exe) not found at: {}",
                    path.display()
                )
            }
            Self::Win32 { step, code } => {
                let os_err = std::io::Error::from_raw_os_error(*code as i32);
                write!(f, "{step} failed (Win32 error {code}): {os_err}")
            }
        }
    }
}

impl std::error::Error for LaunchError {}

/// Starts `Endfield.exe` with a suspended `Games.exe` as its parent, waits
/// until the game exits, ends the suspended starter, and returns the game's
/// exit code.
///
/// `starter` and `game` may be executable paths or directories. A launcher
/// root or `Launcher.exe` is resolved to `Games.exe`. `args` is an optional
/// extra command line, such as `-launcher_lang=en-us -force-d3d11`.
pub fn launch(
    starter: impl AsRef<Path>,
    game: impl AsRef<Path>,
    args: Option<&OsStr>,
) -> Result<u32, LaunchError> {
    let starter_exe = resolve_starter_exe(starter.as_ref())?;
    let game_exe = resolve_game_exe(game.as_ref())?;
    win32::launch_with_spoofed_parent(&starter_exe, &game_exe, args)
}
