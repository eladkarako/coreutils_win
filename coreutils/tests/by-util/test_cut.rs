// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore defg naïve nave närd nøys ntøys nfjärd undelimited xbfw nbbbb

use uutests::{at_and_ucmd, new_ucmd};

static INPUT: &str = "lists.txt";

struct TestedSequence<'b> {
    name: &'b str,
    sequence: &'b str,
}

static EXAMPLE_SEQUENCES: &[TestedSequence] = &[
    TestedSequence {
        name: "singular",
        sequence: "2",
    },
    TestedSequence {
        name: "prefix",
        sequence: "-2",
    },
    TestedSequence {
        name: "suffix",
        sequence: "2-",
    },
    TestedSequence {
        name: "range",
        sequence: "2-4",
    },
    TestedSequence {
        name: "aggregate",
        sequence: "9-,6-7,-2,4",
    },
    TestedSequence {
        name: "subsumed",
        sequence: "2-,3",
    },
];

const COMPLEX_SEQUENCE: &str = "9-,6-7,-2,4";

#[test]
fn test_no_args() {
    new_ucmd!()
        .fails()
        .stderr_contains("cut: you must specify a list of bytes, characters, or fields");
}

#[test]
fn test_invalid_arg() {
    new_ucmd!()
        .arg("--definitely-invalid")
        .fails_with_code(1);
}

#[test]
fn test_range_error_messages() {
    // Mode-aware diagnostics for invalid ranges.
    let cases: &[(&[&str], &str)] = &[
        (
            &["-c0"],
            "cut: byte/character positions are numbered from 1",
        ),
        (
            &["-b0-7"],
            "cut: byte/character positions are numbered from 1",
        ),
        (&["-f0-9"], "cut: fields are numbered from 1"),
        (&["-f", ""], "cut: fields are numbered from 1"),
        (
            &["-c", ""],
            "cut: byte/character positions are numbered from 1",
        ),
        (&["-f", "q"], "cut: invalid field value 'q'"),
        (&["-c", "zz"], "cut: invalid byte/character position 'zz'"),
        (&["-f", "9-4"], "cut: invalid decreasing range"),
        (&["-c", "-"], "cut: invalid range with no endpoint: -"),
        (&["-f", "8,-"], "cut: invalid range with no endpoint: -"),
        // The offending text is what could not be consumed, not the whole item.
        (&["-f", "7k"], "cut: invalid field value 'k'"),
        (&["-f", "4-w2"], "cut: invalid field value 'w2'"),
        (
            &["-c", "3x-5"],
            "cut: invalid byte/character position 'x-5'",
        ),
        // A leading sign is not part of a number here.
        (&["-f", "+6"], "cut: invalid field value '+6'"),
        // A second dash makes it a malformed range instead.
        (&["-f", "2-5-8"], "cut: invalid field range"),
        (&["-c", "3--6"], "cut: invalid byte or character range"),
        // `usize::MAX` itself is rejected, and so is anything above it.
        (
            &["-f", "18446744073709551615"],
            "cut: field number '18446744073709551615' is too large",
        ),
        (
            &["-c", "4-77777777777777777777777"],
            "cut: byte/character offset '77777777777777777777777' is too large",
        ),
    ];
    for (args, expected) in cases {
        new_ucmd!()
            .args(args)
            .fails_with_code(1)
            .stderr_contains(*expected);
    }
}

#[test]
fn test_field_only_options_without_fields() {
    new_ucmd!()
        .args(&["-s", "-c7"])
        .fails_with_code(1)
        .stderr_contains(
            "cut: suppressing non-delimited lines makes sense\n\tonly when operating on fields",
        );
}

#[test]
fn test_delimiter_and_whitespace_are_exclusive() {
    new_ucmd!()
        .args(&["-w", "-d,", "-f3"])
        .fails_with_code(1)
        .stderr_contains("cut: -d and -w are mutually exclusive");
}

