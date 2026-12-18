// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore (Win32) ACL DACL SACL PACL PSID PSECURITY HLOCAL LPVOID
// spell-checker:ignore (Win32) GENERIC LUID DesiredAccess Impersonation
// spell-checker:ignore (Win32) advapi GetNamedSecurityInfo AccessCheck
// spell-checker:ignore (Win32) DuplicateToken EqualSid GetTokenInformation
// spell-checker:ignore (Win32) MapGenericMask OpenProcessToken GetCurrentProcess
// spell-checker:ignore (Win32) LocalFree TOKEN_INFORMATION_CLASS

//! Hand-written Win32 security bindings for the `test` utility.
//!
//! The utility asks the Windows access-control API whether a path can be
//! read, written, or executed. Only the calls needed for that question are
//! declared here; everything stays `unsafe` and the wrapper module in
//! `windows.rs` turns the results into [`std::io::Result`] and borrowed SIDs.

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
/// Win32 `HLOCAL`, the type returned by [`local_free`].
pub type HLOCAL = *mut c_void;
/// Win32 `PSID`, an opaque SID pointer.
pub type PSID = *mut c_void;
/// Win32 `PSECURITY_DESCRIPTOR`.
pub type PSECURITY_DESCRIPTOR = *mut c_void;
/// Win32 `PACL`.
pub type PACL = *mut c_void;

/// Win32 `SECURITY_INFORMATION`.
pub type SECURITY_INFORMATION = u32;
/// Win32 `OBJECT_SECURITY_INFORMATION`.
pub type OBJECT_SECURITY_INFORMATION = u32;
/// Win32 `TOKEN_ACCESS_MASK`.
pub type TOKEN_ACCESS_MASK = u32;
/// Win32 `SECURITY_IMPERSONATION_LEVEL`.
pub type SECURITY_IMPERSONATION_LEVEL = i32;

pub const ERROR_SUCCESS: u32 = 0;

pub const ERROR_ACCESS_DENIED: u32 = 5;

pub const OWNER_SECURITY_INFORMATION: SECURITY_INFORMATION =
    0x0000_0001;

pub const GROUP_SECURITY_INFORMATION: SECURITY_INFORMATION =
    0x0000_0002;

pub const DACL_SECURITY_INFORMATION: SECURITY_INFORMATION =
    0x0000_0004;

/// `SE_OBJECT_TYPE::SE_FILE_OBJECT`.
pub const SE_FILE_OBJECT: i32 = 1;

pub const TOKEN_DUPLICATE: TOKEN_ACCESS_MASK = 0x0002;

pub const TOKEN_QUERY: TOKEN_ACCESS_MASK = 0x0008;

/// `SECURITY_IMPERSONATION_LEVEL::SecurityImpersonation`.
pub const SECURITY_IMPERSONATION: SECURITY_IMPERSONATION_LEVEL = 2;

/// `TOKEN_INFORMATION_CLASS::TokenOwner`.
pub const TOKEN_OWNER_CLASS: i32 = 4;
/// `TOKEN_INFORMATION_CLASS::TokenPrimaryGroup`.
pub const TOKEN_PRIMARY_GROUP_CLASS: i32 = 5;

pub const STANDARD_RIGHTS_REQUIRED: DWORD = 0x000F_0000;

pub const STANDARD_RIGHTS_READ: DWORD = 0x0002_0000;

pub const STANDARD_RIGHTS_WRITE: DWORD = 0x0002_0000;

pub const STANDARD_RIGHTS_EXECUTE: DWORD = 0x0002_0000;

pub const SYNCHRONIZE: DWORD = 0x0010_0000;

pub const FILE_READ_DATA: DWORD = 0x0001;

pub const FILE_WRITE_DATA: DWORD = 0x0002;

pub const FILE_APPEND_DATA: DWORD = 0x0004;

pub const FILE_READ_EA: DWORD = 0x0008;

pub const FILE_WRITE_EA: DWORD = 0x0010;

