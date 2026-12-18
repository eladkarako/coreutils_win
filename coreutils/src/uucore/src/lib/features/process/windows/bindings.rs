// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore (Win32) JOBOBJECT JOBINFOCLASS TIMERAPC LPVOID LARGE
// spell-checker:ignore (Win32) CreateJob AssignProcess IsProcessInJob
// spell-checker:ignore (Win32) QueryInformationJobObject TerminateJobObject
// spell-checker:ignore (Win32) CreateEvent CreateWaitableTimer ResetEvent
// spell-checker:ignore (Win32) SetEvent SetWaitableTimer TerminateProcess
// spell-checker:ignore (Win32) WaitForMultipleObjects OpenProcessToken
// spell-checker:ignore (Win32) AdjustTokenPrivileges LookupPrivilegeValue
// spell-checker:ignore (Win32) GenerateConsoleCtrlEvent SetConsoleCtrlHandler
// spell-checker:ignore (Win32) GetCurrentProcess PHANDLER

//! Hand-written Win32 bindings for process control.
//!
//! These declarations back the safe [`super::sys`] wrappers: job objects,
//! console control events, waitable timers and the debug privilege. Every
//! function keeps its Windows SDK name shape via `#[link_name]`, and the
//! wrapper module is responsible for turning failures into [`std::io::Error`].

#![allow(
    non_snake_case,
    non_camel_case_types,
    dead_code,
    clippy::upper_case_acronyms
)]

use core::ffi::c_void;

/// Win32 `BOOL`.
pub type BOOL = i32;
/// Win32 `DWORD`.
pub type DWORD = u32;
/// Win32 `HANDLE`.
pub type HANDLE = *mut c_void;

pub const FALSE: BOOL = 0;

pub const TRUE: BOOL = 1;

pub const ERROR_ACCESS_DENIED: u32 = 5;

pub const ERROR_INVALID_PARAMETER: u32 = 87;

pub const ERROR_MORE_DATA: u32 = 234;

pub const WAIT_OBJECT_0: u32 = 0;

pub const WAIT_TIMEOUT: u32 = 0x102;

pub const WAIT_FAILED: u32 = 0xFFFF_FFFF;

pub const INFINITE: u32 = 0xFFFF_FFFF;

/// Console control events.
pub const CTRL_C_EVENT: u32 = 0;

pub const CTRL_BREAK_EVENT: u32 = 1;

pub const CTRL_CLOSE_EVENT: u32 = 2;

pub const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

pub const PROCESS_TERMINATE: u32 = 0x0001;

pub const PROCESS_SYNCHRONIZE: u32 = 0x0010_0000;

pub const CREATE_WAITABLE_TIMER_HIGH_RESOLUTION: u32 = 0x0000_0002;

pub const TIMER_ALL_ACCESS: u32 = 0x001F_0003;

pub const TOKEN_ADJUST_PRIVILEGES: u32 = 0x0020;

pub const SE_PRIVILEGE_ENABLED: u32 = 0x0000_0002;

/// `JOBOBJECTINFOCLASS::JobObjectBasicProcessIdList`.
pub const JOB_OBJECT_BASIC_PROCESS_ID_LIST: i32 = 3;

/// Win32 `LUID`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct LUID {
    pub LowPart: DWORD,
    pub HighPart: i32,
}

/// Win32 `LUID_AND_ATTRIBUTES`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct LUID_AND_ATTRIBUTES {
    pub Luid: LUID,
    pub Attributes: DWORD,
}

/// Win32 `TOKEN_PRIVILEGES` with room for a single privilege.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct TOKEN_PRIVILEGES {
    pub PrivilegeCount: DWORD,
    pub Privileges: [LUID_AND_ATTRIBUTES; 1],
}

/// Win32 `JOBOBJECT_BASIC_PROCESS_ID_LIST`.
///
/// `ProcessIdList` is a variable-length trailing array; the safe wrapper
/// allocates it as an array of pointer-sized slots.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct JOBOBJECT_BASIC_PROCESS_ID_LIST {
    pub NumberOfAssignedProcesses: DWORD,
    pub NumberOfProcessIdsInList: DWORD,
    pub ProcessIdList: [usize; 1],
}

/// Win32 `PHANDLER_ROUTINE`.
pub type PHANDLER_ROUTINE =
Option<unsafe extern "system" fn(ctrl_type: u32) -> BOOL>;

/// Win32 `PTIMERAPCROUTINE`.
pub type PTIMERAPCROUTINE = Option<
    unsafe extern "system" fn(
        arg: *mut c_void,
        timer_low: u32,
        timer_high: u32,
    ),
>;