#[test]
fn test_byte_sequence() {
    for param in ["-b", "--bytes", "--byt"] {
        for example_seq in EXAMPLE_SEQUENCES {
            new_ucmd!()
                .args(&[param, example_seq.sequence, INPUT])
                .succeeds()
                .stdout_only_fixture(format!(
                    "sequences/byte_{}.expected",
                    example_seq.name
                ));
        }
    }
}

#[test]
fn test_char_sequence() {
    for param in ["-c", "--characters", "--char"] {
        for example_seq in EXAMPLE_SEQUENCES {
            //as of coreutils 8.25 a char range is effectively the same as a byte range; there is no distinct treatment of utf8 chars.
            new_ucmd!()
                .args(&[param, example_seq.sequence, INPUT])
                .succeeds()
                .stdout_only_fixture(format!(
                    "sequences/byte_{}.expected",
                    example_seq.name
                ));
        }
    }
}

#[test]
fn test_field_sequence() {
    for param in ["-f", "--fields", "--fie"] {
        for example_seq in EXAMPLE_SEQUENCES {
            new_ucmd!()
                .args(&[param, example_seq.sequence, INPUT])
                .succeeds()
                .stdout_only_fixture(format!(
                    "sequences/field_{}.expected",
                    example_seq.name
                ));
        }
    }
}

#[test]
fn test_whitespace_delimited() {
    new_ucmd!()
        .args(&["-w", "-f", COMPLEX_SEQUENCE, INPUT])
        .succeeds()
        .stdout_only_fixture("whitespace_delimited.expected");
}

#[test]
fn test_whitespace_with_explicit_delimiter() {
    new_ucmd!()
        .args(&["-w", "-f", COMPLEX_SEQUENCE, "-d:"])
        .fails_with_code(1);
}

#[test]
fn test_whitespace_with_byte() {
    // `-w` counts as an input delimiter for the purpose of this diagnostic.
    new_ucmd!()
        .args(&["-w", "-b", COMPLEX_SEQUENCE])
        .fails_with_code(1)
        .stderr_contains("cut: an input delimiter makes sense\n\tonly when operating on fields");
}

#[test]
fn test_whitespace_with_char() {
    new_ucmd!()
        .args(&["-c", COMPLEX_SEQUENCE, "-w"])
        .fails_with_code(1)
        .stderr_contains("cut: an input delimiter makes sense\n\tonly when operating on fields");
}

#[test]
fn test_delimiter_with_byte_and_char() {
    for conflicting_arg in ["-c", "-b"] {
        new_ucmd!()
            .args(&[conflicting_arg, COMPLEX_SEQUENCE, "-d="])
            .fails_with_code(1)
            .stderr_contains(
                "cut: an input delimiter makes sense\n\tonly when operating on fields",
            );
    }
}

#[test]
fn test_too_large() {
    new_ucmd!()
        .args(&["-b1-18446744073709551615", "/dev/null"])
        .fails_with_code(1);
}

#[test]
fn test_delimiter() {
    for param in ["-d", "--delimiter", "--del"] {
        new_ucmd!()
            .args(&[param, ":", "-f", COMPLEX_SEQUENCE, INPUT])
            .succeeds()
            .stdout_only_fixture("delimiter_specified.expected");
    }
}

#[test]
fn test_delimiter_with_more_than_one_char() {
    new_ucmd!()
        .args(&["-d", "ab", "-f1"])
        .fails()
        .stderr_contains(
            "cut: the delimiter must be a single character",
        )
        .no_stdout();
}

#[test]
fn test_output_delimiter() {
    for param in ["--output-delimiter=@", "--output-del=@", "-O@"] {
        // with default field delimiter (tab)
        new_ucmd!()
            .arg(param)
            .arg("-f1,2")
            .pipe_in("a:\tb:\tc:\n")
            .succeeds()
            .stdout_only("a:@b:\n");

        // with custom field delimiter
        new_ucmd!()
            .arg(param)
            .arg("-f1,2")
            .arg("-d:")
            .pipe_in("a:\tb:\tc\n")
            .succeeds()
            .stdout_only("a@\tb\n");

        // with no field delimiter
        new_ucmd!()
            .arg(param)
            .arg("-f1,2")
            .pipe_in("a:b:c\n")
            .succeeds()
            .stdout_only("a:b:c\n");
    }
}

