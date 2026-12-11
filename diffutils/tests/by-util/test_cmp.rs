// This file is part of the uutils diffutils package.
//
// For the full copyright and license information, please view the LICENSE-*
// files that was distributed with this source code.

use rstest::rstest;

use uutests::{at_and_ts, new_ucmd};

#[rstest]
#[case::alone(&["--help"])]
#[case::missing_file(&["foo", "--help"])]
#[case::stop_parsing(&["--help", "--invalid"])]
#[case::incompatible_options(&["-l", "-s", "--help"])]
fn cmp_help(#[case] args: &[&str]) {
    new_ucmd!()
        .args(args)
        .succeeds()
        .stdout_only("Usage: cmp <from> <to>\n");
}

#[rstest]
#[case::short("-v")]
#[case::long("--version")]
fn cmp_version(#[case] arg: &str) {
    new_ucmd!()
        .arg(arg)
        .succeeds()
        .stdout_only(format!(
            "cmp (uutils diffutils) {}\n",
            env!("CARGO_PKG_VERSION")
        ));
}

// A file whose metadata length is 0 but which still yields bytes (/dev/zero)
// collapses the offset column to two characters, so the padding subtraction
// underflowed once the running offset reached three digits.
// The offset column is as wide as the bytes left after the skips, as in GNU
// cmp: 9 bytes are compared here, so the offsets take one column.
#[test]
fn cmp_verbose_offset_width_after_skip() {
    let (at, ts) = at_and_ts!();
    at.write("a", "0123456789abcdefghijklmnopqrstuvwxyz");
    at.write("b", "0123456789abcdefghijklmnopqrstuvwxyz");

    ts.ucmd()
      .args(&["-l", "--ignore-initial=27:26", "a", "b"])
      .fails_with_code(1)
      .stdout_str_check(|s| {
          s.starts_with("1 162 161\n2 163 162\n")
      })
      .stderr_str_check(|s| s.ends_with(" after byte 9\n"));
}

// With stdin on one side, the -l offset column is sized from the other operand,
// which is a regular file.
#[test]
fn cmp_verbose_offset_width_stdin() {
    let (at, ts) = at_and_ts!();
    at.write("b", "abcdeXghiY");

    ts.ucmd()
      .env("LC_ALL", "C")
      .args(&["-l", "-", "b"])
      .pipe_in("abcdefghij")
      .fails_with_code(1)
      .stdout_is(" 6 146 130\n10 152 131\n");

    ts.ucmd()
      .env("LC_ALL", "C")
      .args(&["-l", "b", "-"])
      .pipe_in("abcdefghij")
      .fails_with_code(1)
      .stdout_is(" 6 130 146\n10 131 152\n");
}

// /dev/stdin is a pipe here, so its metadata reports a size of 0. That size must
// not be used for the -s early exit, or equal input is reported as different.
#[test]
fn cmp_incompatible_params() {
    new_ucmd!()
        .args(&["-l", "-s", "/etc/passwd", "/etc/group"])
        .fails_with_code(2)
        .stderr_str_check(|s| {
            s.ends_with(": options -l and -s are incompatible\n")
        });
}

#[rstest]
#[case::equal("a\n", 0, "")]
#[case::different("b\n", 1, "a - differ: char 1, line 1\n")]
fn cmp_stdin(
    #[case] input: &str,
    #[case] code: i32,
    #[case] expected: &str,
) {
    let (at, ts) = at_and_ts!();
    at.write("a", "a\n");

    ts.ucmd()
      .arg("a")
      .pipe_in(input)
      .run()
      .code_is(code)
      .stdout_only(expected);
}

#[test]
fn cmp_equal_files() {
    let (at, ts) = at_and_ts!();
    at.write("a", "a\n");
    at.write("b", "a\n");

    ts.ucmd()
      .args(&["a", "b"])
      .succeeds()
      .no_output();
}

#[test]
fn cmp_one_file_empty() {
    let (at, ts) = at_and_ts!();
    at.write("a", "a\n");
    at.touch("b");

    ts.ucmd()
      .args(&["a", "b"])
      .fails_with_code(1)
      .stderr_contains(" EOF on ")
      .stderr_str_check(|s| s.ends_with(" which is empty\n"));
}