pub const FILE_EXECUTE: DWORD = 0x0020;

pub const FILE_READ_ATTRIBUTES: DWORD = 0x0080;

pub const FILE_WRITE_ATTRIBUTES: DWORD = 0x0100;

pub const FILE_GENERIC_READ: DWORD = STANDARD_RIGHTS_READ
    | FILE_READ_DATA
    | FILE_READ_ATTRIBUTES
    | FILE_READ_EA
    | SYNCHRONIZE;

pub const FILE_GENERIC_WRITE: DWORD = STANDARD_RIGHTS_WRITE
    | FILE_WRITE_DATA
    | FILE_APPEND_DATA
    | FILE_WRITE_ATTRIBUTES
    | FILE_WRITE_EA
    | SYNCHRONIZE;

pub const FILE_GENERIC_EXECUTE: DWORD = STANDARD_RIGHTS_EXECUTE
    | FILE_EXECUTE
    | FILE_READ_ATTRIBUTES
    | SYNCHRONIZE;

pub const FILE_ALL_ACCESS: DWORD =
    STANDARD_RIGHTS_REQUIRED | SYNCHRONIZE | 0x1FF;

/// Win32 `GENERIC_MAPPING`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct GENERIC_MAPPING {
    pub GenericRead: DWORD,
    pub GenericWrite: DWORD,
    pub GenericExecute: DWORD,
    pub GenericAll: DWORD,
}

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

/// Win32 `PRIVILEGE_SET` with room for a single privilege.
///
/// The `test` utility only asks whether file access is granted; no file right
/// is ever granted by a privilege, so one entry covers the whole answer.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PRIVILEGE_SET {
    pub PrivilegeCount: DWORD,
    pub Control: DWORD,
    pub Privilege: [LUID_AND_ATTRIBUTES; 1],
}

#[link(name = "advapi32")]
unsafe extern "system" {
    #[link_name = "GetNamedSecurityInfoW"]
    pub fn get_named_security_info_w(
        object_name: *const u16,
        object_type: i32,
        security_info: SECURITY_INFORMATION,
        owner: *mut PSID,
        group: *mut PSID,
        dacl: *mut PACL,
        sacl: *mut PACL,
        descriptor: *mut PSECURITY_DESCRIPTOR,
    ) -> DWORD;

    #[link_name = "AccessCheck"]
    pub fn access_check(
        descriptor: PSECURITY_DESCRIPTOR,
        client_token: HANDLE,
        desired_access: DWORD,
        generic_mapping: *const GENERIC_MAPPING,
        privilege_set: *mut PRIVILEGE_SET,
        privilege_set_length: *mut DWORD,
        granted_access: *mut DWORD,
        access_status: *mut BOOL,
    ) -> BOOL;

    #[link_name = "DuplicateToken"]
    pub fn duplicate_token(
        existing_token: HANDLE,
        impersonation_level: SECURITY_IMPERSONATION_LEVEL,
        duplicate_token: *mut HANDLE,
    ) -> BOOL;

    #[link_name = "EqualSid"]
    pub fn equal_sid(
        sid1: PSID,
        sid2: PSID,
    ) -> BOOL;

    #[link_name = "GetTokenInformation"]
    pub fn get_token_information(
        token: HANDLE,
        information_class: i32,
        information: *mut c_void,
        information_length: DWORD,
        return_length: *mut DWORD,
    ) -> BOOL;

    #[link_name = "MapGenericMask"]
    pub fn map_generic_mask(
        access_mask: *mut DWORD,
        generic_mapping: *const GENERIC_MAPPING,
    );

    #[link_name = "OpenProcessToken"]
    pub fn open_process_token(
        process: HANDLE,
        desired_access: TOKEN_ACCESS_MASK,
        token: *mut HANDLE,
    ) -> BOOL;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    #[link_name = "LocalFree"]
    pub fn local_free(memory: HLOCAL) -> HLOCAL;

    #[link_name = "GetCurrentProcess"]
    pub fn get_current_process() -> HANDLE;
}
