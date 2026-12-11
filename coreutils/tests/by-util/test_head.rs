// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore (words) bogusfile emptyfile abcdefghijklmnopqrstuvwxyz abcdefghijklmnopqrstu

use uutests::new_ucmd;
use uutests::util::TestScenario;
use uutests::util_name;

static INPUT: &str = "lorem_ipsum.txt";

#[test]
fn test_invalid_arg() {
    new_ucmd!()
        .arg("--definitely-invalid")
        .fails_with_code(1);
}

#[test]
fn test_stdin_default() {
    new_ucmd!()
        .pipe_in_fixture(INPUT)
        .succeeds()
        .stdout_is_fixture("lorem_ipsum_default.expected");
}

#[test]
fn test_stdin_1_line_obsolete() {
    new_ucmd!()
        .args(&["-1"])
        .pipe_in_fixture(INPUT)
        .succeeds()
        .stdout_is_fixture("lorem_ipsum_1_line.expected");
}

#[test]
fn test_stdin_1_line() {
    new_ucmd!()
        .args(&["-n", "1"])
        .pipe_in_fixture(INPUT)
        .succeeds()
        .stdout_is_fixture("lorem_ipsum_1_line.expected");
}

#[test]
fn test_stdin_negative_23_line() {
    new_ucmd!()
        .args(&["-n", "-23"])
        .pipe_in_fixture(INPUT)
        .succeeds()
        .stdout_is_fixture("lorem_ipsum_1_line.expected");
}

#[test]
fn test_stdin_5_chars() {
    new_ucmd!()
        .args(&["-c", "5"])
        .pipe_in_fixture(INPUT)
        .succeeds()
        .stdout_is_fixture("lorem_ipsum_5_chars.expected");
}

#[test]
fn test_single_default() {
    new_ucmd!()
        .arg(INPUT)
        .succeeds()
        .stdout_is_fixture("lorem_ipsum_default.expected");
}

#[test]
fn test_single_1_line_obsolete() {
    new_ucmd!()
        .args(&["-1", INPUT])
        .succeeds()
        .stdout_is_fixture("lorem_ipsum_1_line.expected");
}

#[test]
fn test_single_1_line() {
    new_ucmd!()
        .args(&["-n", "1", INPUT])
        .succeeds()
        .stdout_is_fixture("lorem_ipsum_1_line.expected");
}

#[test]
fn test_single_1_line_presume_input_pipe() {
    new_ucmd!()
        .args(&["---presume-input-pipe", "-n", "1", INPUT])
        .succeeds()
        .stdout_is_fixture("lorem_ipsum_1_line.expected");
}

#[test]
fn test_single_5_chars() {
    new_ucmd!()
        .args(&["-c", "5", INPUT])
        .succeeds()
        .stdout_is_fixture("lorem_ipsum_5_chars.expected");
}

#[test]
fn test_verbose() {
    new_ucmd!()
        .args(&["-v", INPUT])
        .succeeds()
        .stdout_is_fixture("lorem_ipsum_verbose.expected");
}

#[test]
fn test_spams_newline() {
    new_ucmd!()
        .pipe_in("a")
        .succeeds()
        .stdout_is("a");
}

#[test]
fn test_byte_syntax() {
    new_ucmd!()
        .args(&["-1c"])
        .pipe_in("abc")
        .succeeds()
        .stdout_is("a");
}

#[test]
fn test_line_syntax() {
    new_ucmd!()
        .args(&["-n", "2048m"])
        .pipe_in("a\n")
        .succeeds()
        .stdout_is("a\n");
}

#[test]
fn test_zero_terminated_syntax() {
    new_ucmd!()
        .args(&["-z", "-n", "1"])
        .pipe_in("x\0y")
        .succeeds()
        .stdout_is("x\0");
}

#[test]
fn test_zero_terminated_syntax_2() {
    new_ucmd!()
        .args(&["-z", "-n", "2"])
        .pipe_in("x\0y")
        .succeeds()
        .stdout_is("x\0y");
}

#[test]
fn test_non_terminated_input() {
    new_ucmd!()
        .args(&["-n", "-1"])
        .pipe_in("x\ny")
        .succeeds()
        .stdout_is("x\n");
}

#[test]
fn test_zero_terminated_negative_lines() {
    new_ucmd!()
        .args(&["-z", "-n", "-1"])
        .pipe_in("x\0y\0z\0")
        .succeeds()
        .stdout_is("x\0y\0");
}

