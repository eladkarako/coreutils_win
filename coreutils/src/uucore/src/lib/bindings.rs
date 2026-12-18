// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore (Win32) BOOL DWORD FILETIME HANDLE LPWSTR LPCWSTR WTS INFOW
// spell-checker:ignore (Win32) SetThreadErrorMode GetTickCount GetUserName
// spell-checker:ignore (Win32) GetDiskFreeSpace GetVolumePathName GetFileInformation
// spell-checker:ignore (Win32) DeviceIoControl FindFirstVolume FindNextVolume
// spell-checker:ignore (Win32) GetLogicalDrives GetDriveType WNetGetConnection
// spell-checker:ignore (Win32) WTSEnumerateSessions WTSFreeMemory WTSQuerySessionInformation
// spell-checker:ignore (Win32) GetThreadPreferredUILanguages WideCharToMultiByte
// spell-checker:ignore (Win32) SetThreadPreferredUILanguages FILE_NAME_INFO
// spell-checker:ignore (Win32) FSCTL_SET_SPARSE SEM_FAILCRITICALERRORS DRIVE_REMOTE

//! Minimal, hand-written Win32 bindings.
//!
//! This module replaces the `windows-sys` crate for the Windows calls used by
//! `uucore` and the utilities. Declarations stay close to the Windows SDK:
//! every imported function is declared in a `#[link]` block under its snake
//! case Rust name, with the exported symbol named by `#[link_name]`. All
//! unmanaged work is `unsafe`, and the safe helpers below turn Win32 success
//! flags and `GetLastError` into ordinary Rust results.
//!
//! # Safety contract
//!
//! The raw functions have the same preconditions as their Windows SDK
//! counterparts. Prefer the [`Win32Error`]-returning helpers where possible;
//! they attach the failing operation and the Win32 error text to the error.

#![allow(
    non_snake_case,
    non_camel_case_types,
    dead_code,
    clippy::upper_case_acronyms
)]

use core::ffi::c_void;
use std::ffi::OsStr;
use std::io;
use std::os::windows::ffi::OsStrExt;

/// Win32 `BOOL`: non-zero is true.
pub type BOOL = i32;
/// Win32 `DWORD`.
pub type DWORD = u32;
/// Win32 `HANDLE`.
pub type HANDLE = *mut c_void;
/// NUL-terminated UTF-16 input string.
pub type LPCWSTR = *const u16;
/// UTF-16 output buffer.
pub type LPWSTR = *mut u16;

pub const TRUE: BOOL = 1;

pub const FALSE: BOOL = 0;

pub const MAX_PATH: u32 = 260;

pub const UNLEN: u32 = 256;

pub const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;

pub const ERROR_SUCCESS: u32 = 0;

pub const NO_ERROR: u32 = 0;

pub const ERROR_INVALID_FUNCTION: u32 = 1;

pub const ERROR_PATH_NOT_FOUND: u32 = 3;

pub const ERROR_ACCESS_DENIED: u32 = 5;

pub const ERROR_NOT_ENOUGH_MEMORY: u32 = 8;

pub const ERROR_NO_MORE_FILES: u32 = 18;

pub const ERROR_NOT_SUPPORTED: u32 = 50;

pub const ERROR_INVALID_PARAMETER: u32 = 87;

pub const ERROR_MORE_DATA: u32 = 234;

pub const FILE_ATTRIBUTE_SPARSE_FILE: u32 = 0x0000_0200;

pub const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;

pub const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;

pub const FILE_FLAG_SEQUENTIAL_SCAN: u32 = 0x0800_0000;

pub const FSCTL_SET_SPARSE: u32 = 0x0009_00c4;

/// Access right requested when probing whether a file can be deleted.
pub const DELETE: u32 = 0x0001_0000;

pub const FILE_SHARE_READ: u32 = 1;

pub const FILE_SHARE_WRITE: u32 = 2;

pub const SEM_FAILCRITICALERRORS: u32 = 0x0001;

pub const DRIVE_REMOTE: u32 = 4;

pub const DRIVE_FIXED: u32 = 3;

pub const DETACHED_PROCESS: u32 = 0x0000_0008;

