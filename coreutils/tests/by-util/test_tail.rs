// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore (ToDO) abcdefghijklmnopqrstuvwxyz efghijklmnopqrstuvwxyz vwxyz emptyfile file siette ocho nueve diez MULT watchme nofile wxyz cdefghijkl hijklmnop retargeted
// spell-checker:ignore (libs) kqueue ELOOP EISDIR FSIZE setrlimit SIGXFSZ
// spell-checker:ignore (jargon) tailable untailable datasame runneradmin tmpi
// spell-checker:ignore (cmd) taskkill

#![allow(
    clippy::unicode_not_nfc,
    clippy::cast_lossless,
    clippy::cast_possible_truncation
)]

use pretty_assertions::assert_eq;
use rand::distr::Alphanumeric;
use rstest::rstest;

use std::char::from_digit;
use std::fs::File;
use std::io::Write;
use std::io::{Seek, SeekFrom};

use std::process::Stdio;
use tail::chunks::BUFFER_SIZE as CHUNK_BUFFER_SIZE;

use uutests::at_and_ucmd;
use uutests::new_ucmd;
use uutests::random::{AlphanumericNewline, RandomizedString};

use uutests::util::TestScenario;

use uutests::util_name;

const FOOBAR_TXT: &str = "foobar.txt";
const FOOBAR_2_TXT: &str = "foobar2.txt";
const FOOBAR_WITH_NULL_TXT: &str = "foobar_with_null.txt";

#[allow(dead_code)]
const FOLLOW_NAME_TXT: &str = "follow_name.txt";

#[allow(dead_code)]
const FOLLOW_NAME_SHORT_EXP: &str = "follow_name_short.expected";

#[allow(dead_code)]
const FOLLOW_NAME_EXP: &str = "follow_name.expected";

const DEFAULT_SLEEP_INTERVAL_MILLIS: u64 = 1000;

// The binary integer "10000000" is *not* a valid UTF-8 encoding
// of a character: https://en.wikipedia.org/wiki/UTF-8#Encoding
const INVALID_UTF16: u16 = 0xD800;

#[test]
fn test_invalid_arg() {
    new_ucmd!()
        .arg("--definitely-invalid")
        .fails_with_code(1);
}

#[test]
fn test_stdin_default() {
    new_ucmd!()
        .pipe_in_fixture(FOOBAR_TXT)
        .succeeds()
        .stdout_is_fixture("foobar_stdin_default.expected")
        .no_stderr();
}

#[test]
fn test_stdin_explicit() {
    new_ucmd!()
        .pipe_in_fixture(FOOBAR_TXT)
        .arg("-")
        .succeeds()
        .stdout_is_fixture("foobar_stdin_default.expected")
        .no_stderr();
}

#[test]
fn test_stdin_redirect_file() {
    // $ echo foo > f

    // $ tail < f
    // foo

    // $ tail -v < f
    // foo
    //

    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.write("f", "foo");

    ts.ucmd()
      .set_stdin(File::open(at.plus("f")).unwrap())
      .succeeds()
      .stdout_is("foo");
    ts.ucmd()
      .set_stdin(File::open(at.plus("f")).unwrap())
      .arg("-v")
      .succeeds()
      .stdout_only("==> 'standard input' <==\nfoo");
}

#[test]
// FIXME: the -f test fails with: Assertion failed. Expected 'tail' to be running but exited with status=exit status: 0
#[ignore = "disabled until fixed"]
fn test_stdin_redirect_file_follow() {
    // $ echo foo > f

    // $ tail -f < f
    // foo
    //

    let (at, mut ucmd) = at_and_ucmd!();

    at.write("f", "foo");

    let mut p = ucmd
        .arg("-f")
        .set_stdin(File::open(at.plus("f")).unwrap())
        .run_no_wait();

    p.make_assertion_with_delay(500)
     .is_alive();
    p.kill()
     .make_assertion()
     .with_all_output()
     .stdout_only("foo");
}

#[test]
fn test_stdin_redirect_offset() {
    // Test following a file from the middle

    let (at, mut ucmd) = at_and_ucmd!();

    at.write("k", "1\n2\n");
    let mut fh = File::open(at.plus("k")).unwrap();
    fh.seek(SeekFrom::Start(2)).unwrap();

    ucmd.set_stdin(fh)
        .succeeds()
        .stdout_only("2\n");
}

// Runs `ucmd`, whose output is appended to `f`, and checks that it succeeds.
// Should tail not stop at the end of `f`, it is stopped once `f` grows past
// 1 MiB, long before the disk is full: by the file size cap on unix, and by
// watching the size of `f` where there is no such cap. With SIGXFSZ ignored,
// the cap fails writes instead of killing tail, which a coverage build would
// otherwise hit when writing its profile data on exit.
fn run_appending_to_input(
    at: &uutests::util::AtPath,
    ucmd: &mut uutests::util::UCommand,
) {
    const CAP: u64 = 1024 * 1024;

    let mut child = ucmd.run_no_wait();
    while child.is_alive() {
        if at.metadata("f").len() > CAP {
            child.kill();
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(
        at.metadata("f").len() <= CAP,
        "tail did not stop: f grew past {CAP} bytes"
    );
    child.wait().unwrap().success();
}

// `tail f >> f` must print what `f` held when tail started, and stop there
// rather than read back its own output, the header included. A file above
// one block takes the seeking path, a smaller one the streaming path.
#[rstest]
#[case::last_line_of_large_file(&["-n1"], true, Some("last\n"))]
#[case::last_line_of_large_file_after_header(&["-v", "-n1"], true, Some("==> f <==\nlast\n")
)]
#[case::last_bytes_of_large_file_after_header(&["-v", "-c5"], true, Some("==> f <==\nlast\n")
)]
#[case::large_file_from_start(&["-c+1"], true, None)]
#[case::small_file_from_second_line(&["-n+2"], false, Some("b\nc\n"))]
fn test_output_appended_to_input(
    #[case] args: &[&str],
    #[case] large: bool,
    #[case] expected_tail: Option<&str>,
) {
    use std::fs::OpenOptions;

    let (at, mut ucmd) = at_and_ucmd!();
    let content = if large {
        format!("{}\nlast\n", "x".repeat(100 * 1024))
    } else {
        "a\nb\nc\n".to_string()
    };
    // No expectation stands for the whole file.
    let expected_tail = expected_tail.unwrap_or(&content);
    at.write("f", &content);
    let out = OpenOptions::new()
        .append(true)
        .open(at.plus("f"))
        .unwrap();

    run_appending_to_input(
        &at,
        ucmd.args(args).arg("f").set_stdout(out),
    );
    assert_eq!(at.read("f"), format!("{content}{expected_tail}"));
}

// Same as above with `tail < f >> f`: standard input is the file as well.
#[test]
fn test_output_appended_to_stdin() {
    use std::fs::OpenOptions;

    let header = new_ucmd!()
        .args(&["-v", "-c1"])
        .pipe_in("")
        .succeeds()
        .stdout_move_str();
    let (at, mut ucmd) = at_and_ucmd!();
    let content = format!("{}\nlast\n", "x".repeat(100 * 1024));
    at.write("f", &content);
    let out = OpenOptions::new()
        .append(true)
        .open(at.plus("f"))
        .unwrap();

    run_appending_to_input(
        &at,
        ucmd.args(&["-v", "-c+1"])
            .set_stdin(File::open(at.plus("f")).unwrap())
            .set_stdout(out),
    );
    assert_eq!(at.read("f"), format!("{content}{header}{content}"));
}

#[test]
fn test_stdin_redirect_offset2() {
    // like test_stdin_redirect_offset but with multiple files

    let (at, mut ucmd) = at_and_ucmd!();

    at.write("k", "1\n2\n");
    at.write("l", "3\n4\n");
    at.write("m", "5\n6\n");
    let mut fh = File::open(at.plus("k")).unwrap();
    fh.seek(SeekFrom::Start(2)).unwrap();

    ucmd.set_stdin(fh)
        .args(&["k", "-", "l", "m"])
        .succeeds()
        .stdout_only(
            "==> k <==\n1\n2\n\n==> 'standard input' <==\n2\n\n==> l <==\n3\n4\n\n==> m <==\n5\n6\n",
        );
}

#[test]
fn test_nc_0_wo_follow() {
    // verify that -[nc]0 without -f, exit without reading

    let ts = TestScenario::new(util_name!());
    ts.ucmd()
      .args(&["-n0", "missing"])
      .succeeds()
      .no_output();
    ts.ucmd()
      .args(&["-c0", "missing"])
      .succeeds()
      .no_output();
}

#[test]
fn test_zero_bytes_with_suffix() {
    // "0K" must be 0 bytes, not 1KiB (bare suffix parses as 1)
    let ts = TestScenario::new(util_name!());
    ts.ucmd()
      .args(&["-c0K"])
      .pipe_in("qwerty")
      .ignore_stdin_write_error()
      .succeeds()
      .no_output();
    ts.ucmd()
      .args(&["-c00K"])
      .pipe_in("qwerty")
      .ignore_stdin_write_error()
      .succeeds()
      .no_output();
    ts.ucmd()
      .args(&["-c+0K"])
      .pipe_in("qwerty")
      .succeeds()
      .stdout_is("qwerty");
}

#[test]
fn test_n0_with_follow() {
    let (at, mut ucmd) = at_and_ucmd!();
    let test_file = "test.txt";
    // Create file with multiple lines
    at.write(test_file, "line1\nline2\nline3\n");

    let mut child = ucmd
        .arg("-n0")
        .arg("-f")
        .arg(test_file)
        .run_no_wait();
    child
        .make_assertion_with_delay(500)
        .is_alive();

    // Append a new line
    at.append(test_file, "new\n");

    // Should only print the newly appended line
    child
        .make_assertion_with_delay(DEFAULT_SLEEP_INTERVAL_MILLIS)
        .with_current_output()
        .stdout_only("new\n");
    child.kill();
}

// TODO: Add similar test for windows
// TODO: Add similar test for windows
#[test]
fn test_numeric_looking_file_names_are_kept_verbatim() {
    // File names such as "007" or "1e3" must not be reformatted as numbers
    // in error messages.
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir("2.50");
    ucmd.args(&["007", "1e3", "2.50"])
        .fails_with_code(1)
        .stdout_is("==> 2.50 <==\n")
        .stderr_is(
            "tail: cannot open '007' for reading: No such file or directory\n\
             tail: cannot open '1e3' for reading: No such file or directory\n\
             tail: error reading '2.50': Is a directory\n",
        );
}

#[test]
fn test_follow_redirect_stdin_name_retry() {
    // $ touch f && tail -F - < f
    // tail: cannot follow '-' by name
    // NOTE: Not sure why GNU's tail doesn't just follow `f` in this case.

    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.touch("f");

    let mut args = vec!["-F", "-"];
    for _ in 0..2 {
        ts.ucmd()
          .set_stdin(File::open(at.plus("f")).unwrap())
          .args(&args)
          .fails_with_code(1)
          .no_stdout()
          .stderr_is("tail: cannot follow '-' by name\n");
        args.pop();
    }
}