#[test]
fn test_output_delimiter_starting_with_hyphen() {
    for args in [
        ["--output-delimiter", "-x"],
        ["-O", "-x"],
        ["--output-delimiter", "-1"],
    ] {
        new_ucmd!()
            .args(&["-d,", "-f1,2"])
            .args(&args)
            .pipe_in("a,b\n")
            .succeeds()
            .stdout_only(format!("a{}b\n", args[1]));
    }
}

#[test]
fn test_complement() {
    for param in ["--complement", "--com"] {
        new_ucmd!()
            .args(&["-d_", param, "-f", "2"])
            .pipe_in("9_1\n8_2\n7_3")
            .succeeds()
            .stdout_only("9\n8\n7\n");
    }
}

#[test]
fn test_complement_of_everything_selects_nothing() {
    for locale in ["C", "en_US.UTF-8"] {
        for mode in ["-b", "-c"] {
            new_ucmd!()
                .env("LC_ALL", locale)
                .args(&["--complement", mode, "1-"])
                .pipe_in("çà\nab")
                .succeeds()
                .stdout_only("\n\n");
        }
    }
}

#[test]
fn test_zero_terminated() {
    new_ucmd!()
        .args(&["-d_", "-z", "-f", "1"])
        .pipe_in("9_1\n8_2\n\x007_3")
        .succeeds()
        .stdout_only("9\x007\0");
}

#[test]
fn test_only_delimited() {
    for param in ["-s", "--only-delimited", "--only-del"] {
        new_ucmd!()
            .args(&["-d_", param, "-f", "1"])
            .pipe_in("91\n82\n7_3")
            .succeeds()
            .stdout_only("7\n");
    }
}

#[test]
fn test_zero_terminated_only_delimited() {
    new_ucmd!()
        .args(&["-d_", "-z", "-s", "-f", "1"])
        .pipe_in("91\n\082\n7_3")
        .succeeds()
        .stdout_only("82\n7\0");
}

#[test]
fn test_suppresses_unterminated_segment() {
    new_ucmd!()
        .args(&["-z", "-d", "", "-s", "-f", "1"])
        .pipe_in("unterminated")
        .succeeds()
        .stdout_only_bytes("");

    new_ucmd!()
        .args(&["-z", "-d", "", "-s", "-f", "1"])
        .pipe_in("terminated\0unterminated")
        .succeeds()
        .stdout_only_bytes("terminated\0");
}

#[test]
fn test_is_a_directory() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.mkdir("some");

    ucmd.arg("-b1")
        .arg("some")
        .fails_with_code(1)
        .stderr_is("cut: some: Is a directory\n");
}

#[test]
fn test_no_such_file() {
    new_ucmd!()
        .arg("-b1")
        .arg("some")
        .fails_with_code(1)
        .stderr_is("cut: some: No such file or directory\n");
}

#[test]
fn test_equal_as_delimiter() {
    for arg in ["-d=", "--delimiter=="] {
        new_ucmd!()
            .args(&["-f2", arg])
            .pipe_in("--dir=./out/lib")
            .succeeds()
            .stdout_only("./out/lib\n");
    }
}

#[test]
fn test_equal_delimiter_file_operand_after_double_dash() {
    // After `--`, a file named `-d=` is an operand and must not be rewritten
    // to `--delimiter==`. #15806
    let (at, mut ucmd) = at_and_ucmd!();
    at.write("-d=", "a:b:c\n");
    at.write("--delimiter==", "x:y:z\n");
    ucmd.args(&["-d:", "-f2", "--", "-d="])
        .succeeds()
        .stdout_only("b\n");
}

