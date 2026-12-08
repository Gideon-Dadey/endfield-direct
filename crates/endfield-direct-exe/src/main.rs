#![windows_subsystem = "windows"]

mod dialog;
mod elevate;
mod registry;

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

const APP_TITLE: &str = "endfield-direct";

enum CliMode {
    Interactive,
    Explicit(PathBuf, PathBuf),
}

struct CliArgs {
    mode: CliMode,
    game_args: Option<OsString>,
    already_elevated: bool,
}

fn parse_cli() -> Result<CliArgs, String> {
    let mut positional: Vec<OsString> = Vec::new();
    let mut passthrough: Vec<OsString> = Vec::new();
    let mut after_sep = false;
    let mut already_elevated = false;

    for arg in std::env::args_os().skip(1) {
        if after_sep {
            passthrough.push(arg);
            continue;
        }
        if arg == "--" {
            after_sep = true;
            continue;
        }
        if arg == "--elevated" {
            already_elevated = true;
            continue;
        }
        positional.push(arg);
    }

    let mode = match positional.len() {
        0 => CliMode::Interactive,
        2 => CliMode::Explicit(PathBuf::from(&positional[0]), PathBuf::from(&positional[1])),
        _ => {
            return Err(
                "Usage:\n  endfield-direct.exe [-- <game_args...>]\n  endfield-direct.exe <starter_path> <game_path> [-- <game_args...>]"
                    .to_string(),
            );
        }
    };

    let game_args = join_windows_args(&passthrough);
    Ok(CliArgs {
        mode,
        game_args,
        already_elevated,
    })
}

fn join_windows_args(args: &[OsString]) -> Option<OsString> {
    if args.is_empty() {
        return None;
    }
    let mut joined = OsString::new();
    for (i, arg) in args.iter().enumerate() {
        if i > 0 {
            joined.push(" ");
        }
        let s = arg.to_string_lossy();
        let needs_quotes = s.is_empty() || s.contains([' ', '\t', '"']);
        if needs_quotes {
            joined.push("\"");
            joined.push(escape_windows_arg(&s));
            joined.push("\"");
        } else {
            joined.push(arg);
        }
    }
    Some(joined)
}

fn escape_windows_arg(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut backslashes = 0usize;
    for ch in s.chars() {
        match ch {
            '\\' => backslashes += 1,
            '"' => {
                for _ in 0..backslashes * 2 + 1 {
                    out.push('\\');
                }
                out.push('"');
                backslashes = 0;
            }
            _ => {
                for _ in 0..backslashes {
                    out.push('\\');
                }
                backslashes = 0;
                out.push(ch);
            }
        }
    }
    for _ in 0..backslashes * 2 {
        out.push('\\');
    }
    out
}

fn resolve_interactive_paths() -> Result<Option<(PathBuf, PathBuf)>, String> {
    let starter_input = match registry::read_starter_path()? {
        Some(saved) if endfield_direct::resolve_starter_exe(&saved).is_ok() => saved,
        _ => {
            let Some(picked) = dialog::pick_starter_exe()? else {
                return Ok(None);
            };
            endfield_direct::resolve_starter_exe(&picked)
                .map_err(|e| format!("Invalid starter path: {e}"))?;
            registry::write_starter_path(&picked)?;
            picked
        }
    };

    let starter_exe = endfield_direct::resolve_starter_exe(&starter_input)
        .map_err(|e| format!("Failed to locate Games.exe: {e}"))?;

    let game_exe = match registry::read_game_path()? {
        Some(saved) => match endfield_direct::resolve_game_exe(&saved) {
            Ok(exe) => Some(exe),
            Err(_) => resolve_and_save_game_path(&starter_input)?,
        },
        None => resolve_and_save_game_path(&starter_input)?,
    };

    match game_exe {
        Some(game_exe) => Ok(Some((starter_exe, game_exe))),
        None => Ok(None),
    }
}

fn resolve_and_save_game_path(starter_input: &Path) -> Result<Option<PathBuf>, String> {
    if let Some(default_game) = endfield_direct::find_default_game_exe(starter_input) {
        registry::write_game_path(&default_game)?;
        return Ok(Some(default_game));
    }

    let Some(picked) = dialog::pick_game_exe()? else {
        return Ok(None);
    };
    let game_exe =
        endfield_direct::resolve_game_exe(&picked).map_err(|e| format!("Invalid game path: {e}"))?;
    registry::write_game_path(&game_exe)?;
    Ok(Some(game_exe))
}

fn run(cli: CliArgs) -> Result<u32, String> {
    let (starter_exe, game_exe) = match cli.mode {
        CliMode::Interactive => match resolve_interactive_paths()? {
            Some(pair) => pair,
            None => return Ok(0),
        },
        CliMode::Explicit(starter_arg, game_arg) => {
            let starter_exe = endfield_direct::resolve_starter_exe(&starter_arg)
                .map_err(|e| format!("Invalid starter path: {e}"))?;
            let game_exe = endfield_direct::resolve_game_exe(&game_arg)
                .map_err(|e| format!("Invalid game path: {e}"))?;
            (starter_exe, game_exe)
        }
    };

    let extra: Option<&OsStr> = cli.game_args.as_deref();
    match endfield_direct::launch(&starter_exe, &game_exe, extra) {
        Ok(code) => Ok(code),
        Err(err) if err.requires_elevation() && !cli.already_elevated => {
            elevate::relaunch_elevated(&starter_exe, &game_exe, extra)?;
            Ok(0)
        }
        Err(err) => Err(format!("Failed to launch game:\n{err}")),
    }
}

fn main() -> ExitCode {
    let has_console = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) != 0 };

    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        default_hook(info);
        if !has_console {
            dialog::show_error_box(APP_TITLE, &format!("Fatal error:\n{info}"));
        }
    }));

    let result = parse_cli().and_then(run);
    match result {
        Ok(code) => ExitCode::from((code & 0xff) as u8),
        Err(msg) => {
            let _ = writeln!(std::io::stderr(), "{APP_TITLE}: {msg}");
            dialog::show_error_box(APP_TITLE, &msg);
            ExitCode::FAILURE
        }
    }
}