pub const ABOVE_NORMAL_PRIORITY_CLASS: u32 = 0x0000_8000;

pub const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;

pub const HIGH_PRIORITY_CLASS: u32 = 0x0000_0080;

pub const IDLE_PRIORITY_CLASS: u32 = 0x0000_0040;

pub const NORMAL_PRIORITY_CLASS: u32 = 0x0000_0020;

pub const REALTIME_PRIORITY_CLASS: u32 = 0x0000_0100;

pub const PROCESS_SYNCHRONIZE: u32 = 0x0010_0000;

pub const WAIT_OBJECT_0: u32 = 0;

pub const WAIT_FAILED: u32 = 0xFFFF_FFFF;

pub const FILE_NAME_INFO_CLASS: i32 = 2;

pub const FILE_STANDARD_INFO_CLASS: i32 = 1;

pub const FILE_ID_INFO_CLASS: i32 = 18;

/// `GetFinalPathNameByHandleW` flags.
pub const FILE_NAME_NORMALIZED: u32 = 0;

pub const FILE_NAME_OPENED: u32 = 8;

pub const VOLUME_NAME_NT: u32 = 2;

pub const CP_UTF8: u32 = 65_001;

pub const MUI_LANGUAGE_NAME: u32 = 0x0000_0008;

pub const MUI_MERGE_USER_FALLBACK: u32 = 0x0000_0020;

/// `WTS_INFO_CLASS::WTSUserName`.
pub const WTS_USER_NAME: i32 = 5;

pub const WTS_CURRENT_SERVER_HANDLE: HANDLE = std::ptr::null_mut();

/// Win32 `FILETIME`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct FILETIME {
    pub dwLowDateTime: DWORD,
    pub dwHighDateTime: DWORD,
}

/// Win32 `BY_HANDLE_FILE_INFORMATION`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct BY_HANDLE_FILE_INFORMATION {
    pub dwFileAttributes: DWORD,
    pub ftCreationTime: FILETIME,
    pub ftLastAccessTime: FILETIME,
    pub ftLastWriteTime: FILETIME,
    pub dwVolumeSerialNumber: DWORD,
    pub nFileSizeHigh: DWORD,
    pub nFileSizeLow: DWORD,
    pub nNumberOfLinks: DWORD,
    pub nFileIndexHigh: DWORD,
    pub nFileIndexLow: DWORD,
}

/// Win32 `WTS_SESSION_INFOW`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct WTS_SESSION_INFOW {
    pub SessionId: DWORD,
    pub pWinStationName: LPWSTR,
    pub State: DWORD,
}

/// Win32 `SYSTEMTIME`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct SYSTEMTIME {
    pub wYear: u16,
    pub wMonth: u16,
    pub wDayOfWeek: u16,
    pub wDay: u16,
    pub wHour: u16,
    pub wMinute: u16,
    pub wSecond: u16,
    pub wMilliseconds: u16,
}

/// Win32 `FILE_ID_128`: sixteen raw identifier bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct FILE_ID_128(pub [u8; 16]);

/// Win32 `FILE_ID_INFO`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct FILE_ID_INFO {
    pub VolumeSerialNumber: u64,
    pub FileId: FILE_ID_128,
}

