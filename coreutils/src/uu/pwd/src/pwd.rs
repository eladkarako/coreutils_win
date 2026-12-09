// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use clap::ArgAction;
use clap::{Arg, Command};
use std::env;
use std::io;
use std::path::PathBuf;
use uucore::format_usage;

use uucore::display::println_verbatim;

use uucore::error::{FromIo, UResult};
use uucore::show_error;

use uucore::translate;

const OPT_LOGICAL: &str = "logical";
const OPT_PHYSICAL: &str = "physical";
const ARG_OPERANDS: &str = "operands";

fn physical_path() -> io::Result<PathBuf> {
    // Resolve the current directory to its canonical absolute path.
    env::current_dir()?.canonicalize()
}

fn logical_path() -> io::Result<PathBuf> {
    // getcwd() on Windows seems to include symlinks, so this is easy.
    env::current_dir()
}

#[uucore::main(no_signals)]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let matches = uucore::clap_localization::handle_clap_result(
        uu_app(),
        args,
    )?;

    // GNU pwd ignores any non-option operands but warns about them.
    if matches.contains_id(ARG_OPERANDS) {
        show_error!(
            "{}",
            translate!("pwd-ignoring-non-option-arguments")
        );
    }

    // if POSIXLY_CORRECT is set, we want to a logical resolution.
    // This produces a different output when doing mkdir -p a/b && ln -s a/b c && cd c && pwd
    // We should get c in this case instead of a/b at the end of the path
    let cwd = if matches.get_flag(OPT_PHYSICAL) {
        physical_path()
    } else if matches.get_flag(OPT_LOGICAL)
        || env::var("POSIXLY_CORRECT").is_ok()
    {
        logical_path()
    } else {
        physical_path()
    }
        .or_else(|error| {
            Err(error).map_err_context(|| {
                translate!("pwd-error-failed-to-get-current-directory")
            })
        })?;

    // \\?\ is a prefix Windows gives to paths under certain circumstances,
    // including when canonicalizing them.
    // With the right extension trait we can remove it non-lossily, but
    // we print it lossily anyway, so no reason to bother.
    let cwd = cwd
        .to_string_lossy()
        .strip_prefix(r"\\?\")
        .map(Into::into)
        .unwrap_or(cwd);

    println_verbatim(cwd).map_err_context(|| {
        translate!("pwd-error-failed-to-print-current-directory")
    })?;
    Ok(())
}

pub fn uu_app() -> Command {
    Command::new("pwd")
        .version(uucore::crate_version!())
        .help_template(uucore::localized_help_template("pwd"))
        .about(translate!("pwd-about"))
        .override_usage(format_usage(&translate!("pwd-usage")))
        .infer_long_args(true)
        .arg(
            Arg::new(OPT_LOGICAL)
                .short('L')
                .long(OPT_LOGICAL)
                .help(translate!("pwd-help-logical"))
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new(OPT_PHYSICAL)
                .short('P')
                .long(OPT_PHYSICAL)
                .overrides_with(OPT_LOGICAL)
                .help(translate!("pwd-help-physical"))
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new(ARG_OPERANDS)
                .action(ArgAction::Append)
                .num_args(1..)
                .hide(true),
        )
}