#[rstest]
#[case::default(&[], "a b differ: char 1, line 1\n")]
#[case::print_bytes(&["-b"], "a b differ: byte 1, line 1 is 141 a 142 b\n"
)]
#[case::verbose(&["-l"], "1 141 142\n2 142 143\n3 143 144\n")]
#[case::verbose_print_bytes(
    &["-l", "-b"],
    "1 141 a    142 b\n2 142 b    143 c\n3 143 c    144 d\n"
)]
fn cmp_immediate_difference(
    #[case] options: &[&str],
    #[case] expected: &str,
) {
    let (at, ts) = at_and_ts!();
    at.write("a", "abc\n");
    at.write("b", "bcd\n");

    ts.ucmd()
      .args(options)
      .args(&["a", "b"])
      .fails_with_code(1)
      .stdout_only(expected);
}

#[rstest]
#[case::default(&[], "a b differ: char 8, line 2\n", None)]
#[case::print_bytes(&["-b"], "a b differ: byte 8, line 2 is 147 g  12 ^J\n", None
)]
#[case::verbose(&["-l"], "8 147  12\n", Some(" after byte 8\n"))]
#[case::verbose_print_bytes(&["-b", "-l"], "8 147 g     12 ^J\n", Some(" after byte 8\n")
)]
fn cmp_newline_difference(
    #[case] options: &[&str],
    #[case] expected: &str,
    #[case] eof: Option<&str>,
) {
    let (at, ts) = at_and_ts!();
    at.write("a", "abc\ndefg");
    at.write("b", "abc\ndef\ng");

    let result = ts
        .ucmd()
        .args(options)
        .args(&["a", "b"])
        .fails_with_code(1);
    result.stdout_is(expected);
    match eof {
        Some(eof) => result
            .stderr_contains(" EOF on")
            .stderr_str_check(|s| s.ends_with(eof)),
        None => result.no_stderr(),
    };
}

// -n limits the comparison, -i skips the start of both files.
#[rstest]
#[case::max_bytes_before_difference(&["-l", "-b", "-n", "3"], 0, "")]
#[case::max_bytes_at_difference(&["-l", "-b", "-n", "4"], 1, "4  40      144 d\n"
)]
#[case::max_bytes(&["-l", "-b", "-n", "13"], 1, " 4  40      144 d\n 8  40      150 h\n"
)]
#[case::max_bytes_suffix(&["-l", "-b", "-n", "1K"], 1, " 4  40      144 d\n 8  40      150 h\n"
)]
#[case::skip_past_differences(&["-l", "-b", "-i", "8"], 0, "")]
#[case::skip(&["-b", "-i", "4"], 1, "a b differ: byte 4, line 1 is  40   150 h\n"
)]
fn cmp_max_bytes_and_skip(
    #[case] options: &[&str],
    #[case] code: i32,
    #[case] expected: &str,
) {
    let (at, ts) = at_and_ts!();
    at.write("a", "abc efg ijkl\n");
    at.write("b", "abcdefghijkl\n");

    ts.ucmd()
      .args(options)
      .args(&["a", "b"])
      .run()
      .code_is(code)
      .stdout_only(expected);
}

#[rstest]
#[case::option(&["-i", "3", "a", "b"], 0)]
// A smaller positional skip does not override -i
#[case::smaller_positional(&["-i", "3", "a", "b", "1", "1"], 0)]
// Single positional argument should only affect first file.
#[case::single_positional(&["a", "b", "3"], 1)]
#[case::positionals(&["a", "b", "3", "3"], 0)]
fn cmp_skip_args_parsing(
    #[case] args: &[&str],
    #[case] code: i32,
) {
    let (at, ts) = at_and_ts!();
    at.write("a", "---abc\n");
    at.write("b", "###abc\n");

    let expected = if code == 0 {
        ""
    } else {
        "a b differ: char 1, line 1\n"
    };
    ts.ucmd()
      .args(args)
      .run()
      .code_is(code)
      .stdout_only(expected);
}

// Like GNU cmp, the larger of -i and the positional skip wins.
#[rstest]
#[case::larger_positional(&["-i", "1", "a", "b", "5", "5"], 0)]
// The same applies when -i is given more than once.
#[case::repeated_option(&["-i", "5", "--ignore-initial=1", "a", "b"], 0
)]
#[case::both_too_small(&["-i", "1", "a", "b", "2", "2"], 1)]
fn cmp_skip_uses_larger_of_option_and_positional(
    #[case] args: &[&str],
    #[case] code: i32,
) {
    let (at, ts) = at_and_ts!();
    at.write("a", "12345xyz\n");
    at.write("b", "abcdexyz\n");

    let expected = if code == 0 {
        ""
    } else {
        "a b differ: char 1, line 1\n"
    };
    ts.ucmd()
      .args(args)
      .run()
      .code_is(code)
      .stdout_only(expected);
}