#[test]
fn test_negative_byte_syntax() {
    new_ucmd!()
        .args(&["--bytes=-2"])
        .pipe_in("a\n")
        .succeeds()
        .no_output();
}

#[test]
fn test_negative_bytes_greater_than_input_size_stdin() {
    new_ucmd!()
        .args(&["-c", "-2"])
        .pipe_in("a")
        .succeeds()
        .no_output();
}

#[test]
fn test_negative_bytes_greater_than_input_size_file() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.write_bytes("f", b"a");
    ts.ucmd()
      .args(&["-c", "-2", "f"])
      .succeeds()
      .no_output();
}

#[test]
fn test_negative_zero_lines() {
    new_ucmd!()
        .arg("--lines=-0")
        .pipe_in("a\nb\n")
        .succeeds()
        .stdout_is("a\nb\n");
    new_ucmd!()
        .arg("--lines=-0")
        .pipe_in("a\nb")
        .succeeds()
        .stdout_is("a\nb");
}

#[test]
fn test_negative_zero_bytes() {
    new_ucmd!()
        .args(&["--bytes=-0"])
        .pipe_in("qwerty")
        .succeeds()
        .stdout_is("qwerty");
}

#[test]
fn test_zero_bytes_with_suffix() {
    // --bytes=0K makes head stop before draining stdin, so the harness's write may fail
    // with EPIPE. That is expected and must not fail the test.
    //
    // "0K" must be 0 bytes, not 1KiB (bare suffix parses as 1)
    new_ucmd!()
        .args(&["--bytes=0K"])
        .ignore_stdin_write_error()
        .pipe_in("qwerty")
        .ignore_stdin_write_error()
        .succeeds()
        .no_output();
    new_ucmd!()
        .args(&["--bytes=00K"])
        .ignore_stdin_write_error()
        .pipe_in("qwerty")
        .ignore_stdin_write_error()
        .succeeds()
        .no_output();
    new_ucmd!()
        .args(&["--bytes=+0K"])
        .ignore_stdin_write_error()
        .pipe_in("qwerty")
        .ignore_stdin_write_error()
        .succeeds()
        .no_output();
}

#[test]
fn test_no_such_file_or_directory() {
    new_ucmd!()
        .arg("no_such_file.toml")
        .fails()
        .stderr_contains("cannot open 'no_such_file.toml' for reading: No such file or directory");
}

#[test]
fn test_lines_leading_zeros() {
    new_ucmd!()
        .arg("--lines=010")
        .pipe_in("\n\n\n\n\n\n\n\n\n\n\n\n")
        .succeeds()
        .stdout_is("\n\n\n\n\n\n\n\n\n\n");
}

/// Test that each non-existent files gets its own error message printed.
#[test]
fn test_multiple_nonexistent_files() {
    new_ucmd!()
        .args(&["bogusfile1", "bogusfile2"])
        .fails()
        .stdout_does_not_contain("==> bogusfile1 <==")
        .stderr_contains("cannot open 'bogusfile1' for reading: No such file or directory")
        .stdout_does_not_contain("==> bogusfile2 <==")
        .stderr_contains("cannot open 'bogusfile2' for reading: No such file or directory");
}

// there was a bug not caught by previous tests
// where for negative n > 3, the total amount of lines
// was correct, but it would eat from the second line
#[test]
fn test_sequence_fixture() {
    new_ucmd!()
        .args(&["-n", "-10", "sequence"])
        .succeeds()
        .stdout_is_fixture("sequence.expected");
}

#[test]
fn test_file_backwards() {
    new_ucmd!()
        .args(&["-c", "-10", "lorem_ipsum.txt"])
        .succeeds()
        .stdout_is_fixture("lorem_ipsum_backwards_file.expected");
}

#[test]
fn test_zero_terminated() {
    new_ucmd!()
        .args(&["-z", "zero_terminated.txt"])
        .succeeds()
        .stdout_is_fixture("zero_terminated.expected");
}

#[test]
fn test_obsolete_extras() {
    new_ucmd!()
        .args(&["-5zv"])
        .pipe_in("1\x002\x003\x004\x005\x006")
        .succeeds()
        .stdout_is(
            "==> 'standard input' <==\n1\x002\x003\x004\x005\0",
        );
}

