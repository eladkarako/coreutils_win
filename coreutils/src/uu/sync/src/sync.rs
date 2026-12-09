// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use clap::{Arg, ArgAction, Command};
use std::path::Path;
use uucore::display::Quotable;
use uucore::error::{
    get_exit_code, set_exit_code, UResult, USimpleError,
};
use uucore::format_usage;
use uucore::show_error;
use uucore::translate;

pub mod options {
    pub static FILE_SYSTEM: &str = "file-system";

    pub static DATA: &str = "data";
}

static ARG_FILES: &str = "files";

mod platform {
    use std::fs::OpenOptions;
    use std::path::Path;
    use uucore::error::{UResult, USimpleError};
    use uucore::translate;
    use uucore::wide::{FromWide, ToWide};
    use windows_sys::Win32::Foundation::{
        ERROR_NO_MORE_FILES, HANDLE, INVALID_HANDLE_VALUE, MAX_PATH,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        FindFirstVolumeW, FindNextVolumeW, FindVolumeClose,
        GetDriveTypeW,
    };
    use windows_sys::Win32::System::WindowsProgramming::DRIVE_FIXED;

    fn get_last_error() -> u32 {
        std::io::Error::last_os_error()
            .raw_os_error()
            .unwrap_or(1) as u32
    }

    fn flush_volume(name: &str) -> UResult<()> {
        let name_wide = name.to_wide_null();
        // SAFETY: `name` is a valid `str`, so `name_wide` is valid null-terminated UTF-16
        if unsafe { GetDriveTypeW(name_wide.as_ptr()) }
            != DRIVE_FIXED
        {
            return Ok(());
        }
        let sliced_name = &name[..name.len() - 1]; // eliminate trailing backslash
        let file = OpenOptions::new()
            .write(true)
            .open(sliced_name)
            .map_err(|e| {
                USimpleError::new(
                    e.raw_os_error().unwrap_or(1),
                    translate!("sync-error-create-volume-handle"),
                )
            })?;
        file.sync_all().map_err(|e| {
            USimpleError::new(
                e.raw_os_error().unwrap_or(1),
                translate!("sync-error-flush-file-buffer"),
            )
        })?;
        Ok(())
    }

    fn find_first_volume() -> UResult<(String, HANDLE)> {
        let mut name: [u16; MAX_PATH as usize] =
            [0; MAX_PATH as usize];
        // SAFETY: `name` was just constructed and in scope, `len()` is its length by definition
        let handle = unsafe {
            FindFirstVolumeW(name.as_mut_ptr(), name.len() as u32)
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(USimpleError::new(
                get_last_error() as i32,
                translate!("sync-error-find-first-volume"),
            ));
        }
        Ok((String::from_wide_null(&name), handle))
    }

    fn find_all_volumes() -> UResult<Vec<String>> {
        let (first_volume, next_volume_handle) =
            find_first_volume()?;
        let mut volumes = vec![first_volume];
        loop {
            let mut name: [u16; MAX_PATH as usize] =
                [0; MAX_PATH as usize];
            // SAFETY: `next_volume_handle` was returned by `find_first_volume`,
            // `name` was just constructed and in scope, `len()` is its length by definition
            if unsafe {
                FindNextVolumeW(
                    next_volume_handle,
                    name.as_mut_ptr(),
                    name.len() as u32,
                )
            } == 0
            {
                return match get_last_error() {
                    ERROR_NO_MORE_FILES => {
                        // SAFETY: `next_volume_handle` was returned by `find_first_volume`
                        unsafe {
                            FindVolumeClose(next_volume_handle)
                        };
                        Ok(volumes)
                    }
                    err => Err(USimpleError::new(
                        err as i32,
                        translate!("sync-error-find-next-volume"),
                    )),
                };
            }
            volumes.push(String::from_wide_null(&name));
        }
    }

    pub fn do_sync() -> UResult<()> {
        let volumes = find_all_volumes()?;
        for vol in &volumes {
            flush_volume(vol)?;
        }
        Ok(())
    }

    pub fn do_syncfs(files: &[String]) -> UResult<()> {
        for path in files {
            let vol_name = Path::new(path)
                .components()
                .next()
                .ok_or_else(|| {
                    USimpleError::new(1, translate!("sync-error-no-such-file", "file" => path))
                })?
                .as_os_str()
                .to_string_lossy()
                .into_owned();
            flush_volume(&vol_name)?;
        }
        Ok(())
    }
}

#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let matches = uucore::clap_localization::handle_clap_result(
        uu_app(),
        args,
    )?;
    let files: Vec<String> = matches
        .get_many::<String>(ARG_FILES)
        .map(|v| v.map(ToString::to_string).collect())
        .unwrap_or_default();

    if matches.get_flag(options::DATA) && files.is_empty() {
        return Err(USimpleError::new(
            1,
            translate!("sync-error-data-needs-argument"),
        ));
    }

    for f in &files {
        {
            if !Path::new(&f).exists() {
                show_error!(
                    "{}",
                    translate!("sync-error-no-such-file", "file" => f.quote())
                );
                set_exit_code(1);
            }
        }
    }

    if get_exit_code() != 0 {
        return Err(USimpleError::new(1, ""));
    }

    #[allow(clippy::if_same_then_else)]
    if matches.get_flag(options::FILE_SYSTEM) {
        if files.is_empty() {
            sync()?;
        } else {
            syncfs(&files)?;
        }
    } else if matches.get_flag(options::DATA) {} else {
        sync()?;
    }
    Ok(())
}

pub fn uu_app() -> Command {
    Command::new("sync")
        .version(uucore::crate_version!())
        .help_template(uucore::localized_help_template("sync"))
        .about(translate!("sync-about"))
        .override_usage(format_usage(&translate!("sync-usage")))
        .infer_long_args(true)
        .arg(
            Arg::new(options::FILE_SYSTEM)
                .short('f')
                .long(options::FILE_SYSTEM)
                .conflicts_with(options::DATA)
                .help(translate!("sync-help-file-system"))
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new(options::DATA)
                .short('d')
                .long(options::DATA)
                .conflicts_with(options::FILE_SYSTEM)
                .help(translate!("sync-help-data"))
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new(ARG_FILES)
                .action(ArgAction::Append)
                .value_hint(clap::ValueHint::AnyPath),
        )
}

fn sync() -> UResult<()> {
    platform::do_sync()
}

fn syncfs(files: &[String]) -> UResult<()> {
    platform::do_syncfs(files)
}