#[test]
fn test_empty_string_as_delimiter() {
    new_ucmd!()
        .args(&["-f2", "--delimiter="])
        .pipe_in("a\0b\n")
        .succeeds()
        .stdout_only("b\n");
}

#[test]
fn test_single_quote_pair_as_delimiter_is_invalid() {
    for args in
        [&["-d", "''", "-f2"][..], &["--delimiter=''", "-f2"][..]]
    {
        new_ucmd!()
            .args(args)
            .ignore_stdin_write_error()
            .pipe_in("a''b\n")
            .fails()
            .stderr_contains(
                "cut: the delimiter must be a single character",
            )
            .no_stdout();
    }
}

#[test]
fn test_empty_string_as_delimiter_with_output_delimiter() {
    new_ucmd!()
        .args(&["-f", "1,2", "--delimiter=", "--output-delimiter=Z"])
        .pipe_in("ab\0cd\n")
        .succeeds()
        .stdout_only_bytes("abZcd\n");
}

#[test]
fn test_single_quote_pair_as_output_delimiter_is_literal() {
    new_ucmd!()
        .args(&["-f", "1,2", "-d:", "--output-delimiter=''"])
        .pipe_in("ab:cd\n")
        .succeeds()
        .stdout_only_bytes("ab''cd\n");
}

#[test]
fn test_newline_as_delimiter() {
    for (field, expected_output) in [("1", "a:1\n"), ("2", "b:\n")] {
        new_ucmd!()
            .args(&["-f", field, "-d", "\n"])
            .pipe_in("a:1\nb:")
            .succeeds()
            .stdout_only_bytes(expected_output);
    }
}

#[test]
fn test_newline_as_delimiter_with_output_delimiter() {
    new_ucmd!()
        .args(&["-f1-", "-d", "\n", "--output-delimiter=:"])
        .pipe_in("a\nb\n")
        .succeeds()
        .stdout_only_bytes("a:b\n");
}

#[test]
fn test_newline_as_delimiter_no_delimiter_suppressed() {
    for param in ["-s", "--only-delimited", "--only-del"] {
        new_ucmd!()
            .args(&["-d", "\n", param, "-f", "1"])
            .pipe_in("abc")
            .succeeds()
            .no_output();
    }
}

#[test]
fn test_newline_as_delimiter_found_not_suppressed() {
    // Has an internal \n delimiter, so -s shouldn't suppress it
    for param in ["-s", "--only-delimited", "--only-del"] {
        new_ucmd!()
            .args(&["-d", "\n", param, "-f", "1"])
            .pipe_in("abc\ndef\n")
            .succeeds()
            .stdout_only("abc\n");
    }
}

#[test]
fn test_newline_as_delimiter_multiple_fields() {
    // Check field selection when \n is the delimiter
    new_ucmd!()
        .args(&["-d", "\n", "-f", "2"])
        .pipe_in("abc\ndef\n")
        .succeeds()
        .stdout_only("def\n");
}

#[test]
fn test_newline_as_delimiter_double_newline() {
    // Field 2 is the empty space between newlines
    new_ucmd!()
        .args(&["-d", "\n", "-s", "-f", "2"])
        .pipe_in("abc\n\n")
        .succeeds()
        .stdout_only("\n");

    // Requesting both fields
    new_ucmd!()
        .args(&["-d", "\n", "-s", "-f", "1,2"])
        .pipe_in("abc\n\n")
        .succeeds()
        .stdout_only("abc\n\n");
}

#[test]
fn test_newline_as_delimiter_only_newlines() {
    // Extracting empty fields from a string of just newlines
    new_ucmd!()
        .args(&["-d", "\n", "-s", "-f", "1"])
        .pipe_in("\n\n")
        .succeeds()
        .stdout_only("\n");

    new_ucmd!()
        .args(&["-d", "\n", "-s", "-f", "2"])
        .pipe_in("\n\n")
        .succeeds()
        .stdout_only("\n");

    new_ucmd!()
        .args(&["-d", "\n", "-s", "-f", "1,2"])
        .pipe_in("\n\n")
        .succeeds()
        .stdout_only("\n\n");
}