#[test]
fn test_obsolete_lines_suffix() {
    // `l` selects lines and keeps the multiplier of an earlier suffix.
    for (arg, expected) in [
        ("-2l", "a\nb\n"),
        ("-2cl", "a\nb\n"),
        ("-2lc", "a\n"),
        ("-3lq", "a\nb\nc\n"),
    ] {
        new_ucmd!()
            .arg(arg)
            .pipe_in("a\nb\nc\nd\n")
            .succeeds()
            .stdout_only(expected);
    }
    new_ucmd!()
        .args(&["-0l", "lorem_ipsum.txt"])
        .succeeds()
        .no_output();

    let input = "x\n".repeat(600);
    new_ucmd!()
        .arg("-1bl")
        .pipe_in(input.as_str())
        .succeeds()
        .stdout_only("x\n".repeat(512));
    new_ucmd!()
        .arg("-1lb")
        .pipe_in(input.as_str())
        .succeeds()
        .stdout_only("x\n".repeat(256));
}

#[test]
fn test_multiple_files() {
    new_ucmd!()
        .args(&["emptyfile.txt", "emptyfile.txt"])
        .succeeds()
        .stdout_is(
            "==> emptyfile.txt <==\n\n==> emptyfile.txt <==\n",
        );
}

#[test]
fn test_multiple_files_with_stdin() {
    new_ucmd!()
        .args(&["emptyfile.txt", "-", "emptyfile.txt"])
        .pipe_in("hello\n")
        .succeeds()
        .stdout_is(
            "==> emptyfile.txt <==

==> 'standard input' <==
hello

==> emptyfile.txt <==
",
        );
}

#[test]
fn test_bad_utf8() {
    let bytes: &[u8] = b"\xfc\x80\x80\x80\x80\xaf";
    new_ucmd!()
        .args(&["-c", "6"])
        .pipe_in(bytes)
        .succeeds()
        .stdout_is_bytes(bytes);
}

#[test]
fn test_bad_utf8_lines() {
    let input: &[u8] =
        b"\xfc\x80\x80\x80\x80\xaf\nb\xfc\x80\x80\x80\x80\xaf\nb\xfc\x80\x80\x80\x80\xaf";
    let output =
        b"\xfc\x80\x80\x80\x80\xaf\nb\xfc\x80\x80\x80\x80\xaf\n";
    new_ucmd!()
        .args(&["-n", "2"])
        .pipe_in(input)
        .succeeds()
        .stdout_is_bytes(output);
}

#[test]
fn test_head_invalid_num() {
    new_ucmd!()
        .args(&["-c", "1024R", "emptyfile.txt"])
        .succeeds()
        .no_output();
    new_ucmd!()
        .args(&["-n", "1024R", "emptyfile.txt"])
        .succeeds()
        .no_output();
    new_ucmd!()
        .args(&["-c", "1Y", "emptyfile.txt"])
        .succeeds()
        .no_output();
    new_ucmd!()
        .args(&["-n", "1Y", "emptyfile.txt"])
        .succeeds()
        .no_output();

    #[cfg(target_pointer_width = "32")]
    {
        let sizes = ["1000G", "10T"];
        for size in &sizes {
            new_ucmd!()
                .args(&["-c", size])
                .succeeds();
        }
    }

    #[cfg(target_pointer_width = "32")]
    {
        let sizes = ["-1000G", "-10T"];
        for size in &sizes {
            new_ucmd!()
                .args(&["-c", size])
                .succeeds()
                .no_output();
        }
    }
    new_ucmd!()
        .args(&["-c", "-³"])
        .fails()
        .stderr_is("head: invalid number of bytes: '³'\n");
}

#[test]
fn test_head_num_with_undocumented_sign_bytes() {
    // tail: '-' is not documented (8.32 man pages)
    // head: '+' is not documented (8.32 man pages)
    const ALPHABET: &str = "abcdefghijklmnopqrstuvwxyz";
    new_ucmd!()
        .args(&["-c", "5"])
        .pipe_in(ALPHABET)
        .succeeds()
        .stdout_is("abcde");
    new_ucmd!()
        .args(&["-c", "-5"])
        .pipe_in(ALPHABET)
        .succeeds()
        .stdout_is("abcdefghijklmnopqrstu");
    new_ucmd!()
        .args(&["-c", "+5"])
        .pipe_in(ALPHABET)
        .succeeds()
        .stdout_is("abcde");
}

