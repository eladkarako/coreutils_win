// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore bsdutils toybox

use uutests::at_and_ucmd;
use uutests::new_ucmd;

struct TestData<'b> {
    name: &'b str,
    args: &'b [&'b str],
    ins: &'b [&'b str],
    out: &'b str,
}

const EXAMPLE_DATA: &[TestData] = &[
    // Ensure that paste properly handles files lacking a final newline.
    TestData {
        name: "no-nl-1",
        args: &[],
        ins: &["a", "b"],
        out: "a\tb\n",
    },
    TestData {
        name: "no-nl-2",
        args: &[],
        ins: &["a\n", "b"],
        out: "a\tb\n",
    },
    TestData {
        name: "no-nl-3",
        args: &[],
        ins: &["a", "b\n"],
        out: "a\tb\n",
    },
    TestData {
        name: "no-nl-4",
        args: &[],
        ins: &["a\n", "b\n"],
        out: "a\tb\n",
    },
    TestData {
        name: "zno-nl-1",
        args: &["-z"],
        ins: &["a", "b"],
        out: "a\tb\0",
    },
    TestData {
        name: "zno-nl-2",
        args: &["-z"],
        ins: &["a\0", "b"],
        out: "a\tb\0",
    },
    TestData {
        name: "zno-nl-3",
        args: &["-z"],
        ins: &["a", "b\0"],
        out: "a\tb\0",
    },
    TestData {
        name: "zno-nl-4",
        args: &["-z"],
        ins: &["a\0", "b\0"],
        out: "a\tb\0",
    },
    // Same as above, but with a two lines in each input file and the
    // addition of the -d option to make SPACE be the output
    // delimiter.
    TestData {
        name: "no-nla-1",
        args: &["-d", " "],
        ins: &["1\na", "2\nb"],
        out: "1 2\na b\n",
    },
    TestData {
        name: "no-nla-2",
        args: &["-d", " "],
        ins: &["1\na\n", "2\nb"],
        out: "1 2\na b\n",
    },
    TestData {
        name: "no-nla-3",
        args: &["-d", " "],
        ins: &["1\na", "2\nb\n"],
        out: "1 2\na b\n",
    },
    TestData {
        name: "no-nla-4",
        args: &["-d", " "],
        ins: &["1\na\n", "2\nb\n"],
        out: "1 2\na b\n",
    },
    TestData {
        name: "zno-nla1",
        args: &["-zd", " "],
        ins: &["1\0a", "2\0b"],
        out: "1 2\0a b\0",
    },
    TestData {
        name: "zno-nla2",
        args: &["-zd", " "],
        ins: &["1\0a\0", "2\0b"],
        out: "1 2\0a b\0",
    },
    TestData {
        name: "zno-nla3",
        args: &["-zd", " "],
        ins: &["1\0a", "2\0b\0"],
        out: "1 2\0a b\0",
    },
    TestData {
        name: "zno-nla4",
        args: &["-zd", " "],
        ins: &["1\0a\0", "2\0b\0"],
        out: "1 2\0a b\0",
    },
    TestData {
        name: "multibyte-delim",
        args: &["-d", "💣"],
        ins: &["1\na\n", "2\nb\n"],
        out: "1💣2\na💣b\n",
    },
    TestData {
        name: "multibyte-delim-serial",
        args: &["-d", "💣", "-s"],
        ins: &["1\na\n", "2\nb\n"],
        out: "1💣a\n2💣b\n",
    },
    TestData {
        name: "trailing whitespace",
        args: &["-d", "|"],
        ins: &["1 \na \n", "2\t\nb\t\n"],
        out: "1 |2\t\na |b\t\n",
    },
    TestData {
        name: "utf8-2byte-delim",
        args: &["-d", "\u{00A2}"],
        ins: &["1\n2\n", "a\nb\n"],
        out: "1\u{00A2}a\n2\u{00A2}b\n",
    },
    TestData {
        name: "utf8-3byte-delim",
        args: &["-d", "\u{20AC}"],
        ins: &["1\n2\n", "a\nb\n"],
        out: "1\u{20AC}a\n2\u{20AC}b\n",
    },
    TestData {
        name: "utf8-4byte-delim",
        args: &["-d", "\u{1F600}", "-s"],
        ins: &["1\n2\n3\n"],
        out: "1\u{1F600}2\u{1F600}3\n",
    },
    TestData {
        name: "utf8-multi-delim-cycle",
        args: &["-d", "\u{00A2}\u{20AC}"],
        ins: &["a\nb\nc\n", "1\n2\n3\n", "x\ny\nz\n"],
        out: "a\u{00A2}1\u{20AC}x\nb\u{00A2}2\u{20AC}y\nc\u{00A2}3\u{20AC}z\n",
    },
];

