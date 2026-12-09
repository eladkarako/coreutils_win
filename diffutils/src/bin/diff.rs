// This file is part of the uutils diffutils package.
//
// For the full copyright and license information, please view the LICENSE-*
// files that was distributed with this source code.

use std::process::ExitCode;

fn main() -> ExitCode {
    diffutilslib::diff::main(std::env::args_os().peekable())
}