#[test]
fn test_presume_input_pipe_default() {
    new_ucmd!()
        .args(&["---presume-input-pipe"])
        .pipe_in_fixture(INPUT)
        .succeeds()
        .stdout_is_fixture("lorem_ipsum_default.expected");
}

#[test]
fn test_presume_input_pipe_5_chars() {
    new_ucmd!()
        .args(&["-c", "5", "---presume-input-pipe"])
        .pipe_in_fixture(INPUT)
        .succeeds()
        .stdout_is_fixture("lorem_ipsum_5_chars.expected");
}

#[test]
fn test_all_but_last_bytes_large_file_piped() {
    // Validate print-all-but-last-n-bytes with a large piped-in (i.e. non-seekable) file.
    let scene = TestScenario::new(util_name!());
    let fixtures = &scene.fixtures;

    // First, create all our fixtures.
    let seq_20000_file_name = "seq_20000";
    let seq_19000_file_name = "seq_19000";
    let seq_19001_20000_file_name = "seq_19001_20000";
    scene
        .cmd("seq")
        .arg("20000")
        .set_stdout(fixtures.make_file(seq_20000_file_name))
        .succeeds();
    scene
        .cmd("seq")
        .arg("19000")
        .set_stdout(fixtures.make_file(seq_19000_file_name))
        .succeeds();
    scene
        .cmd("seq")
        .args(&["19001", "20000"])
        .set_stdout(fixtures.make_file(seq_19001_20000_file_name))
        .succeeds();

    let seq_19001_20000_file_length = fixtures
        .open(seq_19001_20000_file_name)
        .metadata()
        .unwrap()
        .len();
    scene
        .ucmd()
        .args(&["-c", &format!("-{seq_19001_20000_file_length}")])
        .pipe_in_fixture(seq_20000_file_name)
        .succeeds()
        .stdout_only_fixture(seq_19000_file_name);
}

#[test]
fn test_all_but_last_lines_large_file_presume_input_pipe() {
    // Validate print-all-but-last-n-lines on the non-seekable path for a large terminated input.
    // This input shape forces repeated buffer reuse while some chunks end mid-line.
    let scene = TestScenario::new(util_name!());
    let fixtures = &scene.fixtures;

    let input_file_name = "reused_line_chunks";
    let expected_output_file_name = "reused_line_chunks_elide_last";
    let line = "aaaaaa\n";
    let input_line_count: usize = 20_000;

    let mut input =
        String::with_capacity(line.len() * input_line_count);
    for _ in 0..input_line_count {
        input.push_str(line);
    }
    fixtures.write(input_file_name, &input);
    fixtures.write(
        expected_output_file_name,
        &line.repeat(input_line_count - 1),
    );

    scene
        .ucmd()
        .args(&[
            "---presume-input-pipe",
            "-n",
            "-1",
            input_file_name,
        ])
        .succeeds()
        .stdout_only_fixture(expected_output_file_name);
}

#[test]
fn test_all_but_last_lines_large_file() {
    // Create our fixtures on the fly. We need the input file to be at least double
    // the size of BUF_SIZE as specified in head.rs. Go for something a bit bigger
    // than that.
    let scene = TestScenario::new(util_name!());
    let fixtures = &scene.fixtures;
    let seq_20000_file_name = "seq_20000";
    let seq_20000_truncated_file_name = "seq_20000_truncated";
    let seq_1000_file_name = "seq_1000";
    scene
        .cmd("seq")
        .arg("20000")
        .set_stdout(fixtures.make_file(seq_20000_file_name))
        .succeeds();
    // Create a file the same as seq_20000 except for the final terminating endline.
    scene
        .ucmd()
        .args(&["-c", "-1", seq_20000_file_name])
        .set_stdout(
            fixtures.make_file(seq_20000_truncated_file_name),
        )
        .succeeds();
    scene
        .cmd("seq")
        .arg("1000")
        .set_stdout(fixtures.make_file(seq_1000_file_name))
        .succeeds();

    // Now run our tests.
    scene
        .ucmd()
        .args(&["-n", "-19000", seq_20000_file_name])
        .succeeds()
        .stdout_only_fixture(seq_1000_file_name);

    scene
        .ucmd()
        .args(&["-n", "-20000", seq_20000_file_name])
        .succeeds()
        .stdout_only_fixture("emptyfile.txt");

    scene
        .ucmd()
        .args(&["-n", "-20001", seq_20000_file_name])
        .succeeds()
        .stdout_only_fixture("emptyfile.txt");

    // Confirm correct behavior when the input file doesn't end with a newline.
    scene
        .ucmd()
        .args(&["-n", "-19000", seq_20000_truncated_file_name])
        .succeeds()
        .stdout_only_fixture(seq_1000_file_name);

    scene
        .ucmd()
        .args(&["-n", "-20000", seq_20000_truncated_file_name])
        .succeeds()
        .stdout_only_fixture("emptyfile.txt");

    scene
        .ucmd()
        .args(&["-n", "-20001", seq_20000_truncated_file_name])
        .succeeds()
        .stdout_only_fixture("emptyfile.txt");
}