#[test]
fn test_invalid_arg() {
    new_ucmd!()
        .arg("--definitely-invalid")
        .fails_with_code(1);
}

#[test]
fn test_delimiter_hyphen_leading_as_separate_arg() {
    // A hyphen-leading delimiter value passed as its own argument (not
    // attached with `-d-x`/`=`) must not be mistaken for a new,
    // unrecognized flag.
    let (at, mut ucmd) = at_and_ucmd!();
    at.write("f1", "a\nb\n");
    at.write("f2", "1\n2\n");
    ucmd.args(&["-d", "-x", "f1", "f2"])
        .succeeds()
        .stdout_is("a-1\nb-2\n");
}

#[test]
fn test_combine_pairs_of_lines() {
    for s in ["-s", "--serial"] {
        for d in ["-d", "--delimiters"] {
            new_ucmd!()
                .args(&[s, d, "\t\n", "html_colors.txt"])
                .succeeds()
                .stdout_is_fixture("html_colors.expected");
        }
    }
}

#[test]
fn test_multi_stdin() {
    for d in ["-d", "--delimiters"] {
        new_ucmd!()
            .args(&[d, "\t\n", "-", "-"])
            .pipe_in_fixture("html_colors.txt")
            .succeeds()
            .stdout_is_fixture("html_colors.expected");
    }
}