#[test]
fn test_newline_as_delimiter_last_field_no_newline() {
    // The last chunk is Field 2 even without a final newline
    new_ucmd!()
        .args(&["-d", "\n", "-f", "2"])
        .pipe_in("abc\ndef")
        .succeeds()
        .stdout_only("def\n");
}

#[test]
fn test_newline_as_delimiter_complement() {
    // Select everything except the second line
    new_ucmd!()
        .args(&["-d", "\n", "-f", "2", "--complement"])
        .pipe_in("line1\nline2\nline3\n")
        .succeeds()
        .stdout_only("line1\nline3\n");
}

#[test]
fn test_newline_as_delimiter_out_of_bounds() {
    // GNU cut: print an empty string + terminator for missing fields
    new_ucmd!()
        .args(&["-d", "\n", "-f", "3"])
        .pipe_in("a\nb\n")
        .succeeds()
        .stdout_only("\n");

    // GNU cut avoids trailing delimiters for out-of-bounds fields when delimiter is \n
    new_ucmd!()
        .args(&["-d", "\n", "-f", "1,3"])
        .pipe_in("a\nb\n")
        .succeeds()
        .stdout_only("a\n");
}

#[test]
fn test_newline_as_delimiter_no_delimiter_prints_all() {
    // GNU cut: If no delimiter is found, the entire line (the whole file)
    // is printed regardless of the field requested, unless -s is used.
    new_ucmd!()
        .args(&["-d", "\n", "-f", "2"])
        .pipe_in("a")
        .succeeds()
        .stdout_only("a\n");
}

#[test]
fn test_newline_as_delimiter_empty_input() {
    new_ucmd!()
        .args(&["-d", "\n", "-f", "1"])
        .pipe_in("")
        .succeeds()
        .no_output();
}

#[test]
fn test_newline_as_delimiter_s_flag_no_newline_at_all() {
    new_ucmd!()
        .args(&["-d", "\n", "-s", "-f", "1"])
        .pipe_in("abc")
        .succeeds()
        .no_output();
}

#[test]
fn test_newline_as_delimiter_single_field_included() {
    for param in ["-s", "--only-delimited", "--only-del"] {
        new_ucmd!()
            .args(&["-d", "\n", param, "-f", "1"])
            .pipe_in("abc\n")
            .succeeds()
            .stdout_only("abc\n"); // GNU cut outputs the field + terminator
    }
}

#[test]
fn test_newline_as_delimiter_intervening_skipped_fields() {
    // Selecting non-adjacent lines (Fields 1 and 3)
    new_ucmd!()
        .args(&["-d", "\n", "-f", "1,3"])
        .pipe_in("line1\nline2\nline3\n")
        .succeeds()
        .stdout_only("line1\nline3\n");
}

#[test]
fn test_newline_as_delimiter_multibyte_normalization() {
    // Ensure multibyte records at EOF still get a normalized newline
    new_ucmd!()
        .args(&["-d", "\n", "-f", "2"])
        .pipe_in("\n😼")
        .succeeds()
        .stdout_only("😼\n");
}

#[test]
fn test_newline_as_delimiter_empty_first_record() {
    // Select Field 2 when Field 1 is empty
    new_ucmd!()
        .args(&["-d", "\n", "-f", "2"])
        .pipe_in("\nb")
        .succeeds()
        .stdout_only("b\n");
}

#[test]
fn test_newline_as_delimiter_overlapping_unordered_ranges() {
    // Request fields out of order and with overlapping ranges
    new_ucmd!()
        .args(&["-d", "\n", "-f", "2-3,1,2"])
        .pipe_in("a\nb\nc\n")
        .succeeds()
        .stdout_only("a\nb\nc\n");
}

