// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore (ToDO) ENOTDIR

use clap::builder::ValueParser;
use clap::{Arg, ArgAction, Command};
use std::ffi::OsString;
use std::fs::{read_dir, remove_dir};
use std::io::{self, Write};
use std::path::Path;
use uucore::display::Quotable;
use uucore::error::{set_exit_code, strip_errno, FromIo, UResult};
use uucore::translate;

use uucore::{format_usage, show_error};

static OPT_IGNORE_FAIL_NON_EMPTY: &str = "ignore-fail-on-non-empty";
static OPT_PARENTS: &str = "parents";
static OPT_VERBOSE: &str = "verbose";

static ARG_DIRS: &str = "dirs";

#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let matches = uucore::clap_localization::handle_clap_result(
        uu_app(),
        args,
    )?;

    let opts = Opts {
        ignore: matches.get_flag(OPT_IGNORE_FAIL_NON_EMPTY),
        parents: matches.get_flag(OPT_PARENTS),
        verbose: matches.get_flag(OPT_VERBOSE),
    };
    let mut verbose_result = Ok(());

    for path in matches
        .get_many::<OsString>(ARG_DIRS)
        .unwrap_or_default()
        .map(Path::new)
    {
        if let Err(error) = remove(path, opts, &mut verbose_result) {
            let ancestor = error.path != path;
            let Error { error, path } = error;

            if opts.ignore && dir_not_empty(&error, path) {
                continue;
            }

            set_exit_code(1);

            // A symlink ancestor fails with ENOTDIR and is reported like an operand.
            if ancestor
                && error.kind() != io::ErrorKind::NotADirectory
            {
                show_error!(
                    "{}",
                    translate!("rmdir-error-failed-to-remove-directory", "path" => path.quote(), "err" => strip_errno(&error))
                );
            } else {
                show_error!(
                    "{}",
                    translate!("rmdir-error-failed-to-remove", "path" => path.quote(), "err" => strip_errno(&error))
                );
            }
        }
    }

    verbose_result
        .map_err_context(|| translate!("common-write-error"))
}

struct Error<'a> {
    error: io::Error,
    path: &'a Path,
}

fn remove<'a>(
    mut path: &'a Path,
    opts: Opts,
    verbose_result: &mut io::Result<()>,
) -> Result<(), Error<'a>> {
    remove_single(path, opts, verbose_result)?;
    if opts.parents {
        while let Some(new) = path.parent() {
            path = new;
            if path.as_os_str().is_empty() {
                break;
            }
            remove_single(path, opts, verbose_result)?;
        }
    }
    Ok(())
}

fn remove_single<'a>(
    path: &'a Path,
    opts: Opts,
    verbose_result: &mut io::Result<()>,
) -> Result<(), Error<'a>> {
    // Defer reporting a write error until all directory removals have been attempted.
    if opts.verbose && verbose_result.is_ok() {
        *verbose_result = writeln!(
            io::stdout(),
            "{}",
            translate!("rmdir-verbose-removing-directory", "util_name" => "rmdir", "path" => path.quote())
        );
    }
    remove_dir(path).map_err(|error| Error { error, path })
}

// 145 is ERROR_DIR_NOT_EMPTY, determined experimentally.
const NOT_EMPTY_CODES: &[i32] = &[145];

// Probably incomplete, I can't find a list of possible errors for
// RemoveDirectory anywhere.
const PERHAPS_EMPTY_CODES: &[i32] = &[
    5, // ERROR_ACCESS_DENIED, found experimentally.
];

fn dir_not_empty(
    error: &io::Error,
    path: &Path,
) -> bool {
    error.raw_os_error().is_some_and(|code| {
        NOT_EMPTY_CODES.contains(&code)
            // If --ignore-fail-on-non-empty is used then we want to ignore all errors
            // for non-empty directories, even if the error was e.g. because there's
            // no permission. So we do an additional check.
            || PERHAPS_EMPTY_CODES.contains(&code)
            && read_dir(path).is_ok_and(|mut iter| iter.next().is_some())
    })
}

#[derive(Clone, Copy, Debug)]
struct Opts {
    ignore: bool,
    parents: bool,
    verbose: bool,
}

pub fn uu_app() -> Command {
    Command::new("rmdir")
        .version(uucore::crate_version!())
        .help_template(uucore::localized_help_template("rmdir"))
        .about(translate!("rmdir-about"))
        .override_usage(format_usage(&translate!("rmdir-usage")))
        .infer_long_args(true)
        .arg(
            Arg::new(OPT_IGNORE_FAIL_NON_EMPTY)
                .long(OPT_IGNORE_FAIL_NON_EMPTY)
                .help(translate!("rmdir-help-ignore-fail-non-empty"))
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new(OPT_PARENTS)
                .short('p')
                .long(OPT_PARENTS)
                .help(translate!("rmdir-help-parents"))
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new(OPT_VERBOSE)
                .short('v')
                .long(OPT_VERBOSE)
                .help(translate!("rmdir-help-verbose"))
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new(ARG_DIRS)
                .action(ArgAction::Append)
                .num_args(1..)
                .required(true)
                .value_parser(ValueParser::os_string())
                .value_hint(clap::ValueHint::DirPath),
        )
}