#[test]
fn cmp_skip_suffix_parsing() {
    let (at, ts) = at_and_ts!();
    at.write("a", &format!("{}c\n", "a".repeat(1024)));
    at.write("b", &format!("{}c\n", "b".repeat(1024)));

    ts.ucmd()
      .args(&["--ignore-initial=1K", "a", "b"])
      .succeeds()
      .no_output();
}

#[test]
fn cmp_print_bytes_high_byte() {
    let (at, ts) = at_and_ts!();
    at.write("a", "a");
    at.write_bytes("b", &[0xC3]);

    // GNU cmp does not pad the printed bytes, whatever the second byte is.
    ts.ucmd()
      .args(&["-b", "a", "b"])
      .fails_with_code(1)
      .stdout_only(
          "a b differ: byte 1, line 1 is 141 a 303 M-C\n",
      );
}

#[test]
fn cmp_binary() {
    let (at, ts) = at_and_ts!();
    let mut bytes = vec![
        0, 15, 31, 32, 33, 40, 64, 126, 127, 128, 129, 200, 254, 255,
    ];
    at.write_bytes("a", &bytes);
    bytes.reverse();
    at.write_bytes("b", &bytes);

    ts.ucmd()
      .args(&["-l", "-b", "a", "b"])
      .fails_with_code(1)
      .stdout_is(concat!(
      " 1   0 ^@   377 M-^?\n",
      " 2  17 ^O   376 M-~\n",
      " 3  37 ^_   310 M-H\n",
      " 4  40      201 M-^A\n",
      " 5  41 !    200 M-^@\n",
      " 6  50 (    177 ^?\n",
      " 7 100 @    176 ~\n",
      " 8 176 ~    100 @\n",
      " 9 177 ^?    50 (\n",
      "10 200 M-^@  41 !\n",
      "11 201 M-^A  40  \n",
      "12 310 M-H   37 ^_\n",
      "13 376 M-~   17 ^O\n",
      "14 377 M-^?   0 ^@\n"
      ));
}

// Many newlines spread over several read buffers must still give the right
// line number, both for a difference and for an EOF.
#[test]
fn cmp_line_number_after_many_lines() {
    let (at, ts) = at_and_ts!();
    let lines = "x\n".repeat(30_000);

    at.write("a", &format!("{lines}A"));
    at.write("b", &format!("{lines}B"));
    ts.ucmd()
      .args(&["a", "b"])
      .env("LC_ALL", "C")
      .fails_with_code(1)
      .stdout_only("a b differ: char 60001, line 30001\n");

    at.write("a", &lines);
    at.write("b", &format!("{lines}more"));
    ts.ucmd()
      .args(&["a", "b"])
      .fails_with_code(1)
      .stderr_str_check(|s| {
          s.ends_with(" after byte 60000, line 30000\n")
      });
}

// LC_ALL overrides LC_MESSAGES, which overrides LANG; empty values are unset.
#[rstest]
#[case::nothing_set(&[], "char")]
#[case::lc_all_c(&[("LC_ALL", "C"), ("LC_MESSAGES", "en_US.UTF-8")], "char"
)]
#[case::lc_all_utf8(&[("LC_ALL", "en_US.UTF-8"), ("LC_MESSAGES", "C")], "byte"
)]
#[case::lc_messages_posix(&[("LC_MESSAGES", "POSIX"), ("LANG", "en_US.UTF-8")], "char"
)]
#[case::lc_messages_utf8(&[("LC_MESSAGES", "en_US.UTF-8"), ("LANG", "C")], "byte"
)]
#[case::lang_utf8(&[("LC_ALL", ""), ("LANG", "en_US.UTF-8")], "byte")]
#[case::lang_c(&[("LC_ALL", ""), ("LC_MESSAGES", ""), ("LANG", "C")], "char"
)]
fn cmp_difference_term_follows_messages_locale(
    #[case] variables: &[(&str, &str)],
    #[case] term: &str,
) {
    let (at, ts) = at_and_ts!();
    at.write("a", "abc\n");
    at.write("b", "bcd\n");

    // The command starts with a cleared environment except for the
    // LC_ALL=C default, which an empty value unsets.
    ts.ucmd()
      .env("LC_ALL", "")
      .envs(variables.iter().copied())
      .args(&["a", "b"])
      .fails_with_code(1)
      .stdout_is(format!("a b differ: {term} 1, line 1\n"));
}