#[test]
fn test_newline_as_delimiter_complement_last_record() {
    // Test --complement on the final record
    new_ucmd!()
        .args(&["-d", "\n", "-f", "1", "--complement"])
        .pipe_in("a\nb")
        .succeeds()
        .stdout_only("b\n");
}

#[test]
fn test_multiple_delimiters() {
    new_ucmd!()
        .args(&["-f2", "-d:", "-d="])
        .pipe_in("a:=b\n")
        .succeeds()
        .stdout_only("b\n");

    new_ucmd!()
        .args(&["-f2", "-d=", "-d:"])
        .pipe_in("a:=b\n")
        .succeeds()
        .stdout_only("=b\n");
}

#[test]
fn test_multiple_mode_args() {
    for args in [
        vec!["-b1", "-b2"],
        vec!["-c1", "-c2"],
        vec!["-f1", "-f2"],
        vec!["-b1", "-c2"],
        vec!["-b1", "-f2"],
        vec!["-c1", "-f2"],
        vec!["-b1", "-c2", "-f3"],
    ] {
        new_ucmd!()
            .args(&args)
            .fails()
            .stderr_contains("cut: only one list may be specified");
    }
}

#[test]
fn test_newline_preservation_with_f1_option() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.write("1", "a\nb");
    let expected = "a\nb\n";
    ucmd.args(&["-f1-", "1"])
        .succeeds()
        .stdout_is(expected);
}

#[test]
fn test_output_delimiter_with_character_ranges() {
    new_ucmd!()
        .args(&["-c2-3,4-", "--output-delim=:"])
        .pipe_in("abcdefg\n")
        .succeeds()
        .stdout_only("bc:defg\n");
}

#[test]
fn test_output_delimiter_with_adjacent_ranges() {
    new_ucmd!()
        .args(&["-b1-2,3-4", "--output-d=:"])
        .pipe_in("abcd\n")
        .succeeds()
        .stdout_only("ab:cd\n");
}

#[test]
fn test_output_delimiter_with_adjacent_field_ranges_unterminated_line()
{
    // The last field belongs to the second range; once the line has run out of
    // fields it must not be written again for the ranges that follow.
    new_ucmd!()
        .args(&["-f1-2,3", "--output-delimiter=:"])
        .pipe_in("a\tb")
        .succeeds()
        .stdout_only("a:b\n");
    new_ucmd!()
        .args(&["-d,", "-f2-3,4-", "--output-delimiter=:"])
        .pipe_in("a,b,c")
        .succeeds()
        .stdout_only("b:c\n");
    // Terminated lines were already right, including before an unterminated one.
    new_ucmd!()
        .args(&["-f1-2,3", "--output-delimiter=:"])
        .pipe_in("a\tb\na\tb")
        .succeeds()
        .stdout_only("a:b\na:b\n");
    new_ucmd!()
        .args(&["-z", "-d,", "-f1-2,3", "-O:"])
        .pipe_in(&b"a,b"[..])
        .succeeds()
        .stdout_only_bytes(&b"a:b\0"[..]);
}

#[test]
fn test_whitespace_delimited_adjacent_field_ranges_unterminated_line()
{
    // These modes share the field writer and have a default output delimiter,
    // so they hit the same case without --output-delimiter.
    new_ucmd!()
        .args(&["-F", "1-2,3"])
        .pipe_in("a b")
        .succeeds()
        .stdout_only("a b\n");
    // A trimmed line has lost its terminator by the time it is split, so even a
    // terminated input line takes the unterminated path.
    new_ucmd!()
        .args(&["--whitespace-delimited=trimmed", "-f1-2,3"])
        .pipe_in(" a b \n")
        .succeeds()
        .stdout_only("a\tb\n");
}