/// The `SeDebugPrivilege` privilege name as NUL-terminated UTF-16.
const SE_DEBUG_NAME_UNITS: [u16; 17] = [
    b'S' as u16,
    b'e' as u16,
    b'D' as u16,
    b'e' as u16,
    b'b' as u16,
    b'u' as u16,
    b'g' as u16,
    b'P' as u16,
    b'r' as u16,
    b'i' as u16,
    b'v' as u16,
    b'i' as u16,
    b'l' as u16,
    b'e' as u16,
    b'g' as u16,
    b'e' as u16,
    0,
];
/// Win32 `SE_DEBUG_NAME`.
pub const SE_DEBUG_NAME: *const u16 =
    (&SE_DEBUG_NAME_UNITS as *const [u16; 17]).cast::<u16>();

#[link(name = "kernel32")]
unsafe extern "system" {
    #[link_name = "GetCurrentProcess"]
    pub fn get_current_process() -> HANDLE;

    #[link_name = "CreateJobObjectW"]
    pub fn create_job_object_w(
        attributes: *const c_void,
        name: *const u16,
    ) -> HANDLE;

    #[link_name = "AssignProcessToJobObject"]
    pub fn assign_process_to_job_object(
        job: HANDLE,
        process: HANDLE,
    ) -> BOOL;

    #[link_name = "TerminateJobObject"]
    pub fn terminate_job_object(
        job: HANDLE,
        exit_code: u32,
    ) -> BOOL;

    #[link_name = "IsProcessInJob"]
    pub fn is_process_in_job(
        process: HANDLE,
        job: HANDLE,
        result: *mut BOOL,
    ) -> BOOL;

    #[link_name = "QueryInformationJobObject"]
    pub fn query_information_job_object(
        job: HANDLE,
        information_class: i32,
        information: *mut c_void,
        information_length: DWORD,
        return_length: *mut DWORD,
    ) -> BOOL;

    #[link_name = "TerminateProcess"]
    pub fn terminate_process(
        process: HANDLE,
        exit_code: u32,
    ) -> BOOL;

    #[link_name = "OpenProcess"]
    pub fn open_process(
        desired_access: DWORD,
        inherit_handle: BOOL,
        process_id: DWORD,
    ) -> HANDLE;

    #[link_name = "CreateEventW"]
    pub fn create_event_w(
        attributes: *const c_void,
        manual_reset: BOOL,
        initial_state: BOOL,
        name: *const u16,
    ) -> HANDLE;

    #[link_name = "SetEvent"]
    pub fn set_event(event: HANDLE) -> BOOL;

    #[link_name = "ResetEvent"]
    pub fn reset_event(event: HANDLE) -> BOOL;

    #[link_name = "CreateWaitableTimerExW"]
    pub fn create_waitable_timer_ex_w(
        attributes: *const c_void,
        name: *const u16,
        flags: DWORD,
        desired_access: DWORD,
    ) -> HANDLE;

    #[link_name = "SetWaitableTimer"]
    pub fn set_waitable_timer(
        timer: HANDLE,
        due_time: *const i64,
        period: i32,
        completion_routine: PTIMERAPCROUTINE,
        completion_arg: *const c_void,
        resume: BOOL,
    ) -> BOOL;

    #[link_name = "WaitForMultipleObjects"]
    pub fn wait_for_multiple_objects(
        count: DWORD,
        handles: *const HANDLE,
        wait_all: BOOL,
        milliseconds: DWORD,
    ) -> DWORD;

    #[link_name = "WaitForSingleObject"]
    pub fn wait_for_single_object(
        handle: HANDLE,
        milliseconds: DWORD,
    ) -> DWORD;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    #[link_name = "OpenProcessToken"]
    pub fn open_process_token(
        process: HANDLE,
        desired_access: DWORD,
        token: *mut HANDLE,
    ) -> BOOL;

    #[link_name = "LookupPrivilegeValueW"]
    pub fn lookup_privilege_value_w(
        system_name: *const u16,
        name: *const u16,
        luid: *mut LUID,
    ) -> BOOL;

    #[link_name = "AdjustTokenPrivileges"]
    pub fn adjust_token_privileges(
        token: HANDLE,
        disable_all_privileges: BOOL,
        new_state: *const TOKEN_PRIVILEGES,
        buffer_length: DWORD,
        previous_state: *mut c_void,
        return_length: *mut DWORD,
    ) -> BOOL;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    #[link_name = "GenerateConsoleCtrlEvent"]
    pub fn generate_console_ctrl_event(
        ctrl_event: DWORD,
        process_group_id: DWORD,
    ) -> BOOL;

    #[link_name = "SetConsoleCtrlHandler"]
    pub fn set_console_ctrl_handler(
        handler: PHANDLER_ROUTINE,
        add: BOOL,
    ) -> BOOL;
}