// On macOS path.is_dir() can be false for directories if it was a redirect,
// e.g. `$ tail < DIR. The library feature to detect the
// std::io::ErrorKind::IsADirectory isn't stable so we currently show the a wrong
// error message.
// FIXME: If `std::io::ErrorKind::IsADirectory` becomes stable or macos handles
//  redirected directories like linux show the correct message like in
//  `test_stdin_redirect_dir`
#[test]
fn test_follow_stdin_descriptor() {
    let ts = TestScenario::new(util_name!());

    let mut args = vec!["-f", "-"];
    for _ in 0..2 {
        let mut p = ts
            .ucmd()
            .set_stdin(Stdio::piped())
            .args(&args)
            .run_no_wait();
        p.make_assertion_with_delay(500)
         .is_alive();
        p.kill()
         .make_assertion()
         .with_all_output()
         .no_output();

        args.pop();
    }
}

#[test]
fn test_follow_stdin_name_retry() {
    // $ tail -F -
    // tail: cannot follow '-' by name
    let mut args = vec!["-F", "-"];
    for _ in 0..2 {
        new_ucmd!()
            .args(&args)
            .fails_with_code(1)
            .no_stdout()
            .stderr_is("tail: cannot follow '-' by name\n");
        args.pop();
    }
}

#[test]
fn test_follow_bad_fd() {
    // Provoke a "bad file descriptor" error by closing the fd
    // Test following stdin

    // `$ tail -f <&-` OR `$ tail -f - <&-`
    // tail: cannot fstat 'standard input': Bad file descriptor
    // tail: error reading 'standard input': Bad file descriptor
    // tail: no files remaining
    // tail: -: Bad file descriptor
    //
    // $ `tail <&-`
    // tail: cannot fstat 'standard input': Bad file descriptor
    // tail: -: Bad file descriptor

    // WONT-FIX:
    // see also: https://github.com/uutils/coreutils/issues/2873
}

#[test]
fn test_single_default() {
    new_ucmd!()
        .arg(FOOBAR_TXT)
        .succeeds()
        .stdout_is_fixture("foobar_single_default.expected");
}

#[test]
fn test_n_greater_than_number_of_lines() {
    new_ucmd!()
        .arg("-n")
        .arg("99999999")
        .arg(FOOBAR_TXT)
        .succeeds()
        .stdout_is_fixture(FOOBAR_TXT);
}

#[test]
fn test_null_default() {
    new_ucmd!()
        .arg("-z")
        .arg(FOOBAR_WITH_NULL_TXT)
        .succeeds()
        .stdout_is_fixture("foobar_with_null_default.expected");
}

#[test]
fn test_follow_single() {
    let (at, mut ucmd) = at_and_ucmd!();

    let mut child = ucmd
        .arg("-f")
        .arg(FOOBAR_TXT)
        .run_no_wait();

    let expected_fixture = "foobar_single_default.expected";

    child
        .make_assertion_with_delay(200)
        .is_alive()
        .with_current_output()
        .stdout_only_fixture(expected_fixture);

    // We write in a temporary copy of foobar.txt
    let expected = "line1\nline2\n";
    at.append(FOOBAR_TXT, expected);

    child
        .make_assertion_with_delay(DEFAULT_SLEEP_INTERVAL_MILLIS)
        .is_alive();
    child
        .kill()
        .make_assertion()
        .with_current_output()
        .stdout_only(expected);
}

#[test]
fn test_follow_multiple() {
    let (at, mut ucmd) = at_and_ucmd!();
    let mut child = ucmd
        .arg("-f")
        .arg(FOOBAR_TXT)
        .arg(FOOBAR_2_TXT)
        .run_no_wait();

    child
        .make_assertion_with_delay(500)
        .is_alive()
        .with_current_output()
        .stdout_only_fixture("foobar_follow_multiple.expected");

    let first_append = "trois\n";
    at.append(FOOBAR_2_TXT, first_append);

    child
        .make_assertion_with_delay(DEFAULT_SLEEP_INTERVAL_MILLIS)
        .with_current_output()
        .stdout_only(first_append);

    let second_append = "twenty\nthirty\n";
    at.append(FOOBAR_TXT, second_append);

    child
        .make_assertion_with_delay(DEFAULT_SLEEP_INTERVAL_MILLIS)
        .with_current_output()
        .stdout_only_fixture(
            "foobar_follow_multiple_appended.expected",
        );

    child.make_assertion().is_alive();
    child.kill();
}

#[test]
fn test_follow_name_multiple() {
    // spell-checker:disable-next-line
    for argument in ["--follow=name", "--follo=nam", "--f=n"] {
        let (at, mut ucmd) = at_and_ucmd!();
        let mut child = ucmd
            .arg(argument)
            .arg(FOOBAR_TXT)
            .arg(FOOBAR_2_TXT)
            .run_no_wait();

        let delay = 1000;

        child
            .make_assertion_with_delay(delay)
            .is_alive()
            .with_all_output()
            .stdout_only_fixture("foobar_follow_multiple.expected");

        let first_append = "trois\n";
        at.append(FOOBAR_2_TXT, first_append);

        child
            .make_assertion_with_delay(delay)
            .with_current_output()
            .stdout_only(first_append);

        let second_append = "twenty\nthirty\n";
        at.append(FOOBAR_TXT, second_append);

        child
            .make_assertion_with_delay(delay)
            .with_current_output()
            .stdout_only_fixture(
                "foobar_follow_multiple_appended.expected",
            );

        child.make_assertion().is_alive();
        child.kill();
    }
}

#[test]
fn test_follow_multiple_untailable() {
    // $ tail -f DIR1 DIR2
    // ==> DIR1 <==
    // tail: error reading 'DIR1': Is a directory
    // tail: DIR1: cannot follow end of this type of file; giving up on this name
    //
    // ==> DIR2 <==
    // tail: error reading 'DIR2': Is a directory
    // tail: DIR2: cannot follow end of this type of file; giving up on this name
    // tail: no files remaining

    let expected_stdout = "==> DIR1 <==\n\n==> DIR2 <==\n";
    let expected_stderr = "tail: error reading 'DIR1': Is a directory\n\
        tail: DIR1: cannot follow end of this type of file; giving up on this name\n\
        tail: error reading 'DIR2': Is a directory\n\
        tail: DIR2: cannot follow end of this type of file; giving up on this name\n\
        tail: no files remaining\n";

    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir("DIR1");
    at.mkdir("DIR2");
    ucmd.arg("-f")
        .arg("DIR1")
        .arg("DIR2")
        .fails_with_code(1)
        .stderr_is(expected_stderr)
        .stdout_is(expected_stdout);
}

#[test]
fn test_follow_stdin_pipe() {
    new_ucmd!()
        .arg("-f")
        .pipe_in_fixture(FOOBAR_TXT)
        .succeeds()
        .stdout_is_fixture("follow_stdin.expected")
        .no_stderr();
}

// FixME: test PASSES for usual windows builds, but fails for coverage testing builds (likely related to the specific RUSTFLAGS '-Zpanic_abort_tests -Cpanic=abort') // spell-checker:disable-line
// FIXME: FreeBSD: See issue https://github.com/uutils/coreutils/issues/4306
//        Fails intermittently in the CI, but couldn't reproduce the failure locally.
#[test]
fn test_single_big_args() {
    const FILE: &str = "single_big_args.txt";
    const EXPECTED_FILE: &str = "single_big_args_expected.txt";
    const LINES: usize = 1_000_000;
    const N_ARG: usize = 100_000;

    let (at, mut ucmd) = at_and_ucmd!();

    let mut big_input = at.make_file(FILE);
    for i in 0..LINES {
        writeln!(big_input, "Line {i}")
            .expect("Could not write to FILE");
    }
    big_input
        .flush()
        .expect("Could not flush FILE");

    let mut big_expected = at.make_file(EXPECTED_FILE);
    for i in (LINES - N_ARG)..LINES {
        writeln!(big_expected, "Line {i}")
            .expect("Could not write to EXPECTED_FILE");
    }
    big_expected
        .flush()
        .expect("Could not flush EXPECTED_FILE");

    ucmd.arg(FILE)
        .arg("-n")
        .arg(format!("{N_ARG}"))
        .succeeds();
    // .stdout_is(at.read(EXPECTED_FILE));
}

#[test]
fn test_bytes_single() {
    new_ucmd!()
        .arg("-c")
        .arg("10")
        .arg(FOOBAR_TXT)
        .succeeds()
        .stdout_is_fixture("foobar_bytes_single.expected");
}

#[test]
fn test_bytes_stdin() {
    new_ucmd!()
        .pipe_in_fixture(FOOBAR_TXT)
        .arg("-c")
        .arg("13")
        .succeeds()
        .stdout_is_fixture("foobar_bytes_stdin.expected")
        .no_stderr();
}

#[test]
fn test_bytes_big() {
    const FILE: &str = "test_bytes_big.txt";
    const EXPECTED_FILE: &str = "test_bytes_big_expected.txt";
    const BYTES: usize = 1_000_000;
    const N_ARG: usize = 100_000;

    let (at, mut ucmd) = at_and_ucmd!();

    let mut big_input = at.make_file(FILE);
    for i in 0..BYTES {
        let digit = from_digit((i % 10) as u32, 10).unwrap();
        write!(big_input, "{digit}")
            .expect("Could not write to FILE");
    }
    big_input
        .flush()
        .expect("Could not flush FILE");

    let mut big_expected = at.make_file(EXPECTED_FILE);
    for i in (BYTES - N_ARG)..BYTES {
        let digit = from_digit((i % 10) as u32, 10).unwrap();
        write!(big_expected, "{digit}")
            .expect("Could not write to EXPECTED_FILE");
    }
    big_expected
        .flush()
        .expect("Could not flush EXPECTED_FILE");

    let result = ucmd
        .arg(FILE)
        .arg("-c")
        .arg(format!("{N_ARG}"))
        .succeeds()
        .stdout_move_str();
    let expected = at.read(EXPECTED_FILE);

    assert_eq!(result.len(), expected.len());
    for (actual_char, expected_char) in
        result.chars().zip(expected.chars())
    {
        assert_eq!(actual_char, expected_char);
    }
}

#[test]
fn test_lines_with_size_suffix() {
    const FILE: &str = "test_lines_with_size_suffix.txt";
    const EXPECTED_FILE: &str =
        "test_lines_with_size_suffix_expected.txt";
    const LINES: usize = 3_000;
    const N_ARG: usize = 2 * 1024;

    let (at, mut ucmd) = at_and_ucmd!();

    let mut big_input = at.make_file(FILE);
    for i in 0..LINES {
        writeln!(big_input, "Line {i}")
            .expect("Could not write to FILE");
    }
    big_input
        .flush()
        .expect("Could not flush FILE");

    let mut big_expected = at.make_file(EXPECTED_FILE);
    for i in (LINES - N_ARG)..LINES {
        writeln!(big_expected, "Line {i}")
            .expect("Could not write to EXPECTED_FILE");
    }
    big_expected
        .flush()
        .expect("Could not flush EXPECTED_FILE");

    ucmd.arg(FILE)
        .arg("-n")
        .arg("2K")
        .succeeds()
        .stdout_is_fixture(EXPECTED_FILE);
}