#[test]
fn test_fields_merged() {
    // -F: merge adjacent delimiters, default delimiter whitespace, output a space.
    new_ucmd!()
        .args(&["-F", "1,3"])
        .pipe_in("one\ttwo   three\n")
        .succeeds()
        .stdout_only("one three\n");
    new_ucmd!()
        .args(&["-F", "1,3", "-O", "+"])
        .pipe_in("one\ttwo   three\n")
        .succeeds()
        .stdout_only("one+three\n");
    // -F with an explicit delimiter still uses a space as the output delimiter.
    new_ucmd!()
        .args(&["-F", "2,4", "-d", ";"])
        .pipe_in("p;q;r;s\n")
        .succeeds()
        .stdout_only("q s\n");
}

#[test]
fn test_fields_merged_conflicts_with_fields() {
    new_ucmd!()
        .args(&["-f", "3", "-F", "5"])
        .fails_with_code(1)
        .stderr_contains("cut: only one list may be specified");
}

#[test]
fn test_whitespace_delimited_long_and_trimmed() {
    // Long form behaves like -w (leading blanks make an empty first field).
    new_ucmd!()
        .args(&["--whitespace-delimited", "-f1,2"])
        .pipe_in("   alpha beta\n")
        .succeeds()
        .stdout_only("\talpha\n");
    // =trimmed (or it's shortcuts) strips leading/trailing blanks before splitting.
    for trimmed in ["trimmed", "tri", ""] {
        new_ucmd!()
            .arg(format!("--whitespace-delimited={trimmed}"))
            .arg("-f1,2")
            .pipe_in("  hello world  \n")
            .succeeds()
            .stdout_only("hello\tworld\n");
    }
    // With -s a single (undelimited) field is suppressed.
    new_ucmd!()
        .args(&["-s", "--whitespace-delimited=trimmed", "-f1"])
        .pipe_in("   solo   \n")
        .succeeds()
        .stdout_only("");
    // Without -s an undelimited line is printed whole, whatever field is asked
    // for, while a blank-only line collapses to an empty one.
    new_ucmd!()
        .args(&["--whitespace-delimited=trimmed", "-f4"])
        .pipe_in("  loner\n\t\n one two\n")
        .succeeds()
        .stdout_only("loner\n\n\n");
    // Only `trimmed` is a valid value.
    new_ucmd!()
        .args(&["--whitespace-delimited=middle", "-f1"])
        .fails_with_code(1);
}

#[test]
fn test_whitespace_delimited_trimmed_zero_terminated() {
    // The record terminator must not count as a non-blank when trimming, or the
    // trailing blanks of a record would survive and add a phantom field. NUL is
    // the interesting case: unlike `\n` it is not whitespace to begin with.
    new_ucmd!()
        .args(&["-z", "--whitespace-delimited=trimmed", "-f2"])
        .pipe_in(&b"  red  blue  \0 green  pink \0"[..])
        .succeeds()
        .stdout_only_bytes(&b"blue\0pink\0"[..]);
    // Asking past the last field yields an empty record, not the stray blanks.
    new_ucmd!()
        .args(&["-z", "--whitespace-delimited=trimmed", "-f3"])
        .pipe_in(&b"  red  blue  \0"[..])
        .succeeds()
        .stdout_only_bytes(&b"\0"[..]);
    // A blank-only record has no delimiter left after trimming, so -s drops it.
    new_ucmd!()
        .args(&["-z", "-s", "--whitespace-delimited=trimmed", "-f1"])
        .pipe_in(&b"\t \0 amber violet \0"[..])
        .succeeds()
        .stdout_only_bytes(&b"amber\0"[..]);
}

#[test]
fn test_unset_locale_is_byte_oriented() {
    // With no locale set the POSIX default is C, so characters are bytes.
    // "ж" is d0 b6, and -c3 must take just the b6.
    new_ucmd!()
        .env("LC_ALL", "")
        .args(&["-c3"])
        .pipe_in(&b"p\xd0\xb6t\n"[..])
        .succeeds()
        .stdout_only_bytes(b"\xb6\n");
}

