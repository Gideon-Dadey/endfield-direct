use std::ffi::OsStr;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Threading::{
    CREATE_SUSPENDED, CreateProcessW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT,
    GetExitCodeProcess, INFINITE, InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    PROC_THREAD_ATTRIBUTE_PARENT_PROCESS, PROCESS_INFORMATION, STARTUPINFOEXW, STARTUPINFOW,
    TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject,
};

use crate::LaunchError;

struct OwnedHandle(HANDLE);

impl OwnedHandle {
    fn new(handle: HANDLE) -> Option<Self> {
        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            None
        } else {
            Some(Self(handle))
        }
    }

    fn raw(&self) -> HANDLE {
        self.0
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

/// Ends the suspended starter process on drop, including when startup fails early.
struct SuspendedProcess {
    handle: OwnedHandle,
    terminated: bool,
}

impl SuspendedProcess {
    fn new(handle: OwnedHandle) -> Self {
        Self {
            handle,
            terminated: false,
        }
    }

    fn raw(&self) -> HANDLE {
        self.handle.raw()
    }

    fn terminate(&mut self, exit_code: u32) {
        if !self.terminated {
            unsafe {
                TerminateProcess(self.handle.raw(), exit_code);
            }
            self.terminated = true;
        }
    }
}

impl Drop for SuspendedProcess {
    fn drop(&mut self) {
        self.terminate(1);
    }
}

struct ProcThreadAttrList {
    buf: Vec<usize>,
}

impl ProcThreadAttrList {
    fn new(attribute_count: u32) -> Result<Self, LaunchError> {
        let mut size: usize = 0;
        unsafe {
            InitializeProcThreadAttributeList(null_mut(), attribute_count, 0, &mut size);
        }
        if size == 0 {
            return Err(LaunchError::win32(
                "InitializeProcThreadAttributeList(size)",
            ));
        }

        let words = size.div_ceil(size_of::<usize>());
        let mut buf = vec![0usize; words];
        let ok = unsafe {
            InitializeProcThreadAttributeList(
                buf.as_mut_ptr() as LPPROC_THREAD_ATTRIBUTE_LIST,
                attribute_count,
                0,
                &mut size,
            )
        };
        if ok == 0 {
            return Err(LaunchError::win32("InitializeProcThreadAttributeList"));
        }
        Ok(Self { buf })
    }

    fn as_mut_ptr(&mut self) -> LPPROC_THREAD_ATTRIBUTE_LIST {
        self.buf.as_mut_ptr() as LPPROC_THREAD_ATTRIBUTE_LIST
    }

    /// Sets `PROC_THREAD_ATTRIBUTE_PARENT_PROCESS`.
    ///
    /// SAFETY: `parent_handle` must remain valid at the same memory address until
    /// `self` is dropped (Win32 stores the pointer rather than copying the handle).
    unsafe fn set_parent_process(&mut self, parent_handle: *mut HANDLE) -> Result<(), LaunchError> {
        let ok = unsafe {
            UpdateProcThreadAttribute(
                self.as_mut_ptr(),
                0,
                PROC_THREAD_ATTRIBUTE_PARENT_PROCESS as usize,
                parent_handle.cast(),
                size_of::<HANDLE>(),
                null_mut(),
                null_mut(),
            )
        };
        if ok == 0 {
            return Err(LaunchError::win32("UpdateProcThreadAttribute"));
        }
        Ok(())
    }
}

impl Drop for ProcThreadAttrList {
    fn drop(&mut self) {
        unsafe {
            DeleteProcThreadAttributeList(self.as_mut_ptr());
        }
    }
}

fn to_wide_null(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

fn build_cmdline(exe: &Path, extra_args: Option<&OsStr>) -> Vec<u16> {
    let mut cmd = Vec::new();
    cmd.push(b'"' as u16);
    cmd.extend(exe.as_os_str().encode_wide());
    cmd.push(b'"' as u16);
    if let Some(args) = extra_args {
        let encoded: Vec<u16> = args.encode_wide().collect();
        if encoded
            .iter()
            .any(|&c| c != b' ' as u16 && c != b'\t' as u16)
        {
            cmd.push(b' ' as u16);
            cmd.extend(encoded);
        }
    }
    cmd.push(0);
    cmd
}

/// Creates `starter_exe` suspended, runs `game_exe` with that process as its
/// parent (`PROC_THREAD_ATTRIBUTE_PARENT_PROCESS`), waits for `game_exe` to
/// exit, ends the suspended starter, and returns the game's exit code.
pub(crate) fn launch_with_spoofed_parent(
    starter_exe: &Path,
    game_exe: &Path,
    extra_args: Option<&OsStr>,
) -> Result<u32, LaunchError> {
    let starter_app = to_wide_null(starter_exe.as_os_str());
    let mut starter_cmd = build_cmdline(starter_exe, None);
    let starter_dir = starter_exe.parent().map(|p| to_wide_null(p.as_os_str()));

    let mut starter_si: STARTUPINFOW = unsafe { zeroed() };
    starter_si.cb = size_of::<STARTUPINFOW>() as u32;
    let mut starter_pi: PROCESS_INFORMATION = unsafe { zeroed() };

    let ok = unsafe {
        CreateProcessW(
            starter_app.as_ptr(),
            starter_cmd.as_mut_ptr(),
            null(),
            null(),
            0,
            CREATE_SUSPENDED,
            null(),
            starter_dir.as_ref().map_or(null(), |v| v.as_ptr()),
            &starter_si,
            &mut starter_pi,
        )
    };
    if ok == 0 {
        return Err(LaunchError::win32("CreateProcessW(starter)"));
    }

    let _starter_thread = OwnedHandle::new(starter_pi.hThread);
    let mut starter = SuspendedProcess::new(
        OwnedHandle::new(starter_pi.hProcess)
            .ok_or_else(|| LaunchError::win32("CreateProcessW(starter handle)"))?,
    );

    // Must outlive `attr_list` because Win32 keeps the pointer passed to UpdateProcThreadAttribute.
    let mut parent_handle: HANDLE = starter.raw();
    let game_process = {
        let mut attr_list = ProcThreadAttrList::new(1)?;
        unsafe {
            attr_list.set_parent_process(&mut parent_handle)?;
        }

        let game_app = to_wide_null(game_exe.as_os_str());
        let mut game_cmd = build_cmdline(game_exe, extra_args);
        let game_dir = game_exe.parent().map(|p| to_wide_null(p.as_os_str()));

        let mut six: STARTUPINFOEXW = unsafe { zeroed() };
        six.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        six.lpAttributeList = attr_list.as_mut_ptr();
        let mut game_pi: PROCESS_INFORMATION = unsafe { zeroed() };

        let ok = unsafe {
            CreateProcessW(
                game_app.as_ptr(),
                game_cmd.as_mut_ptr(),
                null(),
                null(),
                0,
                EXTENDED_STARTUPINFO_PRESENT,
                null(),
                game_dir.as_ref().map_or(null(), |v| v.as_ptr()),
                &six.StartupInfo,
                &mut game_pi,
            )
        };
        if ok == 0 {
            return Err(LaunchError::win32("CreateProcessW(game)"));
        }

        let _game_thread = OwnedHandle::new(game_pi.hThread);
        OwnedHandle::new(game_pi.hProcess)
            .ok_or_else(|| LaunchError::win32("CreateProcessW(game handle)"))?
    };

    let waited = unsafe { WaitForSingleObject(game_process.raw(), INFINITE) };
    if waited != WAIT_OBJECT_0 {
        return Err(LaunchError::win32("WaitForSingleObject(game)"));
    }

    let mut exit_code: u32 = 1;
    let ok = unsafe { GetExitCodeProcess(game_process.raw(), &mut exit_code) };
    if ok == 0 {
        return Err(LaunchError::win32("GetExitCodeProcess(game)"));
    }

    starter.terminate(0);
    Ok(exit_code)
}

pub(crate) fn last_win32_error() -> u32 {
    unsafe { GetLastError() }
}