#[test]
fn test_lines_file_size_multiple_of_block_size() {
    // Files of exactly one and two 64 KiB blocks.
    for size in [65_536, 131_072] {
        let (at, mut ucmd) = at_and_ucmd!();
        at.write("f", &"y\n".repeat(size / 2));
        ucmd.args(&["-n", "1", "f"])
            .succeeds()
            .stdout_only("y\n");
    }
}

#[test]
fn test_lines_reach_into_first_block() {
    // 8192 lines of 16 bytes each: a file of exactly two 64 KiB blocks.
    const LINES: usize = 8192;
    let lines: Vec<String> = (0..LINES)
        .map(|i| format!("{i:015}\n"))
        .collect();
    let scene = TestScenario::new(util_name!());
    scene
        .fixtures
        .write("f", &lines.concat());
    for n in [5000, LINES, LINES + 1] {
        scene
            .ucmd()
            .args(&["-n", &n.to_string(), "f"])
            .succeeds()
            .stdout_only(lines[LINES.saturating_sub(n)..].concat());
    }
}

#[test]
fn test_multiple_input_files() {
    new_ucmd!()
        .arg(FOOBAR_TXT)
        .arg(FOOBAR_2_TXT)
        .succeeds()
        .no_stderr()
        .stdout_is_fixture("foobar_follow_multiple.expected");
}

#[test]
fn test_multiple_input_files_missing() {
    new_ucmd!()
        .arg(FOOBAR_TXT)
        .arg("missing1")
        .arg(FOOBAR_2_TXT)
        .arg("missing2")
        .fails()
        .stdout_is_fixture("foobar_follow_multiple.expected")
        .stderr_is(
            "tail: cannot open 'missing1' for reading: No such file or directory\n\
                tail: cannot open 'missing2' for reading: No such file or directory\n",
        );
}

#[test]
fn test_follow_missing() {
    // Ensure that --follow=name does not imply --retry.
    // Ensure that --follow={descriptor,name} (without --retry) does *not wait* for the
    // file to appear.
    for follow_mode in
        &["--follow=descriptor", "--follow=name", "--fo=d", "--fo=n"]
    {
        new_ucmd!()
            .arg(follow_mode)
            .arg("missing")
            .fails_with_code(1)
            .no_stdout()
            .stderr_is(
                "tail: cannot open 'missing' for reading: No such file or directory\n\
                    tail: no files remaining\n",
            );
    }
}

#[test]
fn test_follow_name_stdin() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.touch("FILE1");
    at.touch("FILE2");
    ts.ucmd()
      .arg("--follow=name")
      .arg("-")
      .fails_with_code(1)
      .stderr_is("tail: cannot follow '-' by name\n");
    ts.ucmd()
      .arg("--follow=name")
      .arg("FILE1")
      .arg("-")
      .arg("FILE2")
      .fails_with_code(1)
      .stderr_is("tail: cannot follow '-' by name\n");
}

#[test]
fn test_multiple_input_files_with_suppressed_headers() {
    new_ucmd!()
        .arg(FOOBAR_TXT)
        .arg(FOOBAR_2_TXT)
        .arg("-q")
        .succeeds()
        .stdout_is_fixture("foobar_multiple_quiet.expected");
}

#[test]
fn test_multiple_input_quiet_flag_overrides_verbose_flag_for_suppressing_headers()
{
    new_ucmd!()
        .arg(FOOBAR_TXT)
        .arg(FOOBAR_2_TXT)
        .arg("-v")
        .arg("-q")
        .succeeds()
        .stdout_is_fixture("foobar_multiple_quiet.expected");
}

#[test]
fn test_dir() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir("DIR");
    ucmd.arg("DIR")
        .fails_with_code(1)
        .stderr_is("tail: error reading 'DIR': Is a directory\n");
}

#[test]
fn test_dir_follow() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.mkdir("DIR");
    for mode in &["--follow=descriptor", "--follow=name"] {
        ts.ucmd()
          .arg(mode)
          .arg("DIR")
          .fails_with_code(1)
          .no_stdout()
          .stderr_is(
              "tail: error reading 'DIR': Is a directory\n\
                    tail: DIR: cannot follow end of this type of file; giving up on this name\n\
                    tail: no files remaining\n",
          );
    }
}

#[test]
fn test_dir_follow_retry() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.mkdir("DIR");
    ts.ucmd()
      .arg("--follow=descriptor")
      .arg("--retry")
      .arg("DIR")
      .fails_with_code(1)
      .stderr_is(
          "tail: warning: --retry only effective for the initial open\n\
                tail: error reading 'DIR': Is a directory\n\
                tail: DIR: cannot follow end of this type of file\n\
                tail: no files remaining\n",
      );
}

#[test]
fn test_negative_indexing() {
    let positive_lines_index = new_ucmd!()
        .arg("-n")
        .arg("5")
        .arg(FOOBAR_TXT)
        .succeeds();

    let negative_lines_index = new_ucmd!()
        .arg("-n")
        .arg("-5")
        .arg(FOOBAR_TXT)
        .succeeds();

    let positive_bytes_index = new_ucmd!()
        .arg("-c")
        .arg("20")
        .arg(FOOBAR_TXT)
        .succeeds();

    let negative_bytes_index = new_ucmd!()
        .arg("-c")
        .arg("-20")
        .arg(FOOBAR_TXT)
        .succeeds();

    assert_eq!(
        positive_lines_index.stdout(),
        negative_lines_index.stdout()
    );
    assert_eq!(
        positive_bytes_index.stdout(),
        negative_bytes_index.stdout()
    );
}

#[test]
fn test_sleep_interval() {
    new_ucmd!()
        .arg("-s")
        .arg("10")
        .arg(FOOBAR_TXT)
        .succeeds();
    new_ucmd!()
        .arg("-s")
        .arg(".1")
        .arg(FOOBAR_TXT)
        .succeeds();
    new_ucmd!()
        .arg("-s.1")
        .arg(FOOBAR_TXT)
        .succeeds();
    new_ucmd!()
        .arg("-s")
        .arg("-1")
        .arg(FOOBAR_TXT)
        .fails();
    new_ucmd!()
        .arg("-s")
        .arg("1..1")
        .arg(FOOBAR_TXT)
        .fails_with_code(1)
        .stderr_contains("invalid number of seconds: '1..1'");
}

/// Test for reading all but the first NUM bytes: `tail -c +3`.
#[test]
fn test_positive_bytes() {
    new_ucmd!()
        .args(&["-c", "+3"])
        .pipe_in("abcde")
        .succeeds()
        .stdout_is("cde");
}

/// Test for reading all bytes, specified by `tail -c +0`.
#[test]
fn test_positive_zero_bytes() {
    let ts = TestScenario::new(util_name!());
    ts.ucmd()
      .args(&["-c", "+0"])
      .pipe_in("abcde")
      .succeeds()
      .stdout_is("abcde");
    ts.ucmd()
      .args(&["-c", "0"])
      .pipe_in("abcde")
      .ignore_stdin_write_error()
      .succeeds()
      .no_output();
}

/// Test for reading all but the first NUM lines: `tail -n +3`.
#[test]
fn test_positive_lines() {
    new_ucmd!()
        .args(&["-n", "+3"])
        .pipe_in("a\nb\nc\nd\ne\n")
        .succeeds()
        .stdout_is("c\nd\ne\n");
}

/// Test for reading all but the first NUM lines of a file: `tail -n +3 infile`.
#[test]
fn test_positive_lines_file() {
    new_ucmd!()
        .args(&["-n", "+7", "foobar.txt"])
        .succeeds()
        .stdout_is(
            "siette
ocho
nueve
diez
once
",
        );
}

/// Test for reading all but the first NUM bytes of a file: `tail -c +3 infile`.
#[test]
fn test_positive_bytes_file() {
    new_ucmd!()
        .args(&["-c", "+42", "foobar.txt"])
        .succeeds()
        .stdout_is(
            "ho
nueve
diez
once
",
        );
}

/// Test for reading all but the first NUM lines: `tail -3`.
#[test]
fn test_obsolete_syntax_positive_lines() {
    new_ucmd!()
        .args(&["-3"])
        .pipe_in("a\nb\nc\nd\ne\n")
        .succeeds()
        .stdout_is("c\nd\ne\n");
}

/// Test for reading all but the first NUM lines: `tail -n -10`.
#[test]
fn test_small_file() {
    new_ucmd!()
        .args(&["-n -10"])
        .pipe_in("a\nb\nc\nd\ne\n")
        .succeeds()
        .stdout_is("a\nb\nc\nd\ne\n");
}

/// Test for reading all but the first NUM lines: `tail -10`.
#[test]
fn test_obsolete_syntax_small_file() {
    new_ucmd!()
        .args(&["-10"])
        .pipe_in("a\nb\nc\nd\ne\n")
        .succeeds()
        .stdout_is("a\nb\nc\nd\ne\n");
}

/// Test for obsolete syntax `tail -0 FILE`: print nothing and exit cleanly.
#[test]
fn test_obsolete_syntax_zero_lines_file() {
    new_ucmd!()
        .args(&["-0", "foobar.txt"])
        .succeeds()
        .no_output();
}

/// Test for obsolete syntax `tail +0`: like `+1`, print the whole input.
#[test]
fn test_obsolete_syntax_positive_zero_lines() {
    for arg in ["+0", "+00", "+0l"] {
        new_ucmd!()
            .args(&[arg])
            .pipe_in("a\nb\nc\nd\ne\n")
            .succeeds()
            .no_stderr()
            .stdout_is("a\nb\nc\nd\ne\n");
    }
}

/// Test for obsolete syntax `tail +0c`: like `+1c`, print the whole input.
#[test]
fn test_obsolete_syntax_positive_zero_bytes() {
    new_ucmd!()
        .args(&["+0c"])
        .pipe_in("a\nb\nc\nd\ne\n")
        .succeeds()
        .no_stderr()
        .stdout_is("a\nb\nc\nd\ne\n");
}

/// Test for reading all lines, specified by `tail -n +0`.
#[test]
fn test_positive_zero_lines() {
    let ts = TestScenario::new(util_name!());
    ts.ucmd()
      .args(&["-n", "+0"])
      .pipe_in("a\nb\nc\nd\ne\n")
      .succeeds()
      .stdout_is("a\nb\nc\nd\ne\n");
    ts.ucmd()
      .args(&["-n", "0"])
      .pipe_in("a\nb\nc\nd\ne\n")
      .ignore_stdin_write_error()
      .succeeds()
      .no_output();
}