/// Win32 `FILE_STANDARD_INFO`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct FILE_STANDARD_INFO {
    pub AllocationSize: i64,
    pub EndOfFile: i64,
    pub NumberOfLinks: DWORD,
    pub DeletePending: u8,
    pub Directory: u8,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    #[link_name = "GetDiskFreeSpaceW"]
    pub fn get_disk_free_space_w(
        root: LPCWSTR,
        sectors_per_cluster: *mut DWORD,
        bytes_per_sector: *mut DWORD,
        free_clusters: *mut DWORD,
        total_clusters: *mut DWORD,
    ) -> BOOL;

    #[link_name = "GetDiskFreeSpaceExW"]
    pub fn get_disk_free_space_ex_w(
        directory: LPCWSTR,
        free_bytes_available_to_caller: *mut u64,
        total_bytes: *mut u64,
        total_free_bytes: *mut u64,
    ) -> BOOL;

    #[link_name = "GetVolumePathNameW"]
    pub fn get_volume_path_name_w(
        file_name: LPCWSTR,
        volume_path_name: LPWSTR,
        buffer_length: DWORD,
    ) -> BOOL;

    #[link_name = "GetVolumeInformationW"]
    pub fn get_volume_information_w(
        root: LPCWSTR,
        volume_name: LPWSTR,
        volume_name_size: DWORD,
        volume_serial: *mut DWORD,
        max_component_length: *mut DWORD,
        file_system_flags: *mut DWORD,
        file_system_name: LPWSTR,
        file_system_name_size: DWORD,
    ) -> BOOL;

    #[link_name = "GetVolumePathNamesForVolumeNameW"]
    pub fn get_volume_path_names_for_volume_name_w(
        volume_name: LPCWSTR,
        volume_path_names: LPWSTR,
        buffer_length: DWORD,
        return_length: *mut DWORD,
    ) -> BOOL;

    #[link_name = "GetFileInformationByHandle"]
    pub fn get_file_information_by_handle(
        file: HANDLE,
        information: *mut BY_HANDLE_FILE_INFORMATION,
    ) -> BOOL;

    #[link_name = "GetFileInformationByHandleEx"]
    pub fn get_file_information_by_handle_ex(
        file: HANDLE,
        class: i32,
        information: *mut c_void,
        size: DWORD,
    ) -> BOOL;

    #[link_name = "DeviceIoControl"]
    pub fn device_io_control(
        device: HANDLE,
        control_code: DWORD,
        in_buffer: *const c_void,
        in_buffer_size: DWORD,
        out_buffer: *mut c_void,
        out_buffer_size: DWORD,
        bytes_returned: *mut DWORD,
        overlapped: *mut c_void,
    ) -> BOOL;

    #[link_name = "FindFirstVolumeW"]
    pub fn find_first_volume_w(
        name: LPWSTR,
        length: DWORD,
    ) -> HANDLE;

    #[link_name = "FindNextVolumeW"]
    pub fn find_next_volume_w(
        handle: HANDLE,
        name: LPWSTR,
        length: DWORD,
    ) -> BOOL;

    #[link_name = "FindVolumeClose"]
    pub fn find_volume_close(handle: HANDLE) -> BOOL;

    #[link_name = "GetLogicalDrives"]
    pub fn get_logical_drives() -> DWORD;

    #[link_name = "GetDriveTypeW"]
    pub fn get_drive_type_w(root: LPCWSTR) -> DWORD;

    #[link_name = "GetUserNameW"]
    pub fn get_user_name_w(
        buffer: LPWSTR,
        length: *mut DWORD,
    ) -> BOOL;

    #[link_name = "SetThreadErrorMode"]
    pub fn set_thread_error_mode(
        new_mode: DWORD,
        old_mode: *mut DWORD,
    ) -> BOOL;

    #[link_name = "GetFinalPathNameByHandleW"]
    pub fn get_final_path_name_by_handle_w(
        file: HANDLE,
        path: LPWSTR,
        path_length: DWORD,
        flags: DWORD,
    ) -> DWORD;

    #[link_name = "OpenProcess"]
    pub fn open_process(
        desired_access: DWORD,
        inherit_handle: BOOL,
        process_id: DWORD,
    ) -> HANDLE;

    #[link_name = "WaitForSingleObject"]
    pub fn wait_for_single_object(
        handle: HANDLE,
        milliseconds: DWORD,
    ) -> DWORD;

    #[link_name = "CloseHandle"]
    pub fn close_handle(handle: HANDLE) -> BOOL;

    #[link_name = "SetSystemTime"]
    pub fn set_system_time(system_time: *const SYSTEMTIME) -> BOOL;
}

#[link(name = "mpr")]
unsafe extern "system" {
    #[link_name = "WNetGetConnectionW"]
    pub fn w_net_get_connection_w(
        local_name: LPCWSTR,
        remote_name: LPWSTR,
        length: *mut DWORD,
    ) -> DWORD;
}