#[test]
fn test_value_too_large() {
    const MAX: u64 = u64::MAX;

    new_ucmd!()
        .args(&["-n", format!("{MAX}0").as_str(), "lorem_ipsum.txt"])
        .succeeds();
}

#[test]
fn test_all_but_last_lines_huge_count_does_not_panic() {
    // https://github.com/uutils/coreutils/issues/12836
    new_ucmd!()
        .args(&["-n=-116265256266241262252526", "lorem_ipsum.txt"])
        .succeeds()
        .no_stdout();
}

#[test]
fn test_all_but_last_bytes_huge_count_does_not_panic() {
    // https://github.com/uutils/coreutils/issues/12837
    new_ucmd!()
        .args(&["-c=-116265256266241262252526", "lorem_ipsum.txt"])
        .succeeds()
        .no_stdout();
}

#[test]
fn test_all_but_last_lines() {
    new_ucmd!()
        .args(&["-n", "-15", "lorem_ipsum.txt"])
        .succeeds()
        .stdout_is_fixture(
            "lorem_ipsum_backwards_15_lines.expected",
        );
}

// Test that head handles non-UTF-8 file names without crashing

#[test]
fn test_do_not_attempt_to_read_a_directory() {
    new_ucmd!()
        .arg(".")
        .fails_with_code(1)
        .stderr_contains("error reading '.'");
}

/// Regression test for <https://github.com/uutils/coreutils/issues/12215>
/// `head -c0 <directory>` should succeed (nothing to read), matching GNU.
#[test]
fn test_zero_bytes_on_directory_succeeds() {
    new_ucmd!()
        .args(&["-c", "0", "."])
        .succeeds()
        .no_output();
}

/// `head -n0 <directory>` should also succeed.
#[test]
fn test_zero_lines_on_directory_succeeds() {
    new_ucmd!()
        .args(&["-n", "0", "."])
        .succeeds()
        .no_output();
}

#[test]
fn test_invalid_count_keeps_its_leading_zeros() {
    // Leading zeros are stripped only so the count is read as decimal rather
    // than octal. That is internal, so GNU still names the argument as typed.
    new_ucmd!()
        .args(&["-c", "0fb", "/dev/null"])
        .fails_with_code(1)
        .stderr_is("head: invalid number of bytes: '0fb'\n");
    new_ucmd!()
        .args(&["-n", "00x", "/dev/null"])
        .fails_with_code(1)
        .stderr_is("head: invalid number of lines: '00x'\n");
}

#[test]
fn test_lowercase_multiplier_suffixes_rejected() {
    // GNU accepts a lowercase suffix only for "k" and "m"; every other
    // multiplier must be uppercase. "b" is bare-only (no B/iB/D form).
    for suffix in ["g", "t", "p", "e", "z", "y", "r", "q"] {
        new_ucmd!()
            .args(&["-c", &format!("2{suffix}")])
            .fails_with_code(1)
            .stderr_is(format!(
                "head: invalid number of bytes: '2{suffix}'\n"
            ));
        new_ucmd!()
            .args(&["-n", &format!("2{suffix}")])
            .fails_with_code(1)
            .stderr_is(format!(
                "head: invalid number of lines: '2{suffix}'\n"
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
fn test_header_quotes_names_needing_it() {
    // A name with a space must come back quoted, an ordinary one must not.
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.write("plain", "p\n");
    at.write("two words", "w\n");

    ts.ucmd()
      .args(&["-n1", "plain", "two words"])
      .succeeds()
      .stdout_only("==> plain <==\np\n\n==> 'two words' <==\nw\n");
}

// Windows rejects control characters in file names, so this one is unix-only.