#[test]
fn test_invalid_num() {
    new_ucmd!()
        .args(&["-c", "1024R", "emptyfile.txt"])
        .fails()
        .stderr_str()
        .starts_with("tail: invalid number of bytes: '1024R'");
    new_ucmd!()
        .args(&["-n", "1024R", "emptyfile.txt"])
        .fails()
        .stderr_str()
        .starts_with("tail: invalid number of lines: '1024R'");
    // 1Y overflows to u64::MAX (like GNU tail 9.9.x), so it succeeds
    new_ucmd!()
        .args(&["-c", "1Y"])
        .pipe_in("x")
        .succeeds()
        .stdout_is("x");
    new_ucmd!()
        .args(&["-n", "1Y"])
        .pipe_in("x\n")
        .succeeds()
        .stdout_is("x\n");
    new_ucmd!()
        .args(&["-c", "-³"])
        .fails()
        .stderr_str()
        .starts_with("tail: invalid number of bytes: '³'");
}

#[test]
fn test_lowercase_multiplier_suffixes_rejected() {
    // GNU accepts a lowercase suffix only for "k" and "m"; every other
    // multiplier must be uppercase. "b" is bare-only (no B/iB/D form).
    for suffix in ["g", "t", "p", "e", "z", "y", "r", "q"] {
        new_ucmd!()
            .args(&["-c", &format!("2{suffix}")])
            .fails()
            .stderr_str()
            .starts_with(&format!(
                "tail: invalid number of bytes: '2{suffix}'"
            ));
        new_ucmd!()
            .args(&["-n", &format!("2{suffix}")])
            .fails()
            .stderr_str()
            .starts_with(&format!(
                "tail: invalid number of lines: '2{suffix}'"
            ));
    }
}

#[test]
fn test_accepted_multiplier_suffixes() {
    for suffix in [
        "b", "k", "m", "K", "M", "G", "T", "P", "E", "Z", "Y", "R",
        "Q", "kB", "KiB", "kD", "MiB", "GB",
    ] {
        new_ucmd!()
            .args(&["-c", &format!("1{suffix}")])
            .pipe_in("x")
            .ignore_stdin_write_error()
            .succeeds();
    }
}

#[test]
fn test_oversized_num() {
    const BIG: &str = "99999999999999999999999999999";
    const DATA: &str = "abcd";
    // -c <big> and -n <big>: output all (request more than available)
    new_ucmd!()
        .args(&["-c", BIG])
        .pipe_in(DATA)
        .succeeds()
        .stdout_is(DATA);
    new_ucmd!()
        .args(&["-n", BIG])
        .pipe_in("a\nb\n")
        .succeeds()
        .stdout_is("a\nb\n");
    // +<big>: skip beyond input (empty output)
    new_ucmd!()
        .args(&["-c", &format!("+{BIG}")])
        .pipe_in(DATA)
        .succeeds()
        .no_stdout();
    new_ucmd!()
        .args(&["-n", &format!("+{BIG}")])
        .pipe_in("a\nb\n")
        .succeeds()
        .no_stdout();
    // Obsolete syntax
    new_ucmd!()
        .arg(format!("+{BIG}c"))
        .pipe_in(DATA)
        .succeeds()
        .no_stdout();
    new_ucmd!()
        .arg(format!("-{BIG}c"))
        .pipe_in(DATA)
        .succeeds()
        .stdout_is(DATA);
}

// `tail -c +N` on a seekable file larger than the block size seeks to byte
// `N-1`. An offset past the largest seekable position must not abort the
// process; it should behave like a start beyond the end of the file.
#[test]
fn test_positive_bytes_file_offset_past_seek_limit() {
    let (at, mut ucmd) = at_and_ucmd!();
    // Larger than tail's `sane_blksize` (~4 KiB) so the seek path is taken.
    at.write("big", &"a".repeat(8192));
    ucmd.args(&["-c", "+18446744073709551615", "big"])
        .succeeds()
        .no_stdout();
}

// A `-c -N` count past `i64::MAX` asks for the whole file.
#[test]
fn test_negative_bytes_file_count_past_seek_limit() {
    for count in ["-9223372036854775808", "-18446744073709551615"] {
        let (at, mut ucmd) = at_and_ucmd!();
        at.write("big", &"a".repeat(8192));
        ucmd.args(&["-c", count, "big"])
            .succeeds()
            .stdout_only("a".repeat(8192));
    }
}

#[test]
fn test_num_with_undocumented_sign_bytes() {
    // tail: '-' is not documented (8.32 man pages)
    // head: '+' is not documented (8.32 man pages)
    const ALPHABET: &str = "abcdefghijklmnopqrstuvwxyz";
    new_ucmd!()
        .args(&["-c", "5"])
        .pipe_in(ALPHABET)
        .succeeds()
        .stdout_is("vwxyz");
    new_ucmd!()
        .args(&["-c", "-5"])
        .pipe_in(ALPHABET)
        .succeeds()
        .stdout_is("vwxyz");
    new_ucmd!()
        .args(&["-c", "+5"])
        .pipe_in(ALPHABET)
        .succeeds()
        .stdout_is("efghijklmnopqrstuvwxyz");
}

#[test]
fn test_retry_warn_without_follow() {
    // Test tail --retry behavior
    // Ensure --retry without --follow results in a warning.

    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    let file_name = "FILE";
    at.touch(file_name);

    ts.ucmd()
      .arg(file_name)
      .arg("--retry")
      .succeeds()
      .stderr_is("tail: warning: --retry ignored; --retry is useful only when following\n")
      .code_is(0);
}

#[test]
fn test_retry_missing_file_error() {
    // Test tail --retry behavior
    // The same as test_retry2 with a missing file: expect error message and exit 1.

    let ts = TestScenario::new(util_name!());
    let missing = "absent";

    ts.ucmd()
      .arg(missing)
      .arg("--retry")
      .fails_with_code(1)
      .stderr_is(
          "tail: warning: --retry ignored; --retry is useful only when following\n\
                tail: cannot open 'absent' for reading: No such file or directory\n",
      );
}

// intermittent failures on android with diff
// Diff < left / right > :
// ==> existing <==
// >X
/// Polls a running tail until its output matches, for up to 5 s, then asserts it.
fn wait_for_output(
    child: &mut uutests::util::UChild,
    expected_stdout: &str,
    expected_stderr: &str,
) {
    for _ in 0..500 {
        if child.stdout_all() == expected_stdout
            && child.stderr_all() == expected_stderr
        {
            return;
        }
        child.delay(10);
    }
    child
        .make_assertion()
        .with_all_output()
        .stdout_is(expected_stdout)
        .stderr_is(expected_stderr);
}

#[test]
fn test_follow_name_truncate1() {
    // This test triggers a truncate event while `tail --follow=name file` is running.
    // $ cp file backup && head file > file && sleep 1 && cp backup file

    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    let source = FOLLOW_NAME_TXT;
    let backup = "backup";

    let expected_stdout = at.read(FOLLOW_NAME_EXP);
    // `expected_stdout` starts with tail's initial static output (the last 10 lines);
    // everything after that only appears once the truncate/restore below are observed.
    let initial_stdout = &expected_stdout[..expected_stdout
        .find("END(25)\n")
        .unwrap()
        + 8];
    let expected_stderr =
        format!("{}: {source}: file truncated\n", ts.util_name);

    let args = ["--follow=name", source];
    let mut p = ts.ucmd().args(&args).run_no_wait();
    let delay = 1000;
    p.make_assertion().is_alive();

    // Wait for tail's initial read of `source` to finish before mutating it below.
    // Watch registration happens before this initial output is printed, so once it
    // appears the truncate/restore below are guaranteed to be observed as events.
    // A fixed delay isn't enough here: a slow-starting child process (observed on
    // macOS CI, see #12335) can otherwise race ahead of tail's own startup.
    wait_for_output(&mut p, initial_stdout, "");

    at.copy(source, backup);
    p.delay(delay);

    at.touch(source); // trigger truncate
    p.delay(delay);

    // Restore in a single write. On Windows, copying sets the final size
    // before writing the data, so tail could read zeros there and then wait
    // for more data after them.
    at.write(source, &at.read(backup));
    p.delay(delay);

    p.make_assertion().is_alive();
    p.kill()
     .make_assertion()
     .with_all_output()
     .stderr_is(expected_stderr)
     .stdout_is(expected_stdout);
}

#[test]
fn test_follow_name_truncate2() {
    // This test triggers a truncate event while `tail --follow=name file` is running.
    // $ ((sleep 1 && echo -n "x\nx\nx\n" >> file && sleep 1 && \
    // echo -n "x\n" > file &)>/dev/null 2>&1 &) ; tail --follow=name file

    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    let source = "file";
    at.touch(source);

    let expected_stdout = "x\nx\nx\nx\n";
    let expected_stderr =
        format!("{}: {source}: file truncated\n", ts.util_name);

    let args = ["--follow=name", source];
    let mut p = ts.ucmd().args(&args).run_no_wait();

    p.make_assertion().is_alive();

    at.append(source, "x\n");
    wait_for_output(&mut p, "x\n", "");

    at.append(source, "x\n");
    wait_for_output(&mut p, "x\nx\n", "");

    at.append(source, "x\n");
    wait_for_output(&mut p, "x\nx\nx\n", "");

    at.truncate(source, "x\n");
    wait_for_output(&mut p, expected_stdout, &expected_stderr);

    p.make_assertion().is_alive();

    p.kill()
     .make_assertion()
     .with_all_output()
     .stderr_is(expected_stderr)
     .stdout_is(expected_stdout);
}

#[test]
fn test_follow_name_truncate3() {
    // Opening an empty file in truncate mode should not trigger a truncate event while
    // `tail --follow=name file` is running.
    // $ rm -f file && touch file
    // $ ((sleep 1 && echo -n "x\n" > file &)>/dev/null 2>&1 &) ; tail --follow=name file

    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    let source = "file";
    at.touch(source);

    let expected_stdout = "x\n";

    let args = ["--follow=name", source];
    let mut p = ts.ucmd().args(&args).run_no_wait();

    let delay = 1000;
    p.make_assertion_with_delay(delay)
     .is_alive();

    at.truncate(source, "x\n");
    p.delay(delay);

    p.make_assertion().is_alive();
    p.kill()
     .make_assertion()
     .with_all_output()
     .stdout_only(expected_stdout);
}

#[test]
fn test_no_such_file() {
    new_ucmd!()
        .arg("missing")
        .fails_with_code(1)
        .stderr_is("tail: cannot open 'missing' for reading: No such file or directory\n")
        .no_stdout();
}

#[test]
fn test_no_trailing_newline() {
    new_ucmd!()
        .pipe_in("x")
        .succeeds()
        .stdout_only("x");
}

