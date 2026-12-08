use std::ffi::{OsStr, OsString};
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;
use std::ptr::null_mut;

use windows_sys::Win32::UI::Controls::Dialogs::{
    CommDlgExtendedError, GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR,
    OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};

fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn open_file_dialog(title: &str, filter: &str) -> Result<Option<PathBuf>, String> {
    let title_wide = to_wide_null(title);
    let filter_wide: Vec<u16> = filter.encode_utf16().collect();
    let mut file_buf = vec![0u16; 32768];

    let mut ofn: OPENFILENAMEW = unsafe { zeroed() };
    ofn.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    ofn.lpstrFilter = filter_wide.as_ptr();
    ofn.lpstrFile = file_buf.as_mut_ptr();
    ofn.nMaxFile = file_buf.len() as u32;
    ofn.lpstrTitle = title_wide.as_ptr();
    ofn.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        let err = unsafe { CommDlgExtendedError() };
        if err == 0 {
            return Ok(None);
        }
        return Err(format!(
            "Failed to open file dialog (CommDlg error 0x{err:04x})"
        ));
    }

    let len = file_buf
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(file_buf.len());
    Ok(Some(PathBuf::from(OsString::from_wide(&file_buf[..len]))))
}

pub fn pick_starter_exe() -> Result<Option<PathBuf>, String> {
    open_file_dialog(
        "Choose the official launcher (Launcher.exe or Games.exe)",
        "Official launcher (Launcher.exe or Games.exe)\0Launcher.exe;Games.exe\0Programs (*.exe)\0*.exe\0All files (*.*)\0*.*\0\0",
    )
}

pub fn pick_game_exe() -> Result<Option<PathBuf>, String> {
    open_file_dialog(
        "Choose Endfield.exe",
        "Endfield.exe\0Endfield.exe\0Programs (*.exe)\0*.exe\0All files (*.*)\0*.*\0\0",
    )
}

pub fn show_error_box(title: &str, message: &str) {
    let title_wide = to_wide_null(title);
    let message_wide = to_wide_null(message);
    unsafe {
        MessageBoxW(
            null_mut(),
            message_wide.as_ptr(),
            title_wide.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}
