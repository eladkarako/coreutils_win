// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use std::ffi::OsStr;

use uutests::new_ucmd;

const NO_ARGS: &[&str] = &[];

/// Run `yes`, capture some of the output, then check exit status.
fn run(
    args: &[impl AsRef<OsStr>],
    expected: &[u8],
) {
    let result = new_ucmd!()
        .args(args)
        .run_stdout_starts_with(expected);

    // On Unix systems (not WASI), yes should be terminated by SIGPIPE when the pipe closes.
    // On WASI and Windows, there are no signals, so just check the process succeeded.
    result.success();
}

#[test]
fn test_invalid_arg() {
    new_ucmd!()
        .arg("--definitely-invalid")
        .fails_with_code(1);
}

#[test]
fn test_version() {
    new_ucmd!().arg("--version").succeeds();
}

#[test]
fn test_simple() {
    run(NO_ARGS, b"y\ny\ny\ny\n");
}

#[test]
fn test_args() {
    run(&["a", "bar", "c"], b"a bar c\na bar c\na ba");
}

#[test]
fn test_long_output() {
    run(NO_ARGS, "y\n".repeat(512 * 1024).as_bytes());
}

/// Test with an output that seems likely to get mangled in case of incomplete writes.
#[test]
fn test_long_odd_output() {
    run(
        &["abcdef"],
        "abcdef\n"
            .repeat(1024 * 1024)
            .as_bytes(),
    );
}

/// Test with an input that doesn't fit in the standard buffer.
#[test]
fn test_long_input() {
    // On Windows the command line is limited to 8191 bytes.
    // This is not actually enough to fill the buffer, but it's still nice to
    // try something long.
    const TIMES: usize = 500;
    let arg = "abcdef".repeat(TIMES) + "\n";
    let expected_out = arg.repeat(5);
    run(&[&arg[..arg.len() - 1]], expected_out.as_bytes());
}