#[test]
fn test_lines_zero_terminated() {
    new_ucmd!()
        .args(&["-z", "-n", "2"])
        .pipe_in("a\0b\0c\0d\0e\0")
        .succeeds()
        .stdout_only("d\0e\0");
    new_ucmd!()
        .args(&["-z", "-n", "+2"])
        .pipe_in("a\0b\0c\0d\0e\0")
        .succeeds()
        .stdout_only("b\0c\0d\0e\0");
}

#[test]
fn test_presume_input_pipe_default() {
    new_ucmd!()
        .arg("---presume-input-pipe")
        .pipe_in_fixture(FOOBAR_TXT)
        .succeeds()
        .stdout_is_fixture("foobar_stdin_default.expected")
        .no_stderr();
}

#[test]
fn test_pipe_when_lines_option_value_is_higher_than_contained_lines()
{
    let test_string = "a\nb\n";
    new_ucmd!()
        .args(&["-n", "3"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(test_string);

    new_ucmd!()
        .args(&["-n", "4"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(test_string);

    new_ucmd!()
        .args(&["-n", "999"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(test_string);

    new_ucmd!()
        .args(&["-n", "+3"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .no_output();

    new_ucmd!()
        .args(&["-n", "+4"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .no_output();

    new_ucmd!()
        .args(&["-n", "+999"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .no_output();
}

#[test]
fn test_pipe_when_negative_lines_option_given_no_newline_at_eof() {
    let test_string = "a\nb";

    new_ucmd!()
        .args(&["-n", "0"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .no_output();

    new_ucmd!()
        .args(&["-n", "1"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only("b");

    new_ucmd!()
        .args(&["-n", "2"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only("a\nb");
}

#[test]
fn test_pipe_when_positive_lines_option_given_no_newline_at_eof() {
    let test_string = "a\nb";

    new_ucmd!()
        .args(&["-n", "+0"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only("a\nb");

    new_ucmd!()
        .args(&["-n", "+1"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only("a\nb");

    new_ucmd!()
        .args(&["-n", "+2"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only("b");
}

#[test]
fn test_pipe_when_lines_option_given_multibyte_utf8_characters() {
    // the test string consists of from left to right a 4-byte,3-byte,2-byte,1-byte utf-8 character
    let test_string = "𝅘𝅥𝅮\n⏻\nƒ\na";

    new_ucmd!()
        .args(&["-n", "+0"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(test_string);

    new_ucmd!()
        .args(&["-n", "+2"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only("⏻\nƒ\na");

    new_ucmd!()
        .args(&["-n", "+3"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only("ƒ\na");

    new_ucmd!()
        .args(&["-n", "+4"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only("a");

    new_ucmd!()
        .args(&["-n", "+5"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .no_output();

    new_ucmd!()
        .args(&["-n", "-4"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(test_string);

    new_ucmd!()
        .args(&["-n", "-3"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only("⏻\nƒ\na");

    new_ucmd!()
        .args(&["-n", "-2"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only("ƒ\na");

    new_ucmd!()
        .args(&["-n", "-1"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only("a");

    new_ucmd!()
        .args(&["-n", "-0"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .no_output();
}

#[test]
fn test_pipe_when_lines_option_given_input_size_is_equal_to_buffer_size_no_newline_at_eof()
{
    let total_lines = 1;
    let random_string = RandomizedString::generate_with_delimiter(
        Alphanumeric,
        b'\n',
        total_lines,
        false,
        CHUNK_BUFFER_SIZE,
    );
    let random_string = random_string.as_str();
    let lines = random_string.split_inclusive('\n');

    let expected = lines
        .clone()
        .skip(1)
        .collect::<String>();
    new_ucmd!()
        .args(&["-n", "+2"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(expected);

    let expected = lines
        .clone()
        .skip(1)
        .collect::<String>();
    new_ucmd!()
        .args(&["-n", "-1"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(expected);
}

#[test]
fn test_pipe_when_lines_option_given_input_size_is_equal_to_buffer_size()
{
    let total_lines = 100;
    let random_string = RandomizedString::generate_with_delimiter(
        Alphanumeric,
        b'\n',
        total_lines,
        true,
        CHUNK_BUFFER_SIZE,
    );
    let random_string = random_string.as_str();
    let lines = random_string.split_inclusive('\n');

    new_ucmd!()
        .args(&["-n", "+0"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(random_string);

    let expected = lines
        .clone()
        .skip(1)
        .collect::<String>();
    new_ucmd!()
        .args(&["-n", "+2"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(expected);

    new_ucmd!()
        .args(&["-n", "-0"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .no_output();

    let expected = lines
        .clone()
        .skip(total_lines - 1)
        .collect::<String>();
    new_ucmd!()
        .args(&["-n", "-1"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(expected);

    let expected = lines
        .clone()
        .skip(1)
        .collect::<String>();
    new_ucmd!()
        .args(&["-n", "-99"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(expected);

    new_ucmd!()
        .args(&["-n", "-100"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(random_string);
}

#[test]
fn test_pipe_when_lines_option_given_input_size_is_one_byte_greater_than_buffer_size()
{
    let total_lines = 100;
    let random_string = RandomizedString::generate_with_delimiter(
        Alphanumeric,
        b'\n',
        total_lines,
        true,
        CHUNK_BUFFER_SIZE + 1,
    );
    let random_string = random_string.as_str();
    let lines = random_string.split_inclusive('\n');

    new_ucmd!()
        .args(&["-n", "+0"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(random_string);

    let expected = lines
        .clone()
        .skip(total_lines - 1)
        .collect::<String>();
    new_ucmd!()
        .args(&["-n", "-1"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(expected);

    let expected = lines
        .clone()
        .skip(1)
        .collect::<String>();
    new_ucmd!()
        .args(&["-n", "+2"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(expected);

    let expected = lines
        .clone()
        .skip(1)
        .collect::<String>();
    new_ucmd!()
        .args(&["-n", "-99"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(expected);
}

// FIXME: windows: this test failed with timeout in the CI. Running this test in
// a Windows VirtualBox image produces no errors.
#[test]
fn test_pipe_when_bytes_option_value_is_higher_than_contained_bytes()
{
    let test_string = "a\nb";
    new_ucmd!()
        .args(&["-c", "4"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(test_string);

    new_ucmd!()
        .args(&["-c", "5"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(test_string);

    new_ucmd!()
        .args(&["-c", "999"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(test_string);

    new_ucmd!()
        .args(&["-c", "+4"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .no_output();

    new_ucmd!()
        .args(&["-c", "+5"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .no_output();

    new_ucmd!()
        .args(&["-c", "+999"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .no_output();
}

#[test]
fn test_pipe_when_bytes_option_given_multibyte_utf8_characters() {
    // the test string consists of from left to right a 4-byte,3-byte,2-byte,1-byte utf-8 character
    let test_string = "𝅘𝅥𝅮⏻ƒa";

    new_ucmd!()
        .args(&["-c", "+0"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(test_string);

    new_ucmd!()
        .args(&["-c", "+2"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only_bytes(&test_string.as_bytes()[1..]);

    new_ucmd!()
        .args(&["-c", "+5"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only("⏻ƒa");

    new_ucmd!()
        .args(&["-c", "+8"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only("ƒa");

    new_ucmd!()
        .args(&["-c", "+10"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only("a");

    new_ucmd!()
        .args(&["-c", "+11"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .no_output();

    new_ucmd!()
        .args(&["-c", "-1"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only("a");

    new_ucmd!()
        .args(&["-c", "-2"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only_bytes(&"ƒa".as_bytes()[1..]);

    new_ucmd!()
        .args(&["-c", "-3"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only("ƒa");

    new_ucmd!()
        .args(&["-c", "-6"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only("⏻ƒa");

    new_ucmd!()
        .args(&["-c", "-10"])
        .pipe_in(test_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(test_string);
}

#[test]
fn test_pipe_when_bytes_option_given_input_size_is_equal_to_buffer_size()
{
    let random_string = RandomizedString::generate(
        AlphanumericNewline,
        CHUNK_BUFFER_SIZE,
    );
    let random_string = random_string.as_str();

    new_ucmd!()
        .args(&["-c", "+0"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(random_string);

    let expected = &random_string.as_bytes()[1..];
    new_ucmd!()
        .args(&["-c", "+2"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only_bytes(expected);

    new_ucmd!()
        .args(&["-c", "-0"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .no_output();

    let expected = &random_string.as_bytes()[1..];
    new_ucmd!()
        .args(&["-c", "-8191"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only_bytes(expected);

    new_ucmd!()
        .args(&["-c", "-8192"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only_bytes(random_string);

    new_ucmd!()
        .args(&["-c", "-8193"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only_bytes(random_string);

    let expected =
        &random_string.as_bytes()[CHUNK_BUFFER_SIZE - 1..];
    new_ucmd!()
        .args(&["-c", "-1"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only_bytes(expected);
}

#[test]
fn test_pipe_when_bytes_option_given_input_size_is_one_byte_greater_than_buffer_size()
{
    let random_string = RandomizedString::generate(
        AlphanumericNewline,
        CHUNK_BUFFER_SIZE + 1,
    );
    let random_string = random_string.as_str();

    new_ucmd!()
        .args(&["-c", "+0"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(random_string);

    let expected = &random_string.as_bytes()[1..];
    new_ucmd!()
        .args(&["-c", "+2"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only_bytes(expected);

    new_ucmd!()
        .args(&["-c", "-0"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .no_output();

    let expected = &random_string.as_bytes()[CHUNK_BUFFER_SIZE..];
    new_ucmd!()
        .args(&["-c", "-1"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only_bytes(expected);

    let expected = &random_string.as_bytes()[1..];
    new_ucmd!()
        .args(&["-c", "-8192"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only_bytes(expected);

    new_ucmd!()
        .args(&["-c", "-8193"])
        .pipe_in(random_string)
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_only(random_string);
}

// FIXME: windows: this test failed with timeout in the CI. Running this test in
// a Windows VirtualBox image produces no errors.
#[test]
fn test_seek_bytes_backward_outside_file() {
    new_ucmd!()
        .arg("-c")
        .arg("100")
        .arg(FOOBAR_TXT)
        .succeeds()
        .stdout_is_fixture(FOOBAR_TXT);
}

#[test]
fn test_seek_bytes_forward_outside_file() {
    new_ucmd!()
        .arg("-c")
        .arg("+100")
        .arg(FOOBAR_TXT)
        .succeeds()
        .no_output();
}

// Some basic tests for ---presume-input-pipe. These tests build upon the
// debug_assert in bounded tail to detect that we're using the bounded_tail in
// case the option is given on command line.
#[test]
fn test_args_when_presume_input_pipe_given_input_is_file() {
    let random_string =
        RandomizedString::generate(AlphanumericNewline, 1000);
    let random_string = random_string.as_str();

    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.write("data", random_string);

    ts.ucmd()
      .args(&["---presume-input-pipe", "-c", "-0", "data"])
      .succeeds()
      .no_output();

    ts.ucmd()
      .args(&["---presume-input-pipe", "-c", "+0", "data"])
      .succeeds()
      .stdout_only(random_string);

    ts.ucmd()
      .args(&["---presume-input-pipe", "-n", "-0", "data"])
      .succeeds()
      .no_output();

    ts.ucmd()
      .args(&["---presume-input-pipe", "-n", "+0", "data"])
      .succeeds()
      .stdout_only(random_string);
}

#[test]
#[ignore = "disabled until fixed"]
// FIXME: currently missing in the error message is the last line >>tail: no files remaining<<
fn test_when_follow_retry_given_redirected_stdin_from_directory_then_correct_error_message()
{
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.mkdir("dir");

    let expected = "tail: warning: --retry only effective for the initial open\n\
                        tail: error reading 'standard input': Is a directory\n\
                        tail: 'standard input': cannot follow end of this type of file\n\
                        tail: no files remaining\n";
    ts.ucmd()
      .set_stdin(File::open(at.plus("dir")).unwrap())
      .args(&["-f", "--retry"])
      .fails_with_code(1)
      .stderr_only(expected);
}

#[test]
fn test_when_argument_file_is_a_directory() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.mkdir("dir");

    let expected = "tail: error reading 'dir': Is a directory\n";
    ts.ucmd()
      .arg("dir")
      .fails_with_code(1)
      .stderr_only(expected);
}

// strace runs the native binary directly. The WASI test harness also builds on Linux.
// TODO: make this work on windows
// TODO: make this work on windows
// TODO: make this work on windows
#[test]
#[ignore = "disabled until fixed"]
fn test_when_argument_files_are_simple_combinations_of_stdin_and_regular_file()
{
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;

    at.touch("empty");
    at.write("data", "file data");
    at.write("fifo", "fifo data");

    let expected = "==> 'standard input' <==\n\
                fifo data\n\
                ==> empty <==\n";
    scene
        .ucmd()
        .args(&["-c", "+0", "-", "empty"])
        .set_stdin(File::open(at.plus("fifo")).unwrap())
        .succeeds()
        .stdout_only(expected);

    let expected = "==> 'standard input' <==\n\
                \n\
                ==> empty <==\n";
    scene
        .ucmd()
        .args(&["-c", "+0", "-", "empty"])
        .pipe_in("")
        .succeeds()
        .stdout_only(expected);

    let expected = "==> empty <==\n\
                \n\
                ==> 'standard input' <==\n";
    scene
        .ucmd()
        .args(&["-c", "+0", "empty", "-"])
        .pipe_in("")
        .succeeds()
        .stdout_only(expected);

    let expected = "==> empty <==\n\
                \n\
                ==> 'standard input' <==\n\
                fifo data";
    scene
        .ucmd()
        .args(&["-c", "+0", "empty", "-"])
        .set_stdin(File::open(at.plus("fifo")).unwrap())
        .succeeds()
        .stdout_only(expected);

    let expected = "==> 'standard input' <==\n\
                pipe data\n\
                ==> data <==\n\
                file data";
    scene
        .ucmd()
        .args(&["-c", "+0", "-", "data"])
        .pipe_in("pipe data")
        .succeeds()
        .stdout_only(expected);

    let expected = "==> data <==\n\
                file data\n\
                ==> 'standard input' <==\n\
                pipe data";
    scene
        .ucmd()
        .args(&["-c", "+0", "data", "-"])
        .pipe_in("pipe data")
        .succeeds()
        .stdout_only(expected);

    let expected = "==> 'standard input' <==\n\
                pipe data\n\
                ==> 'standard input' <==\n";
    scene
        .ucmd()
        .args(&["-c", "+0", "-", "-"])
        .pipe_in("pipe data")
        .succeeds()
        .stdout_only(expected);

    let expected = "==> 'standard input' <==\n\
                fifo data\n\
                ==> 'standard input' <==\n";
    scene
        .ucmd()
        .args(&["-c", "+0", "-", "-"])
        .set_stdin(File::open(at.plus("fifo")).unwrap())
        .succeeds()
        .stdout_only(expected);
}

#[test]
#[ignore = "disabled until fixed"]
fn test_when_argument_files_are_triple_combinations_of_fifo_pipe_and_regular_file()
{
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;

    at.touch("empty");
    at.write("data", "file data");
    at.write("fifo", "fifo data");

    let expected = "==> 'standard input' <==\n\
                \n\
                ==> empty <==\n\
                \n\
                ==> 'standard input' <==\n";

    scene
        .ucmd()
        .args(&["-c", "+0", "-", "empty", "-"])
        .set_stdin(File::open(at.plus("empty")).unwrap())
        .succeeds()
        .stdout_only(expected);

    let expected = "==> 'standard input' <==\n\
                \n\
                ==> empty <==\n\
                \n\
                ==> 'standard input' <==\n";
    scene
        .ucmd()
        .args(&["-c", "+0", "-", "empty", "-"])
        .pipe_in("")
        .stderr_to_stdout()
        .succeeds()
        .stdout_only(expected);

    let expected = "==> 'standard input' <==\n\
                pipe data\n\
                ==> data <==\n\
                file data\n\
                ==> 'standard input' <==\n";
    scene
        .ucmd()
        .args(&["-c", "+0", "-", "data", "-"])
        .pipe_in("pipe data")
        .succeeds()
        .stdout_only(expected);

    // Correct behavior in a sh shell is to remember the file pointer for the fifo, so we don't
    // print the fifo twice. This matches the behavior, if only the pipe is present without fifo
    // (See test above). Note that for example a zsh shell prints the pipe data and has therefore
    // different output from the sh shell (or cmd shell on windows).

    // windows: tail returns with success although there is an error message present (on some
    // windows systems). This error message comes from `echo` (the line ending `\r\n` indicates that
    // too) which cannot write to the pipe because tail finished before echo was able to write to
    // the pipe. Seems that windows `cmd` (like posix shells) ignores pipes when a fifo is present.
    // This is actually the wished behavior and the test therefore succeeds.
    let expected = "==> 'standard input' <==\n\
        fifo data\n\
        ==> data <==\n\
        file data\n\
        ==> 'standard input' <==\n\
        (The process tried to write to a nonexistent pipe.\r\n)?";

    let cmd = ["cmd", "/C"];

    scene
        .cmd(cmd[0])
        .arg(cmd[1])
        .arg(format!(
            "echo pipe data | {} tail -c +0  - data - < fifo",
            scene.bin_path.display(),
        ))
        .succeeds()
        .stdout_only(expected);

    let expected = "==> 'standard input' <==\n\
                fifo data\n\
                ==> data <==\n\
                file data\n\
                ==> 'standard input' <==\n";
    scene
        .ucmd()
        .args(&["-c", "+0", "-", "data", "-"])
        .set_stdin(File::open(at.plus("fifo")).unwrap())
        .succeeds()
        .stdout_only(expected);
}

// Bug description: The content of a file is not printed to stdout if the output data does not
// contain newlines and --follow was given as arguments.
//
// This test is only formal on linux, since we currently do not detect this kind of error within the
// test system. However, this behavior shows up on the command line and, at the time of writing this
// description, with this test on macos and windows.
#[test]
#[ignore = "disabled until fixed"]
fn test_when_follow_retry_then_initial_print_of_file_is_written_to_stdout()
{
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;

    let expected_stdout = "file data";
    at.write("data", expected_stdout);

    let mut child = scene
        .ucmd()
        .args(&["--follow=name", "--retry", "data"])
        .run_no_wait();

    child
        .delay(1500)
        .kill()
        .make_assertion()
        .with_current_output()
        .stdout_only(expected_stdout);
}

// TODO: Add test for the warning `--pid=PID is not supported on this system`
#[test]
fn test_args_when_settings_check_warnings_then_shows_warnings() {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;

    let file_data = "file data\n";
    at.write("data", file_data);

    let expected_stdout = format!(
        "tail: warning: --retry ignored; --retry is useful only when following\n\
        {file_data}"
    );
    scene
        .ucmd()
        .args(&["--retry", "data"])
        .stderr_to_stdout()
        .succeeds()
        .stdout_only(expected_stdout);

    let expected_stdout = format!(
        "tail: warning: PID ignored; --pid=PID is useful only when following\n\
        {file_data}"
    );
    scene
        .ucmd()
        .args(&["--pid=0", "data"])
        .stderr_to_stdout()
        .succeeds()
        .stdout_only(expected_stdout);

    let expected_stdout = format!(
        "tail: warning: --retry ignored; --retry is useful only when following\n\
        tail: warning: PID ignored; --pid=PID is useful only when following\n\
        {file_data}"
    );
    scene
        .ucmd()
        .args(&["--pid=1000", "--retry", "data"])
        .stderr_to_stdout()
        .succeeds()
        .stdout_only(&expected_stdout);
    scene
        .ucmd()
        .args(&["--pid=1000", "--pid=1000", "--retry", "data"])
        .stderr_to_stdout()
        .succeeds()
        .stdout_only(expected_stdout);
}

#[test]
fn test_args_when_settings_check_warnings_follow_retry() {
    let scene = TestScenario::new(util_name!());
    let file_data = "file data\n";
    scene.fixtures.write("data", file_data);

    let expected_stdout = format!(
        "tail: warning: --retry only effective for the initial open\n\
        {file_data}"
    );
    let mut child = scene
        .ucmd()
        .args(&["--follow=descriptor", "--retry", "data"])
        .stderr_to_stdout()
        .run_no_wait();

    child
        .delay(500)
        .kill()
        .make_assertion()
        .with_current_output()
        .stdout_only(expected_stdout);
}

/// The expected test outputs come from gnu's tail.
#[test]
#[ignore = "disabled until fixed"]
fn test_follow_when_files_are_pointing_to_same_relative_file_and_data_is_appended()
{
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;

    let file_data = "file data";
    let relative_path_name = "data";

    at.write(relative_path_name, file_data);
    let absolute_path = at.plus("data").canonicalize().unwrap();

    // run with relative path first and then the absolute path
    let mut child = scene
        .ucmd()
        .args(&[
            "--follow=name",
            relative_path_name,
            absolute_path.to_str().unwrap(),
        ])
        .run_no_wait();

    let more_data = "more data";
    child.delay(500);

    at.append(relative_path_name, more_data);

    let expected_stdout = format!(
        "==> {0} <==\n\
        {1}\n\
        ==> {2} <==\n\
        {1}\n\
        ==> {0} <==\n\
        {3}",
        relative_path_name,
        file_data,
        absolute_path.to_str().unwrap(),
        more_data
    );

    child
        .make_assertion_with_delay(DEFAULT_SLEEP_INTERVAL_MILLIS)
        .is_alive();
    child
        .kill()
        .make_assertion()
        .with_current_output()
        .stderr_only(expected_stdout);

    // run with absolute path first and then the relative path
    at.write(relative_path_name, file_data);
    let mut child = scene
        .ucmd()
        .args(&[
            "--follow=name",
            absolute_path.to_str().unwrap(),
            relative_path_name,
        ])
        .run_no_wait();

    child.delay(500);
    let more_data = "more data";
    at.append(relative_path_name, more_data);

    let expected_stdout = format!(
        "==> {0} <==\n\
        {1}\n\
        ==> {2} <==\n\
        {1}\n\
        ==> {0} <==\n\
        {3}",
        absolute_path.to_str().unwrap(),
        file_data,
        relative_path_name,
        more_data
    );

    child
        .make_assertion_with_delay(DEFAULT_SLEEP_INTERVAL_MILLIS)
        .is_alive();
    child
        .kill()
        .make_assertion()
        .with_current_output()
        .stdout_only(expected_stdout);
}

/// The expected test outputs come from gnu's tail.
#[test]
#[ignore = "disabled until fixed"]
fn test_follow_when_files_are_pointing_to_same_relative_file_and_file_is_truncated()
{
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;

    let file_data = "file data";
    let relative_path_name = "data";

    at.write(relative_path_name, file_data);
    let absolute_path = at.plus("data").canonicalize().unwrap();

    let mut child = scene
        .ucmd()
        .args(&[
            "--follow=descriptor",
            "--max-unchanged-stats=1",
            "--sleep-interval=0.1",
            relative_path_name,
            absolute_path.to_str().unwrap(),
        ])
        .stderr_to_stdout()
        .run_no_wait();

    child.delay(500);
    let less_data = "less";
    at.write(relative_path_name, "less");

    let expected_stdout = format!(
        "==> {0} <==\n\
        {1}\n\
        ==> {2} <==\n\
        {1}{4}: {0}: file truncated\n\
        \n\
        ==> {0} <==\n\
        {3}",
        relative_path_name,              // 0
        file_data,                       // 1
        absolute_path.to_str().unwrap(), // 2
        less_data,                       // 3
        scene.util_name                  // 4
    );

    child
        .make_assertion_with_delay(500)
        .is_alive();
    child
        .kill()
        .make_assertion()
        .with_current_output()
        .stdout_only(expected_stdout);
}

#[test]
fn test_args_when_directory_given_shorthand_big_f_together_with_retry()
{
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;

    let dirname = "dir";
    at.mkdir(dirname);
    let expected_stderr = format!(
        "tail: error reading '{dirname}': Is a directory\n\
         tail: {dirname}: cannot follow end of this type of file\n"
    );
    let mut child = scene
        .ucmd()
        .args(&["-F", "--retry", "dir"])
        .run_no_wait();

    child
        .make_assertion_with_delay(500)
        .is_alive();
    child
        .kill()
        .make_assertion()
        .with_current_output()
        .stderr_only(&expected_stderr);

    let mut child = scene
        .ucmd()
        .args(&["--retry", "-F", "dir"])
        .run_no_wait();

    child
        .make_assertion_with_delay(500)
        .is_alive();
    child
        .kill()
        .make_assertion()
        .with_current_output()
        .stderr_only(expected_stderr);
}

/// Fails on macos sometimes with
/// Diff < left / right > :
/// ==> data <==
/// file data
/// ==> /absolute/path/to/data <==
/// <file datasame data
/// >file data
///
/// Fails on windows with
/// Diff < left / right > :
//  ==> data <==
//  file data
//  ==> \\?\C:\Users\runneradmin\AppData\Local\Temp\.tmpi6lNnX\data <==
// >file data
// <
//
// Fails on freebsd with
// Diff < left / right > :
//  ==> data <==
//  file data
//  ==> /tmp/.tmpZPXPlS/data <==
// >file data
// <
#[rstest]
#[case::underscore_delimiter("1_000")]
#[case::only_point(".")]
#[case::space_in_primes("' '")]
#[case::space(" ")]
#[case::empty("")]
#[case::comma_separator("0,0")]
#[case::words_nominator_fract("one.zero")]
#[case::words_fract(".zero")]
#[case::words_nominator("one.")]
#[case::two_points("0..0")]
#[case::seconds_unit("1.0s")]
#[case::circumflex_exponent("1.0e^1000")]
fn test_args_sleep_interval_when_illegal_argument_then_usage_error(
    #[case] sleep_interval: &str
) {
    new_ucmd!()
        .args(&["--sleep-interval", sleep_interval])
        .fails_with_code(1)
        .usage_error(format!(
            "invalid number of seconds: '{sleep_interval}'"
        ));
}

#[test]
fn test_tail_obsolete_plus_bytes() {
    let scene = TestScenario::new(util_name!());
    scene
        .ucmd()
        .arg("+2c")
        .pipe_in("wxyz")
        .succeeds()
        .stdout_only("xyz");
    scene
        .ucmd()
        .arg("+8c")
        .pipe_in("wxyz")
        .succeeds()
        .stdout_only("");
    scene
        .ucmd()
        .arg("+c")
        .pipe_in(format!("x{}z", "y".repeat(10)))
        .succeeds()
        .stdout_only("yyz");
}

#[test]
fn test_tail_obsolete_bytes() {
    let scene = TestScenario::new(util_name!());
    scene
        .ucmd()
        .arg("-1c")
        .pipe_in("wxyz")
        .succeeds()
        .stdout_only("z");
    scene
        .ucmd()
        .arg("-9c")
        .pipe_in("wxyz")
        .succeeds()
        .stdout_only("wxyz");
    scene
        .ucmd()
        .arg("-12c")
        .pipe_in(format!("x{}z", "y".repeat(12)))
        .succeeds()
        .stdout_only(format!("{}z", "y".repeat(11)));
}

#[test]
fn test_tail_obsolete_lines() {
    let scene = TestScenario::new(util_name!());
    scene
        .ucmd()
        .arg("-1l")
        .pipe_in("x")
        .succeeds()
        .stdout_only("x");
    scene
        .ucmd()
        .arg("-1l")
        .pipe_in("x\ny\n")
        .succeeds()
        .stdout_only("y\n");
    scene
        .ucmd()
        .arg("-1l")
        .pipe_in("x\ny")
        .succeeds()
        .stdout_only("y");
    scene
        .ucmd()
        .arg("-l")
        .pipe_in(format!("x{}z", "y\n".repeat(10)))
        .succeeds()
        .stdout_only(format!("{}z", "y\n".repeat(9)));
}

#[test]
fn test_tail_obsolete_plus_lines() {
    let scene = TestScenario::new(util_name!());
    scene
        .ucmd()
        .arg("+1l")
        .pipe_in("x\ny\n")
        .succeeds()
        .stdout_only("x\ny\n");
    scene
        .ucmd()
        .arg("+2l")
        .pipe_in("x\ny\n")
        .succeeds()
        .stdout_only("y\n");
    scene
        .ucmd()
        .arg("+l")
        .pipe_in(format!("x\n{}z", "y\n".repeat(10)))
        .succeeds()
        .stdout_only("y\ny\nz");
}

#[test]
fn test_tail_obsolete_number() {
    let scene = TestScenario::new(util_name!());
    scene
        .ucmd()
        .arg("-1")
        .pipe_in("x")
        .succeeds()
        .stdout_only("x");
    scene
        .ucmd()
        .arg("-1")
        .pipe_in("x\ny\n")
        .succeeds()
        .stdout_only("y\n");
    scene
        .ucmd()
        .arg("-1")
        .pipe_in("x\ny")
        .succeeds()
        .stdout_only("y");
}

#[test]
fn test_tail_obsolete_plus_number() {
    let scene = TestScenario::new(util_name!());
    scene
        .ucmd()
        .arg("+1")
        .pipe_in("x\ny\n")
        .succeeds()
        .stdout_only("x\ny\n");
    scene
        .ucmd()
        .arg("+2")
        .pipe_in("x\ny\n")
        .succeeds()
        .stdout_only("y\n");
}

#[test]
fn test_tail_obsolete_blocks() {
    let scene = TestScenario::new(util_name!());
    scene
        .ucmd()
        .arg("-b")
        .pipe_in("x\n".repeat(512 * 10 / 2 + 1))
        .succeeds()
        .stdout_only("x\n".repeat(512 * 10 / 2));
}

#[test]
fn test_tail_obsolete_error_cases() {
    let scene = TestScenario::new(util_name!());
    scene
        .ucmd()
        .arg("+cl")
        .fails_with_code(1)
        .no_stdout()
        .stderr_is("tail: cannot open '+cl' for reading: No such file or directory\n");
    scene
        .ucmd()
        .arg("-cl")
        .fails_with_code(1)
        .no_stdout()
        .stderr_is("tail: invalid number of bytes: 'l'\n");
    scene
        .ucmd()
        .arg("+2cz")
        .fails_with_code(1)
        .no_stdout()
        .stderr_is("tail: cannot open '+2cz' for reading: No such file or directory\n");
    scene
        .ucmd()
        .arg("-2cX")
        .fails_with_code(1)
        .no_stdout()
        .stderr_is("tail: option used in invalid context -- 2\n");
    scene
        .ucmd()
        .arg("-c99999999999999999999")
        .pipe_in("x")
        .succeeds()
        .stdout_is("x");
    scene
        .ucmd()
        .arg("-c --")
        .fails_with_code(1)
        .no_stdout()
        .stderr_is("tail: invalid number of bytes: '-'\n");
    scene
        .ucmd()
        .arg("-5cz")
        .fails_with_code(1)
        .no_stdout()
        .stderr_is("tail: option used in invalid context -- 5\n");
    // Large obsolete-syntax numbers clamp to u64::MAX
    scene
        .ucmd()
        .arg("-9999999999999999999b")
        .pipe_in("x")
        .succeeds()
        .stdout_is("x");
    scene
        .ucmd()
        .arg("-999999999999999999999b")
        .pipe_in("x")
        .succeeds()
        .stdout_is("x");
}

#[test]
fn test_tail_obsolete_bare_c_needs_posix_1992() {
    new_ucmd!()
        .ignore_stdin_write_error()
        .arg("-c")
        .pipe_in("abcdefghijkl")
        .fails_with_code(1)
        .no_stdout();
    new_ucmd!()
        .ignore_stdin_write_error()
        .env("_POSIX2_VERSION", "200809")
        .arg("-c")
        .pipe_in("abcdefghijkl")
        .fails_with_code(1)
        .no_stdout();
    new_ucmd!()
        .env("_POSIX2_VERSION", "199209")
        .arg("-c")
        .pipe_in("abcdefghijkl")
        .succeeds()
        .stdout_only("cdefghijkl");
}

#[test]
fn test_tail_obsolete_plus_is_a_file_under_posix_2001() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.write("+2", "file\n");
    ucmd.ignore_stdin_write_error()
        .env("_POSIX2_VERSION", "200112")
        .arg("+2")
        .pipe_in("a\nb\n")
        .succeeds()
        .stdout_only("file\n");
    new_ucmd!()
        .env("_POSIX2_VERSION", "200809")
        .arg("+2")
        .pipe_in("a\nb\n")
        .succeeds()
        .stdout_only("b\n");
    new_ucmd!()
        .env("_POSIX2_VERSION", "199209")
        .arg("+2")
        .pipe_in("a\nb\n")
        .succeeds()
        .stdout_only("b\n");
}

#[test]
fn test_tail_obsolete_f_flag() {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;

    let source = "file";
    at.touch(source);
    let mut p = scene
        .ucmd()
        .args(&["+f", source])
        .run_no_wait();
    p.make_assertion_with_delay(500)
     .is_alive();
    p.kill()
     .make_assertion()
     .with_all_output()
     .no_output();

    let mut p = scene
        .ucmd()
        .set_stdin(Stdio::piped())
        .arg("+f")
        .run_no_wait();
    p.make_assertion_with_delay(500)
     .is_alive();
    p.kill()
     .make_assertion()
     .with_all_output()
     .no_output();
}

#[test]
fn test_tail_obsolete_bytes_follow_stdin() {
    // `-f` is ignored when stdin is a pipe, so tail exits after printing.
    new_ucmd!()
        .arg("-cf")
        .pipe_in("abcdefghijklmnop\n")
        .succeeds()
        .stdout_only("hijklmnop\n");
}

#[test]
fn test_tail_obsolete_bytes_follow() {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;

    at.write("file", "abcdefghijklmnop\n");
    let mut p = scene
        .ucmd()
        .args(&["-cf", "file"])
        .run_no_wait();
    p.make_assertion_with_delay(500)
     .is_alive();
    p.kill()
     .make_assertion()
     .with_all_output()
     .stdout_only("hijklmnop\n");

    scene
        .ucmd()
        .arg("-c")
        .arg("f")
        .fails_with_code(1)
        .no_stdout()
        .stderr_is("tail: invalid number of bytes: 'f'\n");

    scene
        .ucmd()
        .args(&["-5ff", "file"])
        .fails_with_code(1)
        .no_stdout()
        .stderr_is("tail: option used in invalid context -- 5\n");
}

#[test]
fn test_obsolete_encoding_windows() {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    let scene = TestScenario::new(util_name!());
    let invalid_utf16_arg = OsString::from_wide(&[
        '-' as u16,
        INVALID_UTF16,
        'b' as u16,
    ]);

    scene
        .ucmd()
        .arg(&invalid_utf16_arg)
        .fails_with_code(1)
        .no_stdout()
        .stderr_is("tail: bad argument encoding: \"-`u{D800}b\"\n");
}

#[test]
fn test_following_with_pid() {
    use std::process::Command;

    let ts = TestScenario::new(util_name!());

    // Plain seconds: a "d" suffix is a GNU extension the BSD sleep rejects.
    let mut sleep_command = Command::new("powershell")
        .arg("-Command")
        .arg("Start-Sleep -Seconds 999")
        .spawn()
        .expect("failed to start sleep command");

    let sleep_pid = sleep_command.id();

    let at = &ts.fixtures;
    at.touch("f");
    // when -f is specified, tail should die after
    // the pid from --pid also dies
    let mut child = ts
        .ucmd()
        .args(&[
            "--pid",
            &sleep_pid.to_string(),
            "-f",
            at.plus("f").to_str().unwrap(),
        ])
        .stderr_to_stdout()
        .run_no_wait();
    child
        .make_assertion_with_delay(2000)
        .is_alive();

    Command::new("taskkill")
        .arg("/PID")
        .arg(sleep_pid.to_string())
        .arg("/F")
        .output()
        .expect("failed to kill sleep command");

    let _ = sleep_command.wait();

    child
        .make_assertion_with_delay(2000)
        .is_not_alive();

    child.kill();
}

// This error was first detected when running tail so tail is used here but
// should fail with any command that takes piped input.
// See also https://github.com/uutils/coreutils/issues/3895
#[test]
#[cfg_attr(not(feature = "expensive_tests"), ignore = "")]
fn test_when_piped_input_then_no_broken_pipe() {
    let ts = TestScenario::new("tail");
    for i in 0..10000 {
        dbg!(i);
        let test_string = "a\nb\n";
        ts.ucmd()
          .args(&["-n", "0"])
          .pipe_in(test_string)
          .succeeds()
          .no_output();
    }
}

#[test]
fn test_when_output_closed_then_no_broken_pipe_with_verbose_header()
{
    let (at, mut cmd) = at_and_ucmd!();
    at.make_file("input")
      .set_len(10_000_000)
      .unwrap();

    let mut child = cmd
        .args(&["-v", "-c", "10000000", "input"])
        .set_stdout(Stdio::piped())
        .run_no_wait();
    // Dropping the stdout should not lead to an error, even when the first
    // write is the "==> input <==" header rather than file content.
    child.close_stdout();
    child.wait().unwrap().fails_silently();
}

#[test]
fn test_when_output_closed_then_no_broken_pipe_while_following() {
    let (at, mut cmd) = at_and_ucmd!();
    at.write("input", "line1\n");

    let mut child = cmd
        .args(&["-f", "input"])
        .set_stdout(Stdio::piped())
        .run_no_wait();
    // Dropping the stdout should not lead to an error once new data
    // arrives for the followed file to write out.
    child.close_stdout();
    at.append("input", "line2\n");
    child.wait().unwrap().fails_silently();
}

#[test]
fn test_child_when_run_with_stderr_to_stdout() {
    let ts = TestScenario::new("tail");
    let at = &ts.fixtures;

    at.write("data", "file data\n");

    let expected_stdout = "==> data <==\n\
                                file data\n\
                                tail: cannot open 'missing' for reading: No such file or directory\n";
    ts.ucmd()
      .args(&["data", "missing"])
      .stderr_to_stdout()
      .fails()
      .stdout_only(expected_stdout);
}

#[test]
fn tail_n_lines_with_emoji() {
    new_ucmd!()
        .args(&["-n", "1"])
        .pipe_in("a\n💐\n")
        .succeeds()
        .stdout_only("💐\n");
}

#[test]
fn test_tail_bytes_exceeds_file_size() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    // Should be > 4096 bytes (block size can vary):
    at.write("test_file.txt", &"x".repeat(5000));

    ts.ucmd()
      .arg("-c")
      .arg("1048576")
      .arg("test_file.txt")
      .succeeds()
      .stdout_only("x".repeat(5000));
}

#[test]
fn test_debug_flag_with_polling() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.touch("f");

    let mut child = ts
        .ucmd()
        .args(&["--debug", "-f", "--use-polling", "f"])
        .run_no_wait();

    child
        .make_assertion_with_delay(500)
        .is_alive();
    child
        .kill()
        .make_assertion()
        .with_all_output()
        .stderr_contains("tail: using polling mode");
}

#[test]
fn test_debug_follow_missing_file_prints_no_mode() {
    new_ucmd!()
        .args(&["--debug", "-f", "missing"])
        .fails_with_code(1)
        .stderr_does_not_contain("using");
}

#[test]
fn test_invalid_count_keeps_its_leading_zeros() {
    // Leading zeros are stripped only so the count is read as decimal rather
    // than octal. That is internal, so GNU still names the argument as typed.
    new_ucmd!()
        .args(&["-c", "0fb", "/dev/null"])
        .fails_with_code(1)
        .stderr_is("tail: invalid number of bytes: '0fb'\n");
    new_ucmd!()
        .args(&["-n", "000ff", "/dev/null"])
        .fails_with_code(1)
        .stderr_is("tail: invalid number of lines: '000ff'\n");
    // The sign is not put back with them: GNU reports `-c-0fb` as '0fb'.
    new_ucmd!()
        .args(&["-c-0fb", "/dev/null"])
        .fails_with_code(1)
        .stderr_is("tail: invalid number of bytes: '0fb'\n");
}

#[test]
fn test_header_quotes_names_needing_it() {
    // Same quoting rules as head: only names that need it are quoted.
    let (at, mut ucmd) = at_and_ucmd!();
    at.write("plain", "p\n");
    at.write("two words", "w\n");

    ucmd.args(&["-n1", "plain", "two words"])
        .succeeds()
        .stdout_only("==> plain <==\np\n\n==> 'two words' <==\nw\n");
}

// Windows rejects control characters in file names, so this one is unix-only.
#[test]
fn test_huge_max_unchanged_stats_is_clamped() {
    // A value beyond u32 and one beyond u128 are both clamped, like GNU.
    for value in [
        "99999999999999999999",
        "999999999999999999999999999999999999999999",
    ] {
        new_ucmd!()
            .arg(format!("--max-unchanged-stats={value}"))
            .pipe_in("a\n")
            .succeeds()
            .stdout_only("a\n");
    }
}

#[test]
fn test_invalid_max_unchanged_stats_is_rejected() {
    for value in ["-1", "abc"] {
        new_ucmd!()
            .arg(format!("--max-unchanged-stats={value}"))
            .pipe_in("a\n")
            .fails_with_code(1)
            .stderr_contains("invalid maximum number of unchanged stats between opens: '")
            .stderr_contains(value);
    }
}

#[rstest]
#[case::lines(4, &["-n10"], "two\n")]
#[case::last_line(1, &["-n1"], "two\n")]
#[case::bytes(4, &["-c10"], "two\n")]
#[case::last_bytes(1, &["-c2"], "o\n")]
#[case::from_line(1, &["-n+2"], "two\n")]
#[case::from_byte(4, &["-c+2"], "wo\n")]
#[case::at_eof(8, &["-n10"], "")]
#[case::past_eof_lines(9, &["-n10"], "")]
#[case::past_eof_bytes(9, &["-c10"], "")]
fn test_stdin_redirect_large_offset(
    #[case] offset: u64,
    #[case] args: &[&str],
    #[case] expected: &str,
    #[values(false, true)] presume_input_pipe: bool,
    #[values(false, true)] append_output: bool,
) {
    use std::fs::OpenOptions;

    let (at, mut ucmd) = at_and_ucmd!();
    // Keep the file large enough for seeking, with a short unread suffix.
    // Neither path may read before stdin's offset or include our appended output.
    let prefix = "prefix\n".repeat(100_000);
    let content = format!("{prefix}one\ntwo\n");
    at.write("f", &content);
    let mut input = File::open(at.plus("f")).unwrap();
    input
        .seek(SeekFrom::Start(prefix.len() as u64 + offset))
        .unwrap();
    if presume_input_pipe {
        ucmd.arg("---presume-input-pipe");
    }
    ucmd.args(args).set_stdin(input);
    if append_output {
        let output = OpenOptions::new()
            .append(true)
            .open(at.plus("f"))
            .unwrap();
        run_appending_to_input(
            &at,
            ucmd.arg("-v").set_stdout(output),
        );
        assert_eq!(
            at.read("f"),
            format!("{content}==> 'standard input' <==\n{expected}")
        );
    } else {
        ucmd.succeeds().stdout_only(expected);
    }
}