#[test]
fn test_newline_delim_suppress_missing_field() {
    // -s with the newline as delimiter must not emit a spurious blank line.
    new_ucmd!()
        .args(&["-s", "-d", "\n", "-f3"])
        .pipe_in("solo\n")
        .succeeds()
        .stdout_only("");
}

#[test]
fn test_delimiter_multibyte_rejected_in_c_locale() {
    // In the C locale a valid UTF-8 multibyte sequence is several characters.
    // The delimiter is passed as ordinary text so this also runs on Windows.
    new_ucmd!()
        .env("LC_ALL", "C")
        .args(&["-d", "\u{20ac}", "-f1"])
        .fails_with_code(1)
        .stderr_contains(
            "cut: the delimiter must be a single character",
        );
}

#[test]
fn test_emoji_delim() {
    // A multibyte delimiter is only a single character in a UTF-8 locale.
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-d🗿", "-f1"])
        .pipe_in("💐🗿🌹\n")
        .succeeds()
        .stdout_only("💐\n");
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-d🗿", "-f2"])
        .pipe_in("💐🗿🌹\n")
        .succeeds()
        .stdout_only("🌹\n");
}

// We exercise the GB18030 path with two real two-byte characters that are not
// valid UTF-8: 啊 (0xB0 0xA1) and 中 (0xD6 0xD0). The active encoding comes
// straight from `LC_ALL`, so the host does not need the locale installed.
// `-c` also operates on whole characters in a UTF-8 locale. The harness runs
// under `LC_ALL=C`, so the locale is forced here. "naïve" is n a ï(2 bytes) v e.
// Lines with no byte above 0x7F take a byte-wise shortcut in a multi-byte
// locale; mixing them with multi-byte ones checks both paths agree on offsets.
#[test]
fn test_locale_override_uses_last_value() {
    for (locale, expected) in [("C", "é\n"), ("C.UTF-8", "éZ\n")] {
        new_ucmd!()
            .env("LC_ALL", "C.UTF-8")
            .env("LC_ALL", "C")
            .env("LC_ALL", locale)
            .args(&["-c", "1-2"])
            .pipe_in("éZ\n")
            .succeeds()
            .stdout_only(expected);
    }
}

#[test]
fn test_selection_across_input_chunks() {
    let input = "a".repeat(8191) + "éZ\n" + &"b".repeat(9000);
    new_ucmd!()
        .env("LC_ALL", "C.UTF-8")
        .args(&["-c", "8192-8193"])
        .pipe_in(input.as_str())
        .succeeds()
        .stdout_only("éZ\nbb\n");
    new_ucmd!()
        .args(&["-b", "8191-8194", "--output-delimiter=:"])
        .pipe_in(input.as_str())
        .succeeds()
        .stdout_only("aéZ\nbbbb\n");
    new_ucmd!()
        .args(&["-b", "8191,8193-8194", "--output-delimiter=:"])
        .pipe_in("x".repeat(9000))
        .succeeds()
        .stdout_only("x:xx\n");
}

#[test]
fn test_long_fields_across_input_chunks() {
    let long = "x".repeat(20000);
    let input =
        format!("{long}\t\t{long}\tlast\nplain\n{long}\tend");
    for suppress in [false, true] {
        for (selection, expected) in [
            (
                "1,3",
                format!(
                    "{long}:{long}\n{}{long}\n",
                    if suppress { "" } else { "plain\n" }
                ),
            ),
            (
                "2,4",
                format!(
                    ":last\n{}end\n",
                    if suppress { "" } else { "plain\n" }
                ),
            ),
        ] {
            let mut cmd = new_ucmd!();
            cmd.args(&["-f", selection, "--output-delimiter=:"]);
            if suppress {
                cmd.arg("-s");
            }
            cmd.pipe_in(input.as_str())
               .succeeds()
               .stdout_only(&expected);
        }
    }
}