#[test]
// TODO: make this test work on Windows
#[test]
fn test_delimiter_list_ending_with_unescaped_backslash() {
    for d in ["-d", "--delimiters"] {
        new_ucmd!()
            .args(&[d, r"\"])
            .fails()
            .stderr_contains(r"delimiter list ends with an unescaped backslash: \");

        new_ucmd!()
            .args(&[d, r"\\\"])
            .fails()
            .stderr_contains(r"delimiter list ends with an unescaped backslash: \\\");

        new_ucmd!()
            .args(&[d, r"_\"])
            .fails()
            .stderr_contains(r"delimiter list ends with an unescaped backslash: _\");
    }
}

#[test]
fn test_delimiter_list_empty() {
    for option_style in ["-d", "--delimiters"] {
        new_ucmd!()
            .args(&[option_style, "", "-s"])
            .pipe_in(
                "\
A ALPHA 1 _
B BRAVO 2 _
C CHARLIE 3 _
",
            )
            .succeeds()
            .stdout_only(
                "\
A ALPHA 1 _B BRAVO 2 _C CHARLIE 3 _
",
            );
    }
}

// Was panicking (usize subtraction that would have resulted in a negative number)
// Not observable in release builds, since integer overflow checking is not enabled
#[test]
fn test_delimiter_truncation() {
    for option_style in ["-d", "--delimiters"] {
        new_ucmd!()
            .args(&[option_style, "!@#", "-s", "-", "-", "-"])
            .pipe_in(
                "\
FIRST
SECOND
THIRD
FOURTH
ABCDEFG
",
            )
            .succeeds()
            .stdout_only(
                "\
FIRST!SECOND@THIRD#FOURTH!ABCDEFG


",
            );
    }
}

// With `-s`, each input file is written as its own output line, so the
// delimiter list must restart from its first element for every file instead
// of carrying the cycle over from the previous one.
#[test]
fn test_serial_delimiter_list_resets_per_file() {
    for option_style in ["-d", "--delimiters"] {
        for serial in ["-s", "--serial"] {
            let (at, mut ucmd) = at_and_ucmd!();
            at.write("f1", "a\nb\n");
            at.write("f2", "c\nd\ne\n");
            at.write("f3", "f\ng\n");

            ucmd.args(&[
                option_style,
                ":|",
                serial,
                "f1",
                "f2",
                "f3",
            ])
                .succeeds()
                .stdout_only("a:b\nc:d|e\nf:g\n");
        }
    }
}

#[test]
fn test_three_trailing_backslashes_delimiter() {
    const ONE_BACKSLASH_STR: &str = r"\";

    let three_backslashes_string = ONE_BACKSLASH_STR.repeat(3);

    for option_style in ["-d", "--delimiters"] {
        new_ucmd!()
            .args(&[option_style, &three_backslashes_string])
            .fails()
            .no_stdout()
            .stderr_str_check(|st| {
                st.ends_with(&format!(
                    ": delimiter list ends with an unescaped backslash: {three_backslashes_string}\n"
                ))
            });
    }
}

// "If any other characters follow the <backslash>, the results are unspecified."
// https://pubs.opengroup.org/onlinepubs/9799919799/utilities/paste.html
// However, other implementations remove the backslash
#[test]
fn test_posix_unspecified_delimiter() {
    for option_style in ["-d", "--delimiters"] {
        new_ucmd!()
            .args(&[option_style, r"\z", "-s"])
            .pipe_in(
                "\
1
2
3
4
",
            )
            .succeeds()
            .stdout_only(
                "\
1z2z3z4
",
            );
    }
}

// "Empty string (not a null character)"
// https://pubs.opengroup.org/onlinepubs/9799919799/utilities/paste.html
#[test]
fn test_backslash_zero_delimiter() {
    for option_style in ["-d", "--delimiters"] {
        new_ucmd!()
            .args(&[option_style, r"\0z\0", "-s"])
            .pipe_in(
                "\
1
2
3
4
5
6
",
            )
            .succeeds()
            .stdout_only(
                "\
12z345z6
",
            );
    }
}

#[test]
fn test_paste_delimiter_escape_sequences() {
    let cases: &[(&str, u8)] = &[
        (r"\b", 0x08),
        (r"\f", 0x0C),
        (r"\r", 0x0D),
        (r"\v", 0x0B),
    ];
    for &(esc, byte) in cases {
        let expected = [b'a', byte, b'b', byte, b'c', b'\n'];
        new_ucmd!()
            .args(&["-s", "-d", esc])
            .pipe_in("a\nb\nc\n")
            .succeeds()
            .stdout_only_bytes(expected);
    }
}

// As of 2024-10-09, only bsdutils (https://github.com/dcantrell/bsdutils, derived from FreeBSD) and toybox handle
// multibyte delimiter characters in the way a user would likely expect. BusyBox and GNU Core Utilities do not.
#[test]
fn test_multi_byte_delimiter() {
    for option_style in ["-d", "--delimiters"] {
        new_ucmd!()
            // A multibyte delimiter is stepped per character in a UTF-8 locale.
            .env("LC_ALL", "C.UTF-8")
            .args(&[option_style, "!ß@", "-s"])
            .pipe_in(
                "\
1
2
3
4
5
6
",
            )
            .succeeds()
            .stdout_only(
                "\
1!2ß3@4!5ß6
",
            );
    }
}

#[test]
fn test_data() {
    for example in EXAMPLE_DATA {
        let (at, mut ucmd) = at_and_ucmd!();
        let mut ins = vec![];
        for (i, one_in) in example.ins.iter().enumerate() {
            let file = format!("in{i}");
            at.write(&file, one_in);
            ins.push(file);
        }
        println!("{}", example.name);
        // Some examples use multibyte delimiters, which need a UTF-8 locale.
        ucmd.env("LC_ALL", "C.UTF-8")
            .args(example.args)
            .args(&ins)
            .succeeds()
            .stdout_is(example.out);
    }
}

#[test]
fn test_repeated_delimiter_takes_the_last() {
    // GNU lets a later -d override an earlier one rather than erroring.
    new_ucmd!()
        .args(&["-d", ",", "-d", ":", "-s", "-"])
        .pipe_in("a\nb\n")
        .succeeds()
        .stdout_is("a:b\n");
}

#[test]
fn test_crlf_input_in_serial_mode() {
    let expected = "1,2,3\n";

    new_ucmd!()
        .args(&["-s", "-d", ","])
        .pipe_in(b"1\r\n2\r\n3\r\n")
        .succeeds()
        .stdout_is(expected);
}

#[test]
fn test_crlf_input_in_parallel_mode() {
    let expected = "1\t3\n2\t4\n";

    let (at, mut ucmd) = at_and_ucmd!();

    at.write_bytes("a", b"1\r\n2\r\n");
    at.write_bytes("b", b"3\r\n4\r\n");

    ucmd.arg("a")
        .arg("b")
        .succeeds()
        .stdout_is(expected);
}

#[test]
fn test_crlf_kept_when_input_is_zero_terminated() {
    new_ucmd!()
        .args(&["-s", "-z", "-d", ","])
        .pipe_in(b"1\r\n2\r\0")
        .succeeds()
        .stdout_is("1\r\n2\r\0");
}

#[test]
fn test_crlf_input_of_a_single_file_is_copied() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.write_bytes("a", b"1\r\n2\r\n");

    ucmd.arg("a")
        .succeeds()
        .stdout_is("1\r\n2\r\n");
}

#[test]
fn test_crlf_kept_when_last_line_ends_with_cr_and_no_newline() {
    let expected = "1,2\r\n";

    new_ucmd!()
        .args(&["-s", "-d", ","])
        .pipe_in(b"1\r\n2\r")
        .succeeds()
        .stdout_is(expected);
}

#[test]
fn test_crlf_delimiter_not_eaten_by_an_empty_line() {
    let expected = "1\r\n";

    new_ucmd!()
        .args(&["-s", "-d", "\\r"])
        .pipe_in(b"1\r\n\n")
        .succeeds()
        .stdout_is(expected);
}

#[test]
fn test_missing_file_is_named_in_error() {
    new_ucmd!()
        .arg("missing.txt")
        .fails_with_code(1)
        .no_stdout()
        .stderr_only(
            "paste: missing.txt: No such file or directory\n",
        );
}
