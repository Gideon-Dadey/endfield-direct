use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
    RegCloseKey, RegCreateKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};

const REG_SUBKEY: &str = r"Software\endfield-direct";
const VALUE_STARTER_PATH: &str = "StarterPath";
const VALUE_GAME_PATH: &str = "GamePath";

struct RegKey(HKEY);

impl Drop for RegKey {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}

fn to_wide_null(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

fn os_error(code: u32) -> String {
    std::io::Error::from_raw_os_error(code as i32).to_string()
}

fn open_key_read() -> Result<Option<RegKey>, String> {
    let subkey = to_wide_null(OsStr::new(REG_SUBKEY));
    let mut handle: HKEY = null_mut();
    let code = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut handle,
        )
    };
    if code == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if code != ERROR_SUCCESS {
        return Err(format!(
            "Failed to open HKCU\\{REG_SUBKEY}: {}",
            os_error(code)
        ));
    }
    Ok(Some(RegKey(handle)))
}

fn create_key_write() -> Result<RegKey, String> {
    let subkey = to_wide_null(OsStr::new(REG_SUBKEY));
    let mut handle: HKEY = null_mut();
    let code = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            null(),
            &mut handle,
            null_mut(),
        )
    };
    if code != ERROR_SUCCESS {
        return Err(format!(
            "Failed to open HKCU\\{REG_SUBKEY} for writing: {}",
            os_error(code)
        ));
    }
    Ok(RegKey(handle))
}

fn read_path_value(value_name: &str) -> Result<Option<PathBuf>, String> {
    let Some(key) = open_key_read()? else {
        return Ok(None);
    };
    let name = to_wide_null(OsStr::new(value_name));
    let mut kind: u32 = 0;
    let mut size: u32 = 0;
    let code = unsafe {
        RegQueryValueExW(
            key.0,
            name.as_ptr(),
            null(),
            &mut kind,
            null_mut(),
            &mut size,
        )
    };
    if code == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if code != ERROR_SUCCESS {
        return Err(format!(
            "Failed to read registry value {value_name}: {}",
            os_error(code)
        ));
    }
    if kind != REG_SZ || size == 0 {
        return Ok(None);
    }

    let mut buf = vec![0u16; (size as usize).div_ceil(2) + 1];
    let mut buf_bytes = (buf.len() * 2) as u32;
    let code = unsafe {
        RegQueryValueExW(
            key.0,
            name.as_ptr(),
            null(),
            &mut kind,
            buf.as_mut_ptr().cast(),
            &mut buf_bytes,
        )
    };
    if code != ERROR_SUCCESS {
        return Err(format!(
            "Failed to read registry value {value_name}: {}",
            os_error(code)
        ));
    }

    let units = (buf_bytes as usize / 2).min(buf.len());
    let trimmed_len = buf[..units].iter().position(|&c| c == 0).unwrap_or(units);
    if trimmed_len == 0 {
        return Ok(None);
    }
    Ok(Some(PathBuf::from(OsString::from_wide(
        &buf[..trimmed_len],
    ))))
}

fn write_path_value(value_name: &str, path: &Path) -> Result<(), String> {
    let key = create_key_write()?;
    let name = to_wide_null(OsStr::new(value_name));
    let data = to_wide_null(path.as_os_str());
    let code = unsafe {
        RegSetValueExW(
            key.0,
            name.as_ptr(),
            0,
            REG_SZ,
            data.as_ptr().cast(),
            (data.len() * 2) as u32,
        )
    };
    if code != ERROR_SUCCESS {
        return Err(format!(
            "Failed to write registry value {value_name}: {}",
            os_error(code)
        ));
    }
    Ok(())
}

pub fn read_starter_path() -> Result<Option<PathBuf>, String> {
    read_path_value(VALUE_STARTER_PATH)
}

pub fn write_starter_path(path: &Path) -> Result<(), String> {
    write_path_value(VALUE_STARTER_PATH, path)
}

pub fn read_game_path() -> Result<Option<PathBuf>, String> {
    read_path_value(VALUE_GAME_PATH)
}

pub fn write_game_path(path: &Path) -> Result<(), String> {
    write_path_value(VALUE_GAME_PATH, path)
}
