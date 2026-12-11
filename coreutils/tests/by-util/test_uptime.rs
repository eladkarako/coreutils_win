// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore utmp runlevel testusr testx boottime

#![allow(clippy::cast_possible_wrap, clippy::unreadable_literal)]

use uutests::new_ucmd;

use regex::Regex;

#[test]
fn test_invalid_arg() {
    new_ucmd!()
        .arg("--definitely-invalid")
        .fails_with_code(1);
}

#[test]
fn test_uptime() {
    let result = new_ucmd!().succeeds();
    result.stdout_contains(" up ");
    // Don't check for users as it doesn't show in some CI
    // Windows has no load average; the line ends after the user count.
    result
        .stdout_does_not_contain("load average")
        .stdout_matches(
            &Regex::new(r" up .*,  \d+ users?\n$").unwrap(),
        );
}

// TODO create a similar test for macos
// This will pass
/// The utmp file operand is unix-only; any operand is rejected on Windows.
#[test]
fn test_uptime_with_file_windows() {
    new_ucmd!()
        .arg("file1")
        .fails_with_code(1)
        .stderr_contains("unexpected argument");
}

#[test]
fn test_uptime_since() {
    let re =
        Regex::new(r"\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}").unwrap();

    new_ucmd!()
        .arg("--since")
        .succeeds()
        .stdout_matches(&re);
}

#[test]
fn test_uptime_pretty_print() {
    new_ucmd!()
        .arg("-p")
        .succeeds()
        .stdout_contains("up")
        .stdout_matches(&Regex::new(r"hour|minute").unwrap());
}
