// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore (words) symdir somefakedir

use std::path::PathBuf;

use uutests::at_and_ucmd;
use uutests::new_ucmd;
use uutests::util::UCommand;

#[test]
fn test_invalid_arg() {
    new_ucmd!()
        .arg("--definitely-invalid")
        .fails_with_code(1);
}

#[test]
fn test_default() {
    let (at, mut ucmd) = at_and_ucmd!();
    ucmd.succeeds()
        .stdout_is(at.root_dir_resolved() + "\n");
}

#[test]
fn test_ignores_non_option_arguments() {
    // GNU pwd ignores non-option operands, warning on stderr but exiting 0.
    let (at, mut ucmd) = at_and_ucmd!();
    ucmd.arg("will-fail")
        .succeeds()
        .stdout_is(at.root_dir_resolved() + "\n")
        .stderr_is("pwd: ignoring non-option arguments\n");
}

struct Env {
    ucmd: UCommand,
    at.mkdir("subdir");
    // Note: on Windows this requires admin permissions
    at.symlink_dir("subdir", "symdir");
    let root = PathBuf::from(at.root_dir_resolved());
    ucmd.current_dir(root.join("symdir"));

    Env {
        ucmd,
        ucmd.arg("-L")
            .env("PWD", "/somefakedir")
            .succeeds()
            .stdout_is(at.root_dir_resolved() + "\n");
    }

    #[test]
    fn test_wrong_logical() {
        let mut env = symlinked_env();
        env.ucmd
           .arg("-L")
           .env("PWD", env.root)
           .succeeds()
           .stdout_is(env.subdir + "\n");
    }

    #[test]
    fn test_redundant_logical() {
        let mut env = symlinked_env();
        env.ucmd
           .arg("-L")
           .env("PWD", Path::new(&env.symdir).join("."))
           .succeeds()
           .stdout_is(env.subdir + "\n");
    }

    #[test]
    fn test_relative_logical() {
        let mut env = symlinked_env();
        env.ucmd
           .arg("-L")
           .env("PWD", ".")
           .succeeds()
           .stdout_is(env.subdir + "\n");
    }
}
