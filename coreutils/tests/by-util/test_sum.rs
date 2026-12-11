// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use uutests::at_and_ucmd;
use uutests::new_ucmd;

#[test]
fn test_invalid_arg() {
    new_ucmd!()
        .arg("--definitely-invalid")
        .fails_with_code(1);
}

#[test]
fn test_bsd_single_file() {
    new_ucmd!()
        .arg("lorem_ipsum.txt")
        .succeeds()
        .stdout_only_fixture("bsd_single_file.expected");
}

#[test]
fn test_bsd_multiple_files() {
    new_ucmd!()
        .arg("lorem_ipsum.txt")
        .arg("alice_in_wonderland.txt")
        .succeeds()
        .stdout_only_fixture("bsd_multiple_files.expected");
}

#[test]
fn test_bsd_stdin() {
    new_ucmd!()
        .pipe_in_fixture("lorem_ipsum.txt")
        .succeeds()
        .stdout_only_fixture("bsd_stdin.expected");
}

#[test]
fn test_sysv_single_file() {
    new_ucmd!()
        .arg("-s")
        .arg("lorem_ipsum.txt")
        .succeeds()
        .stdout_only_fixture("sysv_single_file.expected");
}

#[test]
fn test_sysv_multiple_files() {
    new_ucmd!()
        .arg("-s")
        .arg("lorem_ipsum.txt")
        .arg("alice_in_wonderland.txt")
        .succeeds()
        .stdout_only_fixture("sysv_multiple_files.expected");
}

#[test]
fn test_sysv_stdin() {
    new_ucmd!()
        .arg("-s")
        .pipe_in_fixture("lorem_ipsum.txt")
        .succeeds()
        .stdout_only_fixture("sysv_stdin.expected");
}

#[test]
fn test_invalid_file() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.mkdir("a");

    ucmd.arg("a")
        .fails()
        .stderr_is("sum: a: Is a directory\n");
}

#[test]
fn test_invalid_file_does_not_stop_other_files() {
    // https://github.com/uutils/coreutils/issues/13131
    let (at, mut ucmd) = at_and_ucmd!();

    at.mkdir("d");
    at.write("f", "hello\n");

    ucmd.args(&["d", "f"])
        .fails_with_code(1)
        .stdout_is("36979     1 f\n")
        .stderr_is("sum: d: Is a directory\n");
}

#[test]
fn test_invalid_metadata() {
    let (_, mut ucmd) = at_and_ucmd!();

    ucmd.arg("b")
        .fails()
        .stderr_is("sum: b: No such file or directory\n");
}

#[test]
fn test_filename_ends_with_slash() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.touch("a");

    ucmd.arg("a/")
        .fails_with_code(1)
        .stderr_is("sum: a/: Not a directory\n");
}

#[test]
fn test_repeated_flags_are_accepted() {
    new_ucmd!()
        .args(&["-r", "-r"])
        .pipe_in("hello world\n")
        .succeeds()
        .stdout_only("03762     1\n");
    new_ucmd!()
        .args(&["-s", "-s"])
        .pipe_in("hello world\n")
        .succeeds()
        .stdout_only("1126 1\n");
}

#[test]
fn test_last_of_r_s_wins() {
    // https://github.com/uutils/coreutils/issues/15986
    // GNU uses whichever of -r (BSD) and -s (System V) comes last.
    new_ucmd!()
        .args(&["-s", "-r"])
        .pipe_in("hello world\n")
        .succeeds()
        .stdout_only("03762     1\n");
    new_ucmd!()
        .args(&["-r", "-s"])
        .pipe_in("hello world\n")
        .succeeds()
        .stdout_only("1126 1\n");
}