#[link(name = "wtsapi32")]
unsafe extern "system" {
    #[link_name = "WTSEnumerateSessionsW"]
    pub fn wts_enumerate_sessions_w(
        server: HANDLE,
        reserved: DWORD,
        version: DWORD,
        sessions: *mut *mut WTS_SESSION_INFOW,
        count: *mut DWORD,
    ) -> BOOL;

    #[link_name = "WTSQuerySessionInformationW"]
    pub fn wts_query_session_information_w(
        server: HANDLE,
        session_id: DWORD,
        info_class: i32,
        buffer: *mut LPWSTR,
        bytes_returned: *mut DWORD,
    ) -> BOOL;

    #[link_name = "WTSFreeMemory"]
    pub fn wts_free_memory(memory: *mut c_void);
}

#[link(name = "kernel32")]
unsafe extern "system" {
    #[link_name = "GetTickCount64"]
    pub fn get_tick_count_64() -> u64;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    #[link_name = "GetThreadPreferredUILanguages"]
    pub fn get_thread_preferred_ui_languages(
        flags: DWORD,
        number_of_languages: *mut DWORD,
        languages_buffer: *mut u16,
        buffer_size: *mut DWORD,
    ) -> BOOL;

    #[link_name = "SetThreadPreferredUILanguages"]
    pub fn set_thread_preferred_ui_languages(
        flags: DWORD,
        languages_buffer: *const u16,
        number_of_languages: *mut DWORD,
    ) -> BOOL;

    #[link_name = "WideCharToMultiByte"]
    pub fn wide_char_to_multi_byte(
        code_page: u32,
        flags: DWORD,
        wide: LPCWSTR,
        wide_length: i32,
        narrow: *mut u8,
        narrow_length: i32,
        default_char: *const u8,
        used_default_char: *mut BOOL,
    ) -> i32;
}

/// The last Win32 error, as an [`io::Error`].
#[inline]
pub fn last_error() -> io::Error {
    io::Error::last_os_error()
}

/// A Win32 call that failed, enriched with the operation name through `anyhow`.
#[derive(Debug)]
pub struct Win32Error(anyhow::Error);

impl Win32Error {
    /// Capture `GetLastError` and describe the operation that failed.
    pub fn last(operation: &str) -> Self {
        let error = anyhow::Error::new(last_error())
            .context(format!("{operation} failed"));
        Self(error)
    }
}

impl std::fmt::Display for Win32Error {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

impl std::error::Error for Win32Error {}

impl crate::error::UError for Win32Error {}

/// Result of a safe Win32 helper.
pub type WinResult<T> = Result<T, Win32Error>;

/// Accepts a Win32 success flag (`BOOL`), or reports `GetLastError`.
#[inline]
pub fn cvt_bool(ok: BOOL) -> io::Result<()> {
    if ok == FALSE {
        Err(last_error())
    } else {
        Ok(())
    }
}

/// Accepts a handle-returning Win32 call, or reports `GetLastError`.
#[inline]
pub fn cvt_handle(handle: HANDLE) -> io::Result<HANDLE> {
    if handle.is_null() || handle == INVALID_HANDLE_VALUE {
        Err(last_error())
    } else {
        Ok(handle)
    }
}

/// [`cvt_bool`] with the failing operation attached through `anyhow`.
#[inline]
pub fn cvt_bool_ctx(
    operation: &str,
    ok: BOOL,
) -> WinResult<()> {
    if ok == FALSE {
        Err(Win32Error::last(operation))
    } else {
        Ok(())
    }
}

/// [`cvt_handle`] with the failing operation attached through `anyhow`.
#[inline]
pub fn cvt_handle_ctx(
    operation: &str,
    handle: HANDLE,
) -> WinResult<HANDLE> {
    if handle.is_null() || handle == INVALID_HANDLE_VALUE {
        Err(Win32Error::last(operation))
    } else {
        Ok(handle)
    }
}

/// Converts an [`io::Result`] into an [`anyhow::Result`], attaching context.
#[inline]
pub fn io_context<T>(
    operation: &str,
    result: io::Result<T>,
) -> anyhow::Result<T> {
    result.map_err(|error| {
        anyhow::Error::new(error)
            .context(format!("{operation} failed"))
    })
}

/// Encode an OS string as NUL-terminated UTF-16.
pub fn wide_null(value: &OsStr) -> Vec<u16> {
    value
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}
