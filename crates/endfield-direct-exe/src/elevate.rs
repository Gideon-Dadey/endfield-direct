use std::ffi::{OsStr, OsString};
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

fn to_wide_null(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

fn quote_arg(arg: &OsStr) -> OsString {
    let mut out = OsString::from("\"");
    out.push(arg);
    out.push("\"");
    out
}

/// Starts this program again through UAC (`runas`), passing the resolved
/// starter path, game path, and any extra game arguments.
pub fn relaunch_elevated(
    starter_exe: &Path,
    game_exe: &Path,
    extra_args: Option<&OsStr>,
) -> Result<(), String> {
    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Failed to resolve current executable path for elevation: {e}"))?;

    let mut params = OsString::from("--elevated ");
    params.push(quote_arg(starter_exe.as_os_str()));
    params.push(" ");
    params.push(quote_arg(game_exe.as_os_str()));
    if let Some(args) = extra_args
        && !args.is_empty()
    {
        params.push(" -- ");
        params.push(args);
    }

    let verb = to_wide_null(OsStr::new("runas"));
    let file = to_wide_null(current_exe.as_os_str());
    let params_wide = to_wide_null(&params);

    let mut info: SHELLEXECUTEINFOW = unsafe { zeroed() };
    info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = params_wide.as_ptr();
    info.nShow = SW_SHOWNORMAL;

    let ok = unsafe { ShellExecuteExW(&mut info) };
    if ok == 0 {
        return Err(format!(
            "Failed to launch elevated: {}",
            std::io::Error::last_os_error()
        ));
    }
    if !info.hProcess.is_null() {
        unsafe {
            CloseHandle(info.hProcess);
        }
    }
    Ok(())
}
