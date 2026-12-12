// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore (words) ints (linux) NOFILE dfgi abmon avril naab Xena

#![allow(clippy::cast_possible_wrap)]

use rstest::rstest;
use std::env;
use std::fmt::Write as FmtWrite;

use std::time::Duration;

use uutests::at_and_ucmd;
use uutests::new_ucmd;
use uutests::util::TestScenario;

fn test_helper(
    file_name: &str,
    possible_args: &[&str],
) {
    for args in possible_args {
        new_ucmd!()
            .arg(format!("{file_name}.txt"))
            .args(
                &args
                    .split_whitespace()
                    .collect::<Vec<&str>>(),
            )
            .succeeds()
            .stdout_is_fixture(format!("{file_name}.expected"));

        new_ucmd!()
            .arg(format!("{file_name}.txt"))
            .arg("--debug")
            .args(
                &args
                    .split_whitespace()
                    .collect::<Vec<&str>>(),
            )
            .succeeds()
            .stdout_is_fixture(format!(
                "{file_name}.expected.debug"
            ));
    }
}

#[test]
fn test_buffer_sizes() {
    // TODO Percentage sizes are not yet supported beyond Linux.
    let buffer_sizes = ["0", "50K", "50k", "1M", "100M"];
    for buffer_size in &buffer_sizes {
        new_ucmd!()
            .arg("-n")
            .arg("-S")
            .arg(buffer_size)
            .arg("ext_sort.txt")
            .succeeds()
            .stdout_is_fixture("ext_sort.expected");
    }

    // The WASI guest is always 32-bit, so these values overflow there.
    #[cfg(not(target_pointer_width = "32"))]
    {
        let buffer_sizes = ["1000G", "10T"];
        for buffer_size in &buffer_sizes {
            new_ucmd!()
                .arg("-n")
                .arg("-S")
                .arg(buffer_size)
                .arg("ext_sort.txt")
                .succeeds()
                .stdout_is_fixture("ext_sort.expected");
        }
    }
}

#[test]
fn test_buffer_size_limits_both_chunks() {
    let line = format!("{}\n", "b".repeat(1022));
    let input = line.repeat(1200);

    for args in [vec![], vec!["-k1,1"]] {
        new_ucmd!()
            .args(&["-u", "-T", "missing-directory"])
            .args(&args)
            .pipe_in(input.as_bytes())
            .succeeds()
            .stdout_only(&line);

        // The input fits in two buffers of 768 KiB each, but exceeds the
        // requested total. Spilling must fail when no temp directory exists.
        new_ucmd!()
            .args(&["-u", "-T", "missing-directory", "-S", "768K"])
            .args(&args)
            .pipe_in(input.as_bytes())
            .ignore_stdin_write_error()
            .fails_with_code(2)
            .no_stdout()
            .stderr_contains("cannot create temporary file");
    }
}

#[test]
fn test_buffer_size_trailing_whitespace_is_rejected() {
    for size in [" 1 ", "1 ", "1M ", "50% "] {
        new_ucmd!()
            .arg(format!("--buffer-size={size}"))
            .fails_with_code(2)
            .stderr_only(format!(
                "sort: invalid suffix in --buffer-size argument '{size}'\n"
            ));
    }

    // Leading whitespace is still skipped.
    for size in [" 1M", "\t1M"] {
        new_ucmd!()
            .arg(format!("--buffer-size={size}"))
            .pipe_in("b\na\n")
            .succeeds()
            .stdout_only("a\nb\n");
    }
}

#[rstest]
#[case::plain("--buffer-size=+5")]
#[case::unit("-S+1M")]
#[case::abbreviated("--buf=+5b")]
#[case::leading_blank("--buffer-size= +5K")]
fn test_buffer_size_leading_plus(#[case] arg: &str) {
    new_ucmd!()
        .arg(arg)
        .pipe_in("b\na\n")
        .succeeds()
        .stdout_only("a\nb\n");
}

#[test]
fn test_invalid_buffer_size() {
    new_ucmd!()
        .arg("-S")
        .arg("asd")
        .fails_with_code(2)
        .stderr_only("sort: invalid --buffer-size argument 'asd'\n");

    new_ucmd!()
        .arg("--buffer-size=+K")
        .fails_with_code(2)
        .stderr_only("sort: invalid --buffer-size argument '+K'\n");

    new_ucmd!()
        .arg("--buffer-size=++5")
        .fails_with_code(2)
        .stderr_only("sort: invalid --buffer-size argument '++5'\n");

    new_ucmd!()
        .arg("-S")
        .arg("100f")
        .fails_with_code(2)
        .stderr_only("sort: invalid suffix in --buffer-size argument '100f'\n");

    // TODO Percentage sizes are not yet supported beyond Linux.
    // A percentage can fit in a u128 while its product with the total
    // physical memory does not; the parser must report it as too large
    // rather than panicking or silently wrapping.
    new_ucmd!()
        .arg("-n")
        .arg("-S")
        .arg("1Y")
        .arg("ext_sort.txt")
        .fails_with_code(2)
        .stderr_only(
            "sort: --buffer-size argument '1Y' too large\n",
        );

    #[cfg(target_pointer_width = "32")]
    {
        let buffer_sizes = ["1000G", "10T"];
        for buffer_size in &buffer_sizes {
            new_ucmd!()
                .arg("-n")
                .arg("-S")
                .arg(buffer_size)
                .arg("ext_sort.txt")
                .fails_with_code(2)
                .stderr_only(format!(
                    "sort: --buffer-size argument '{buffer_size}' too large\n"
                ));
        }
    }
}

#[test]
fn test_legacy_plus_minus_accepts_when_modern_posix2() {
    let size_max = usize::MAX;
    let (at, mut ucmd) = at_and_ucmd!();
    at.write("input.txt", "aa\nbb\n");

    ucmd.env("_POSIX2_VERSION", "200809")
        .arg(format!("+0.{size_max}R"))
        .arg("input.txt")
        .succeeds()
        .stdout_is("aa\nbb\n");
}

#[test]
fn test_legacy_plus_minus_accepts_with_size_max() {
    let size_max = usize::MAX;
    let (at, mut ucmd) = at_and_ucmd!();
    at.write("input.txt", "aa\nbb\n");

    ucmd.env("_POSIX2_VERSION", "200809")
        .arg("+1")
        .arg(format!("-1.{size_max}R"))
        .arg("input.txt")
        .succeeds()
        .stdout_is("aa\nbb\n");
}

#[test]
fn test_ext_sort_stable() {
    new_ucmd!()
        .arg("-n")
        .arg("--stable")
        .arg("-S")
        .arg("0M")
        .arg("ext_stable.txt")
        .succeeds()
        .stdout_only_fixture("ext_stable.expected");
}

#[test]
fn test_ext_sort_zero_terminated() {
    new_ucmd!()
        .arg("-z")
        .arg("-S")
        .arg("10K")
        .arg("zero-terminated.txt")
        .succeeds()
        .stdout_is_fixture("zero-terminated.expected");
}

#[rstest]
#[case::months_whitespace("months-whitespace", &["-M", "--month-sort", "--sort=month", "--sort=mont", "--sort=m"]
)]
#[case::version_empty_lines("version-empty-lines", &["-V", "--version-sort"]
)]
#[case::multiple_decimals_numeric("multiple_decimals_numeric", &["-n", "--numeric-sort", "--sort=numeric", "--sort=n"]
)]
#[case::multiple_groupings_numeric("multiple_groupings_numeric", &["-n", "--numeric-sort", "--sort=numeric", "--sort=n"]
)]
#[case::numeric_with_trailing_invalid_chars("numeric_trailing_chars", &["-n", "--numeric-sort", "--sort=numeric"]
)]
#[case::numeric_floats_and_ints("numeric_floats_and_ints", &["-n", "--numeric-sort", "--sort=numeric"]
)]
#[case::numeric_floats("numeric_floats", &["-n", "--numeric-sort", "--sort=numeric"]
)]
#[case::numeric_floats_with_nan("numeric_floats_with_nan", &["-n", "--numeric-sort", "--sort=numeric"]
)]
#[case::numeric_unfixed_floats("numeric_unfixed_floats", &["-n", "--numeric-sort", "--sort=numeric"]
)]
#[case::numeric_fixed_floats("numeric_fixed_floats", &["-n", "--numeric-sort", "--sort=numeric"]
)]
#[case::numeric_unsorted_ints("numeric_unsorted_ints", &["-n", "--numeric-sort", "--sort=numeric"]
)]
#[case::human_block_sizes("human_block_sizes", &["-h", "--human-numeric-sort", "--sort=human-numeric"]
)]
#[case::month_default("month_default", &["-M", "--month-sort", "--sort=month"]
)]
#[case::month_stable("month_stable", &["-Ms"])]
#[case::default_unsorted_ints("default_unsorted_ints", &[""])]
#[case::numeric_unique_ints("numeric_unsorted_ints_unique", &["-nu"])]
#[case::version("version", &["-V"])]
#[case::ignore_case("ignore_case", &["-f"])]
#[case::dictionary_order("dictionary_order", &["-d"])]
#[case::exponents_general("exponents_general", &["-g"])]
#[case::exponents_positive_numeric("exponents-positive-numeric", &["-n", "--numeric-sort", "--sort=numeric"]
)]
#[case::months_dedup("months-dedup", &["-Mu"])]
#[case::mixed_floats_ints_chars_numeric("mixed_floats_ints_chars_numeric", &["-n", "--numeric-sort", "--sort=numeric"]
)]
#[case::mixed_floats_ints_chars_numeric_unique("mixed_floats_ints_chars_numeric_unique", &["-nu"]
)]
#[case::words_unique("words_unique", &["-u"])]
#[case::numeric_unique("numeric_unique", &["-nu"])]
#[case::mixed_floats_ints_chars_numeric_unique_reverse("mixed_floats_ints_chars_numeric_unique_reverse", &["-nur"]
)]
#[case::mixed_floats_ints_chars_numeric_stable("mixed_floats_ints_chars_numeric_stable", &["-ns"]
)]
#[case::numeric_floats_with_nan2("numeric-floats-with-nan2", &["-n", "--numeric-sort", "--sort=numeric"]
)]
#[case::keys_open_ended("keys_open_ended", &["-k 2.3"])]
#[case::keys_closed_range("keys_closed_range", &["-k 2.2,2.2"])]
#[case::keys_multiple_ranges("keys_multiple_ranges", &["-k 2,2 -k 3,3"]
)]
#[case::keys_no_field_match("keys_no_field_match", &["-k 4,4"])]
#[case::keys_no_char_match("keys_no_char_match", &["-k 1.2"])]
#[case::keys_custom_separator("keys_custom_separator", &["-k 2.2,2.2 -t x"]
)]
#[case::keys_blanks_with_char_idx("keys_blanks", &["-k 1.2b"])]
#[case::keys_ignore_flag("keys_ignore_flag", &["-k 1n -b"])]
#[case::zero_terminated("zero-terminated", &["-z"])]
#[case::blanks("blanks", &["-b", "--ignore-leading-blanks"])]
fn test_sort_fixtures(
    #[case] fixture_stem: &str,
    #[case] possible_args: &[&str],
) {
    test_helper(fixture_stem, possible_args);
}

#[test]
fn test_parallel_invalid() {
    for (value, stderr) in [
        ("", "sort: invalid --parallel argument ''\n"),
        ("0", "sort: number in parallel must be nonzero\n"),
        ("NaN", "sort: invalid --parallel argument 'NaN'\n"),
        ("-1", "sort: invalid --parallel argument '-1'\n"),
        ("1x", "sort: invalid suffix in --parallel argument '1x'\n"),
        (
            "99999999999999999999",
            "sort: --parallel argument '99999999999999999999' too large\n",
        ),
    ] {
        // No input: sort exits before reading it, and writing to it would fail.
        new_ucmd!()
            .arg(format!("--parallel={value}"))
            .fails_with_code(2)
            .stderr_only(stderr);
        // the value as a separate argument, which is how GNU's sort.pl passes it
        new_ucmd!()
            .args(&["--parallel", value])
            .fails_with_code(2)
            .stderr_only(stderr);
    }
    new_ucmd!()
        .arg("--parallel=+2")
        .pipe_in("b\na\n")
        .succeeds()
        .stdout_only("a\nb\n");
}

#[test]
fn test_version_sort_unstable() {
    new_ucmd!()
        .arg("--sort=version")
        .pipe_in("0.1\n0.02\n0.2\n0.002\n0.3\n")
        .succeeds()
        .stdout_is("0.1\n0.002\n0.02\n0.2\n0.3\n");
    new_ucmd!()
        .arg("--sort=versio") // spell-checker:disable-line
        .pipe_in("0.1\n0.02\n0.2\n0.002\n0.3\n")
        .succeeds()
        .stdout_is("0.1\n0.002\n0.02\n0.2\n0.3\n");
    new_ucmd!()
        .arg("--sort=v")
        .pipe_in("0.1\n0.02\n0.2\n0.002\n0.3\n")
        .succeeds()
        .stdout_is("0.1\n0.002\n0.02\n0.2\n0.3\n");
}

#[test]
fn test_version_sort_unique_keeps_different_endings() {
    new_ucmd!()
        .args(&["-V", "-u"])
        .pipe_in("tool-1.00.txt\ntool-1.0.exe\n")
        .succeeds()
        .stdout_is("tool-1.0.exe\ntool-1.00.txt\n");
}

#[test]
fn test_version_sort_stable() {
    new_ucmd!()
        .arg("--stable")
        .arg("--sort=version")
        .pipe_in("0.1\n0.02\n0.2\n0.002\n0.3\n")
        .succeeds()
        .stdout_is("0.1\n0.02\n0.2\n0.002\n0.3\n");
}

#[test]
fn test_ignore_case_orders_punctuation_after_letters() {
    new_ucmd!()
        .arg("-f")
        .pipe_in("A\na\n_\n")
        .succeeds()
        .stdout_is("A\na\n_\n");
}

#[test]
fn test_ignore_case_unique_orders_punctuation_after_letters() {
    new_ucmd!()
        .arg("-fu")
        .pipe_in("a\n_\n")
        .succeeds()
        .stdout_is("a\n_\n");
}

#[test]
fn test_human_numeric_whitespace() {
    test_helper(
        "human-numeric-whitespace",
        &[
            "-h",
            "--human-numeric-sort",
            "--sort=human-numeric",
            "--sort=human-numeri", // spell-checker:disable-line
            "--sort=human",
            "--sort=h",
        ],
    );
}

// This tests where serde often fails when reading back JSON
// if it finds a null value
#[test]
fn test_ext_sort_as64_bailout() {
    new_ucmd!()
        .arg("-g")
        .arg("-S 5K")
        .arg("multiple_decimals_general.txt")
        .succeeds()
        .stdout_is_fixture("multiple_decimals_general.expected");
}

#[test]
fn test_multiple_decimals_general() {
    test_helper(
        "multiple_decimals_general",
        &[
            "-g",
            "--general-numeric-sort",
            "--sort=general-numeric",
            "--sort=general-numeri", // spell-checker:disable-line
            "--sort=general",
            "--sort=g",
        ],
    );
}

#[test]
fn test_numeric_sort_rejects_leading_plus_sign() {
    // GNU sort -n does not treat '+' as a number sign; lines sort lexicographically.
    new_ucmd!()
        .arg("-n")
        .pipe_in("+1\n+10\n+2\n")
        .succeeds()
        .stdout_is("+1\n+10\n+2\n");
}

#[test]
fn test_numeric_sort_uses_the_key_not_the_whole_line() {
    // `-n` compares a number parsed from the line as a whole, which only
    // stands for the key when the key is the whole line.

    // Character offset: the key is "9" and "1", so 21 comes first. Comparing
    // the lines instead puts 19 first.
    new_ucmd!()
        .args(&["-n", "-k1.2"])
        .pipe_in("19\n21\n")
        .succeeds()
        .stdout_is("21\n19\n");

    // Field: with '.' as the separator the key is "9" and "1" again, while
    // both lines parse as numbers on their own.
    new_ucmd!()
        .args(&["-n", "-t.", "-k2"])
        .pipe_in("1.9\n2.1\n")
        .succeeds()
        .stdout_is("2.1\n1.9\n");

    // A key that reverses on its own: the shortcut only knows the global
    // ordering, so it has to go the long way.
    new_ucmd!()
        .args(&["-n", "-k1r"])
        .pipe_in("19\n21\n3\n")
        .succeeds()
        .stdout_is("3\n21\n19\n");

    // Equal keys fall back to comparing the lines byte by byte, not
    // numerically.
    new_ucmd!()
        .args(&["-n", "-k1.2"])
        .pipe_in("1\n10\n2\n20\n3\n")
        .succeeds()
        .stdout_is("1\n10\n2\n20\n3\n");

    // The whole-line cases keep working.
    new_ucmd!()
        .arg("-n")
        .pipe_in("19\n21\n3\n")
        .succeeds()
        .stdout_is("3\n19\n21\n");
    new_ucmd!()
        .args(&["-n", "-k1"])
        .pipe_in("19\n21\n3\n")
        .succeeds()
        .stdout_is("3\n19\n21\n");
}

#[test]
fn test_check_zero_terminated_failure() {
    new_ucmd!()
        .arg("-z")
        .arg("-c")
        .arg("zero-terminated.txt")
        .fails()
        .stderr_only("sort: zero-terminated.txt:2: disorder: ../../fixtures/du\n");
}

#[test]
fn test_check_zero_terminated_success() {
    new_ucmd!()
        .arg("-z")
        .arg("-c")
        .arg("zero-terminated.expected")
        .succeeds();
}

#[test]
fn test_random_shuffle_len() {
    // check whether output is the same length as the input
    const FILE: &str = "default_unsorted_ints.expected";
    let (at, _ucmd) = at_and_ucmd!();
    let result = new_ucmd!()
        .arg("-R")
        .arg(FILE)
        .succeeds()
        .stdout_move_str();
    let expected = at.read(FILE);

    assert_ne!(result, expected);
    assert_eq!(result.len(), expected.len());
}

#[test]
fn test_random_shuffle_contains_all_lines() {
    // check whether lines of input are all in output
    const FILE: &str = "default_unsorted_ints.expected";
    let (at, _ucmd) = at_and_ucmd!();
    let result = new_ucmd!()
        .arg("-R")
        .arg(FILE)
        .succeeds()
        .stdout_move_str();
    let expected = at.read(FILE);
    let result_sorted = new_ucmd!()
        .pipe_in(result.clone())
        .succeeds()
        .stdout_move_str();

    assert_ne!(result, expected);
    assert_eq!(result_sorted, expected);
}

#[test]
fn test_random_shuffle_two_runs_not_the_same() {
    for arg in ["-R", "-k1,1R"] {
        // check to verify that two random shuffles are not equal; this has the
        // potential to fail in the very unlikely event that the random order is the same
        // as the starting order, or if both random sorts end up having the same order.
        const FILE: &str = "default_unsorted_ints.expected";
        let (at, _ucmd) = at_and_ucmd!();
        let result = new_ucmd!()
            .arg(arg)
            .arg(FILE)
            .succeeds()
            .stdout_move_str();
        let expected = at.read(FILE);
        let unexpected = new_ucmd!()
            .arg(arg)
            .arg(FILE)
            .succeeds()
            .stdout_move_str();

        assert_ne!(result, expected);
        assert_ne!(result, unexpected);
    }
}

#[test]
fn test_random_source_shorter_than_the_salt() {
    // GNU wants 128 bits out of the source and reports end of file below that,
    // instead of shuffling with whatever it could read.
    for len in [0, 1, 15] {
        let (at, mut ucmd) = at_and_ucmd!();
        at.write_bytes("source", &vec![b'x'; len]);
        at.write("input", "b\na\nc\n");

        ucmd.args(&["-R", "--random-source=source", "input"])
            .fails_with_code(2)
            .no_stdout()
            .stderr_is("sort: 'source': end of file\n");
    }
}

#[test]
fn test_random_source_of_exactly_the_salt_length() {
    use uutests::util_name;

    let ts = TestScenario::new(util_name!());
    ts.fixtures
      .write_bytes("source", &[b'x'; 16]);
    ts.fixtures.write("input", "b\na\nc\n");

    let first = ts
        .ucmd()
        .args(&["-R", "--random-source=source", "input"])
        .succeeds()
        .stdout_move_str();
    let second = ts
        .ucmd()
        .args(&["-R", "--random-source=source", "input"])
        .succeeds()
        .stdout_move_str();

    assert_eq!(first, second);
    assert_eq!(first.lines().count(), 3);
}

#[test]
fn test_random_source_reads_only_the_salt_length() {
    use uutests::util_name;

    let ts = TestScenario::new(util_name!());
    // GNU sort consumes exactly 16 bytes (the salt length) from the random source.
    // Extra bytes must be ignored, meaning a 16-byte source and a longer source starting
    // with the same 16 bytes must produce the exact same sort order.
    let seed16 = [b'x'; 16];
    let mut seed_longer = Vec::from(seed16);
    seed_longer.extend_from_slice(&[b'y'; 1024]);

    ts.fixtures
      .write_bytes("source_16", &seed16);
    ts.fixtures
      .write_bytes("source_longer", &seed_longer);
    ts.fixtures.write(
        "input",
        "apple\nbanana\ncherry\ndate\nelderberry\nfig\ngrape\nhoneydew\n",
    );

    let from_16 = ts
        .ucmd()
        .args(&["-R", "--random-source=source_16", "input"])
        .succeeds()
        .stdout_move_str();

    let from_longer = ts
        .ucmd()
        .args(&["-R", "--random-source=source_longer", "input"])
        .succeeds()
        .stdout_move_str();

    assert_eq!(from_16, from_longer);
}

#[test]
fn test_random_source_is_not_read_without_random_sort() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.write_bytes("source", b"");
    at.write("input", "b\na\nc\n");

    ucmd.args(&["--random-source=source", "input"])
        .succeeds()
        .stdout_is("a\nb\nc\n");
}

#[test]
fn test_random_ignore_case() {
    use uutests::util_name;

    let input = "ABC\nABc\nAbC\nAbc\naBC\naBc\nabC\nabc\n";
    new_ucmd!()
        .args(&["-fR"])
        .pipe_in(input)
        .succeeds()
        .stdout_is(input);

    // Keys equal under -f must also hash equal, or a second key can split
    // them and -u keeps both.
    let ts = TestScenario::new(util_name!());
    ts.fixtures
      .write_bytes("source", &[0; 16]);
    ts.ucmd()
      .args(&["-Rfu", "-k1,1", "--random-source=source"])
      .pipe_in("Alice ticket-1\nalice ticket-2\nXena ticket-3\n")
      .succeeds()
      .stdout_str_check(|out| out.lines().count() == 2);
}

#[test]
fn test_random_dictionary_order_unique() {
    use uutests::util_name;

    let ts = TestScenario::new(util_name!());
    ts.fixtures
      .write_bytes("source", &[0; 16]);
    ts.ucmd()
      .args(&["-Rdu", "--random-source=source"])
      .pipe_in("Alice\nalice\nXena\n a\na\nb.\nb\n")
      .succeeds()
      .stdout_str_check(|out| out.lines().count() == 6);
}

#[test]
fn test_random_unique_keys_of_different_lengths() {
    use uutests::util_name;

    // Keys that only differ in length must not hash equal, or -u drops one.
    // The noise byte is one each option ignores.
    let ts = TestScenario::new(util_name!());
    ts.fixtures
      .write_bytes("source", &[0; 16]);
    let keys = ["a", "aa", "aaa", "aaaa", "ab", "abb", "XZ", "XZZ"];
    for (option, noise) in
        [("-Rfu", ""), ("-Rdu", "."), ("-Riu", "\x01")]
    {
        let input = keys.join(&format!("{noise}\n")) + noise + "\n";
        ts.ucmd()
          .args(&[option, "--random-source=source"])
          .pipe_in(input)
          .succeeds()
          .stdout_str_check(|out| {
              out.lines().count() == keys.len()
          });
    }
}

#[test]
fn test_dictionary_order2() {
    new_ucmd!()
        .pipe_in("a👦🏻aa\tb\naaaa\tb") // spell-checker:disable-line
        .arg("-d")
        .succeeds()
        .stdout_only("a👦🏻aa\tb\naaaa\tb\n"); // spell-checker:disable-line
}

#[test]
fn test_non_printing_chars() {
    new_ucmd!()
        .pipe_in("a👦🏻aa\naaaa") // spell-checker:disable-line
        .arg("-i")
        .succeeds()
        .stdout_only("a👦🏻aa\naaaa\n"); // spell-checker:disable-line
}

#[test]
fn test_dictionary_order_overrides_non_printing() {
    // -i has no effect with -d, so the tab is kept as a blank
    for args in [
        &["-d", "-i"][..],
        &["-i", "-d"],
        &["-di"],
        &["-id"],
        &["-di", "-k1"],
    ] {
        new_ucmd!()
            .args(args)
            .pipe_in("\tK\n7\n")
            .succeeds()
            .stdout_only("\tK\n7\n");
    }
}

#[test]
fn test_exponents_positive_general() {
    new_ucmd!()
        .pipe_in("1\n2e3\n1e-5")
        .arg("-g")
        .succeeds()
        .stdout_only("1e-5\n1\n2e3\n");
}

#[test]
fn test_numeric_floats_and_ints2() {
    for numeric_sort_param in ["-n", "--numeric-sort"] {
        let input = "1.444\n8.013\n1\n-8\n1.04\n-1";
        new_ucmd!()
            .arg(numeric_sort_param)
            .pipe_in(input)
            .succeeds()
            .stdout_only("-8\n-1\n1\n1.04\n1.444\n8.013\n");
    }
}

#[test]
fn test_numeric_floats2() {
    for numeric_sort_param in ["-n", "--numeric-sort"] {
        let input =
            "1.444\n8.013\n1.58590\n-8.90880\n1.040000000\n-.05";
        new_ucmd!()
            .arg(numeric_sort_param)
            .pipe_in(input)
            .succeeds()
            .stdout_only("-8.90880\n-.05\n1.040000000\n1.444\n1.58590\n8.013\n");
    }
}

#[test]
fn test_human_block_sizes2() {
    for human_numeric_sort_param in
        ["-h", "--human-numeric-sort", "--sort=human-numeric"]
    {
        let input = "8981K\n909991M\n-8T\n21G\n0.8M";
        new_ucmd!()
            .arg(human_numeric_sort_param)
            .pipe_in(input)
            .succeeds()
            .stdout_only("-8T\n8981K\n0.8M\n909991M\n21G\n");
    }
}

#[test]
fn test_human_numeric_ignore_case() {
    // With -f, lowercase units other than k are read as the uppercase ones
    for args in [&["-h", "-f"][..], &["-hf"], &["-k1,1hf"]] {
        new_ucmd!()
            .args(args)
            .pipe_in("2m\n1e\n3g\n1K\n-1m\n")
            .succeeds()
            .stdout_only("-1m\n1K\n2m\n3g\n1e\n");
    }
    // Without -f (a key with its own options does not inherit the global
    // one) they are not units
    for args in [&["-h"][..], &["-f", "-k1h"]] {
        new_ucmd!()
            .args(args)
            .pipe_in("2m\n1e\n3g\n1K\n-1m\n")
            .succeeds()
            .stdout_only("-1m\n1e\n2m\n3g\n1K\n");
    }
}

#[test]
fn test_human_numeric_ignore_case_debug() {
    // GNU sorts by the folded unit but does not mark a lowercase unit as part of the key
    new_ucmd!()
        .env("LC_ALL", "C")
        .args(&["--debug", "-h", "-f"])
        .pipe_in("2m\n1e\n3g\n1K\n-1m\n")
        .succeeds()
        .stdout_is(concat!(
        "-1m\n__\n___\n",
        "1K\n__\n__\n",
        "2m\n_\n__\n",
        "3g\n_\n__\n",
        "1e\n_\n__\n",
        ));
}

#[test]
fn test_human_numeric_zero_stable() {
    let input = "0M\n0K\n-0K\n-P\n-0M\n";
    new_ucmd!()
        .arg("-hs")
        .pipe_in(input)
        .succeeds()
        .stdout_only(input);
}

#[test]
fn test_ignore_blanks_and_month_skip_only_space_and_tab() {
    // In the C locale a blank is a space or a tab, so a leading \f or \r
    // stays part of the key
    for blank in ["\x0c", "\r"] {
        new_ucmd!()
            .arg("-k1b")
            .pipe_in(format!("a\n{blank}b\n"))
            .succeeds()
            .stdout_only(format!("{blank}b\na\n"));
        new_ucmd!()
            .arg("-M")
            .pipe_in(format!("{blank}FEB\nJAN\n"))
            .succeeds()
            .stdout_only(format!("{blank}FEB\nJAN\n"));
    }
    new_ucmd!()
        .arg("-M")
        .pipe_in(" \tFEB\nJAN\n")
        .succeeds()
        .stdout_only("JAN\n \tFEB\n");
}

#[test]
fn test_month_default2() {
    for month_sort_param in ["-M", "--month-sort", "--sort=month"] {
        let input = "JAn\nMAY\n000may\nJun\nFeb";
        new_ucmd!()
            .arg(month_sort_param)
            .pipe_in(input)
            .succeeds()
            .stdout_only("000may\nJAn\nFeb\nMAY\nJun\n");
    }
}

#[test]
fn test_month_sort_gregorian_names_in_other_calendars() {
    // Dates use the Solar Hijri calendar in fa_IR and the Ethiopian one in
    // am_ET, but -M still ranks the Gregorian month names: Jan, May, Dec
    // spell-checker:disable
    for (locale, input, expected) in [
        (
            "fa_IR.UTF-8",
            "مه\nدسامبر\nژانویه\n",
            "ژانویه\nمه\nدسامبر\n",
        ),
        ("am_ET.UTF-8", "ሜይ\nዲሴም\nጃን\n", "ጃን\nሜይ\nዲሴም\n"),
    ] {
        new_ucmd!()
            .env("LC_ALL", locale)
            .arg("-M")
            .pipe_in(input)
            .succeeds()
            .stdout_is(expected);
    }
    // spell-checker:enable
}

#[test]
fn test_default_unsorted_ints2() {
    let input = "9\n1909888\n000\n1\n2";
    new_ucmd!()
        .pipe_in(input)
        .succeeds()
        .stdout_only("000\n1\n1909888\n2\n9\n");
}

#[test]
fn test_numeric_unique_ints2() {
    let input = "9\n9\n8\n1\n";
    new_ucmd!()
        .arg("-nu")
        .pipe_in(input)
        .succeeds()
        .stdout_only("1\n8\n9\n");
}

#[test]
fn test_keys_invalid_field() {
    new_ucmd!()
        .args(&["-k", "1."])
        .fails()
        .stderr_only("sort: invalid number after '.': invalid count at start of ''\n");
}

#[test]
fn test_keys_invalid_field_option() {
    new_ucmd!()
        .args(&["-k", "1.1x"])
        .fails()
        .stderr_only("sort: stray character in field spec: invalid field specification '1.1x'\n");
}

#[test]
fn test_keys_invalid_field_zero() {
    new_ucmd!()
        .args(&["-k", "0.1"])
        .fails()
        .stderr_only("sort: field number is zero: invalid field specification '0.1'\n");
}

#[test]
fn test_keys_invalid_char_zero() {
    new_ucmd!()
        .args(&["-k", "1.0"])
        .fails()
        .stderr_only("sort: character offset is zero: invalid field specification '1.0'\n");
}

#[test]
fn test_keys_invalid_number_formats() {
    new_ucmd!()
        .args(&["-k", "0"])
        .fails_with_code(2)
        .stderr_only("sort: field number is zero: invalid field specification '0'\n");

    new_ucmd!()
        .args(&["-k", "2.,3"])
        .fails_with_code(2)
        .stderr_only("sort: invalid number after '.': invalid count at start of ',3'\n");

    new_ucmd!()
        .args(&["-k", "2,"])
        .fails_with_code(2)
        .stderr_only("sort: invalid number after ',': invalid count at start of ''\n");

    new_ucmd!()
        .args(&["-k", "1.1,-k0"])
        .fails_with_code(2)
        .stderr_only("sort: invalid number after ',': invalid count at start of '-k0'\n");
}

#[rstest]
#[case::field_plus("-k+2")]
#[case::long_option("--key=+2")]
#[case::end_and_char_plus("-k2.+1,+2.+2")]
#[case::leading_blanks("-k\t2, 2")]
fn test_keys_number_leading_plus_or_blank(#[case] key: &str) {
    new_ucmd!()
        .arg(key)
        .pipe_in("b 2 z\na 3 y\nc 1 x\n")
        .succeeds()
        .stdout_only("c 1 x\nb 2 z\na 3 y\n");
}

#[rstest]
#[case::plus_zero(
    "-k+0",
    "sort: field number is zero: invalid field specification '+0'\n"
)]
#[case::plus_blank(
    "-k+ 2",
    "sort: invalid number at field start: invalid count at start of '+ 2'\n"
)]
#[case::double_plus(
    "-k++2",
    "sort: invalid number at field start: invalid count at start of '++2'\n"
)]
#[case::plus_only(
    "-k2.+",
    "sort: invalid number after '.': invalid count at start of '+'\n"
)]
fn test_keys_number_bad_plus(
    #[case] key: &str,
    #[case] error: &str,
) {
    new_ucmd!()
        .arg(key)
        .fails_with_code(2)
        .stderr_only(error);
}

#[test]
fn test_incompatible_options() {
    new_ucmd!()
        .arg("-hn")
        .fails_with_code(2)
        .stderr_only("sort: options '-hn' are incompatible\n");

    new_ucmd!()
        .arg("-in")
        .fails_with_code(2)
        .stderr_only("sort: options '-in' are incompatible\n");

    new_ucmd!()
        .arg("-nR")
        .fails_with_code(2)
        .stderr_only("sort: options '-nR' are incompatible\n");

    new_ucmd!()
        .arg("-dfgiMnR")
        .fails_with_code(2)
        .stderr_only("sort: options '-dfgMnR' are incompatible\n");

    new_ucmd!()
        .args(&["--sort=random", "-n"])
        .fails_with_code(2)
        .stderr_only("sort: options '-nR' are incompatible\n");

    new_ucmd!()
        .args(&["--sort=general-numeric", "--sort=human-numeric"])
        .fails_with_code(2)
        .stderr_only("sort: options '-gh' are incompatible\n");

    new_ucmd!()
        .args(&[
            "-h",
            "--sort=general-numeric",
            "--sort=human-numeric",
        ])
        .fails_with_code(2)
        .stderr_only("sort: options '-gh' are incompatible\n");

    new_ucmd!()
        .args(&["--sort=general-numeric", "--sort=general-numeric"])
        .pipe_in("1e2\n20\n")
        .succeeds()
        .stdout_only("20\n1e2\n");

    new_ucmd!()
        .env("LC_ALL", "C")
        .args(&[
            "--debug",
            "--sort=general-numeric",
            "--sort=human-numeric",
            "-k1,1n",
        ])
        .pipe_in("")
        .succeeds()
        .stderr_contains("sort: options '-gh' are ignored\n");

    new_ucmd!()
        .args(&["-c", "-o", "out"])
        .fails_with_code(2)
        .stderr_only("sort: options '-co' are incompatible\n");

    new_ucmd!()
        .args(&["-C", "-o", "out"])
        .fails_with_code(2)
        .stderr_only("sort: options '-Co' are incompatible\n");

    new_ucmd!()
        .args(&["-c", "-C"])
        .fails_with_code(2)
        .stderr_only("sort: options '-cC' are incompatible\n");
}

#[test]
fn test_keys_with_options() {
    let input = "aa 3 cc\ndd 1 ff\ngg 2 cc\n";
    for param in [
        &["-k", "2,2n"][..],
        &["-k", "2n,2"][..],
        &["-k", "2,2", "-n"][..],
    ] {
        new_ucmd!()
            .args(param)
            .pipe_in(input)
            .succeeds()
            .stdout_only("dd 1 ff\ngg 2 cc\naa 3 cc\n");
    }
}

#[test]
fn test_keys_with_options_blanks_start() {
    let input = "aa   3 cc\ndd  1 ff\ngg         2 cc\n";
    for param in [&["-k", "2b,2"][..], &["-k", "2,2", "-b"][..]] {
        new_ucmd!()
            .args(param)
            .pipe_in(input)
            .succeeds()
            .stdout_only("dd  1 ff\ngg         2 cc\naa   3 cc\n");
    }
}

#[test]
fn test_keys_with_options_blanks_end() {
    let input = "a  b
a b
a   b
";
    new_ucmd!()
        .args(&["-k", "1,2.1b", "-s"])
        .pipe_in(input)
        .succeeds()
        .stdout_only(
            "a   b
a  b
a b
",
        );
}

#[test]
fn test_keys_stable() {
    let input = "a  b
a b
a   b
";
    new_ucmd!()
        .args(&["-k", "1,2.1", "-s"])
        .pipe_in(input)
        .succeeds()
        .stdout_only(
            "a  b
a b
a   b
",
        );
}

#[test]
fn test_keys_whole_line_own_reverse() {
    // A key's own `r` applies even when the key covers the whole line.
    for args in [&["-k1r"][..], &["-k1.1r"], &["-f", "-k1fr"]] {
        new_ucmd!()
            .args(args)
            .pipe_in("a\nb\n")
            .succeeds()
            .stdout_only("b\na\n");
    }
    new_ucmd!()
        .args(&["-c", "-k1r"])
        .pipe_in("a\nb\n")
        .fails_with_code(1)
        .stderr_contains("disorder: b");
    // A key with options of its own does not inherit the global `-r`.
    new_ucmd!()
        .args(&["-f", "-r", "-k1f"])
        .pipe_in("b\na\n")
        .succeeds()
        .stdout_only("a\nb\n");
    new_ucmd!()
        .args(&["-r", "-n", "-k1n"])
        .pipe_in("10\n2\n")
        .succeeds()
        .stdout_only("2\n10\n");
}

#[test]
fn test_keys_empty_match() {
    let input = "a a a a
aaaa
";
    new_ucmd!()
        .args(&["-k", "1,1", "-t", "a"])
        .pipe_in(input)
        .succeeds()
        .stdout_only(input);
}

#[test]
fn test_keys_negative_size_match() {
    // If the end of a field is before its start, we should not crash.
    // Debug output should report "no match for key" at the start position (i.e. the later position).
    test_helper("keys_negative_size", &["-k 3,1"]);
}

#[test]
fn test_does_not_inherit_key_settings() {
    let input = " 1
2
   10
";
    new_ucmd!()
        .args(&["-k", "1b", "-n"])
        .pipe_in(input)
        .succeeds()
        .stdout_only(
            " 1
   10
2
",
        );
}

#[test]
fn test_inherits_key_settings() {
    let input = " 1
2
   10
";
    new_ucmd!()
        .args(&["-k", "1", "-n"])
        .pipe_in(input)
        .succeeds()
        .stdout_only(
            " 1
2
   10
",
        );
}

#[test]
fn test_multiple_files() {
    new_ucmd!()
        .arg("-n")
        .arg("multiple_files1.txt")
        .arg("multiple_files2.txt")
        .succeeds()
        .stdout_only_fixture("multiple_files.expected");
}

/// A file that does not end with a separator must not be fused onto the next file.
#[test]
fn test_unterminated_file_not_fused_across_chunk_boundary() {
    // "a\nb\nc" is 5 bytes, so `-S 5b` puts the chunk boundary exactly at its EOF.
    for buffer_size in
        ["1b", "2b", "3b", "4b", "5b", "6b", "7b", "8b", "16b"]
    {
        let (at, mut ucmd) = at_and_ucmd!();
        at.write("first.txt", "a\nb\nc");
        at.write("second.txt", "z\n");
        ucmd.args(&["-S", buffer_size, "first.txt", "second.txt"])
            .succeeds()
            .stdout_only("a\nb\nc\nz\n");
    }
}

#[test]
fn test_merge_interleaved() {
    new_ucmd!()
        .arg("-m")
        .arg("merge_ints_interleaved_1.txt")
        .arg("merge_ints_interleaved_2.txt")
        .arg("merge_ints_interleaved_3.txt")
        .succeeds()
        .stdout_only_fixture("merge_ints_interleaved.expected");
}

#[test]
fn test_merge_preserves_long_lines() {
    use std::fmt::Write;

    const N_ROWS: usize = 3;
    const LINE_LEN: usize = 32_000;
    const LINE_VALUES: [&str; N_ROWS] = ["a", "b", "c"];
    // Exercise merge reads where long lines span internal chunk boundaries.
    let input = LINE_VALUES.into_iter().fold(
        String::with_capacity(N_ROWS * (LINE_LEN + 1)),
        |mut acc, value| {
            writeln!(acc, "{}", value.repeat(LINE_LEN)).unwrap();
            acc
        },
    );

    let (at, mut ucmd) = at_and_ucmd!();
    at.write("long-lines.txt", &input);

    let result = ucmd
        .arg("-m")
        .arg("long-lines.txt")
        .succeeds();
    result.no_stderr();

    let stdout = result.stdout_move_bytes();
    assert_eq!(bytecount::count(&stdout, b'\n'), N_ROWS);
    assert_eq!(stdout.len(), input.len());
    assert_eq!(stdout.as_slice(), input.as_bytes());
}

/// Lines longer than the buffer used to read temporary files back must stay whole
/// when an external sort merges its chunks (#15638).
#[test]
fn test_ext_sort_preserves_long_lines() {
    const N_ROWS: usize = 24;
    const LINE_LEN: usize = 20_000;
    // Multiplying by 7 modulo N_ROWS permutes the keys, so the input is not sorted.
    let lines: Vec<String> = (0..N_ROWS)
        .map(|i| {
            format!(
                "{:04}{}",
                i * 7 % N_ROWS,
                "x".repeat(LINE_LEN - 4)
            )
        })
        .collect();
    let mut sorted_lines = lines.clone();
    sorted_lines.sort();
    let expected = format!("{}\n", sorted_lines.join("\n"));

    let (at, mut ucmd) = at_and_ucmd!();
    at.write("long-lines.txt", &format!("{}\n", lines.join("\n")));

    // A tiny buffer makes the input span several chunks, which are written to
    // temporary files and merged back.
    let result = ucmd
        .args(&["-S", "1K", "long-lines.txt"])
        .succeeds();
    result.no_stderr();

    let stdout = result.stdout_move_bytes();
    assert_eq!(bytecount::count(&stdout, b'\n'), N_ROWS);
    assert!(
        stdout == expected.as_bytes(),
        "a long line was altered"
    );
}

// Regression test: a failing write must not take the merge reader thread down with it.
// The write error used to propagate straight out of `write_all_to`, dropping the chunk
// receivers while the reader was still sending, and `chunks::read` unwraps that send.
// Regression test: a full temporary filesystem must make external sort fail
// cleanly instead of panicking while spilling a sorted chunk.
// A read error must be reported with context and without the raw io::Error suffix.
// It used to print `sort: Input/output error (os error 5)`.
#[test]
fn test_merge_unique() {
    new_ucmd!()
        .arg("-m")
        .arg("--unique")
        .arg("merge_ints_interleaved_1.txt")
        .arg("merge_ints_interleaved_2.txt")
        .arg("merge_ints_interleaved_3.txt")
        .arg("merge_ints_interleaved_3.txt")
        .arg("merge_ints_interleaved_2.txt")
        .arg("merge_ints_interleaved_1.txt")
        .succeeds()
        .stdout_only_fixture("merge_ints_interleaved.expected");
}

#[test]
fn test_merge_stable() {
    new_ucmd!()
        .arg("-m")
        .arg("--stable")
        .arg("-n")
        .arg("merge_stable_1.txt")
        .arg("merge_stable_2.txt")
        .succeeds()
        .stdout_only_fixture("merge_stable.expected");
}

#[test]
fn test_merge_reversed() {
    new_ucmd!()
        .arg("-m")
        .arg("--reverse")
        .arg("merge_ints_reversed_1.txt")
        .arg("merge_ints_reversed_2.txt")
        .arg("merge_ints_reversed_3.txt")
        .succeeds()
        .stdout_only_fixture("merge_ints_reversed.expected");
}

#[test]
fn test_pipe() {
    // TODO: issue 1608 reports a panic when we attempt to read from stdin,
    // which was closed by the other side of the pipe. This test does not
    // protect against regressions in that case; we should add one at some
    // point.
    new_ucmd!()
        .pipe_in("one\ntwo\nfour")
        .succeeds()
        .stdout_only("four\none\ntwo\n");
}

#[test]
fn test_check() {
    for diagnose_arg in [
        "-c",
        "--check",
        "--check=diagnose-first",
        "--check=diagnose",
        "--check=d",
    ] {
        new_ucmd!()
            .arg(diagnose_arg)
            .arg("check_fail.txt")
            .arg("--buffer-size=10b")
            .fails()
            .stderr_only("sort: check_fail.txt:6: disorder: 5\n");

        new_ucmd!()
            .arg(diagnose_arg)
            .arg("multiple_files.expected")
            .succeeds()
            .no_output();
    }
}

#[test]
fn test_check_with_merge_still_checks() {
    // Regression for https://github.com/uutils/coreutils/issues/15380
    // GNU sort: --check takes precedence over --merge. With one unsorted
    // file, -c -m must report disorder (exit 1), not merge/print and exit 0.
    new_ucmd!()
        .args(&["-c", "-m"])
        .pipe_in("b\na\n")
        .fails()
        .stderr_only("sort: -:2: disorder: a\n");

    new_ucmd!()
        .args(&["--check", "--merge"])
        .pipe_in("b\na\n")
        .fails()
        .stderr_only("sort: -:2: disorder: a\n");

    new_ucmd!()
        .args(&["-c", "-m"])
        .pipe_in("a\nb\n")
        .succeeds()
        .no_output();
}

#[test]
fn test_check_disorder_echoes_line_verbatim() {
    // The line reported in a "disorder" diagnostic is the raw offending input line.
    // It must never be reinterpreted/reformatted as a number, even though it looks
    // like one (GNU sort echoes it verbatim too).
    new_ucmd!()
        .args(&["-n", "-c"])
        .pipe_in("2\n1.10\n")
        .fails()
        .stderr_only("sort: -:2: disorder: 1.10\n");

    new_ucmd!()
        .args(&["-n", "-c"])
        .pipe_in("5\nnan\n")
        .fails()
        .stderr_only("sort: -:2: disorder: nan\n");

    new_ucmd!()
        .args(&["-g", "-c"])
        .pipe_in("1e10\n1e5\n")
        .fails()
        .stderr_only("sort: -:2: disorder: 1e5\n");
}

#[test]
fn test_check_silent() {
    for silent_arg in [
        "-C",
        "--check=silent",
        "--check=quiet",
        "--check=silen", // spell-checker:disable-line
        "--check=quie",  // spell-checker:disable-line
        "--check=s",
        "--check=q",
    ] {
        new_ucmd!()
            .arg(silent_arg)
            .arg("check_fail.txt")
            .fails()
            .no_output();
        new_ucmd!()
            .arg(silent_arg)
            .arg("empty.txt")
            .succeeds()
            .no_output();
    }
}

#[test]
fn test_check_repeated_modes() {
    for args in [
        ["--check=silent", "--check=diagnose-first"],
        ["-c=silent", "-c=diagnose-first"],
        ["--check=diagnose-first", "--check=quiet"],
        ["-c", "--check=quiet"],
        ["--check=silent", "-c"],
    ] {
        new_ucmd!()
            .args(&args)
            .arg("check_fail.txt")
            .fails_with_code(2)
            .stderr_only("sort: options '-cC' are incompatible\n");
    }

    for args in [
        ["--check=quiet", "-C"],
        ["-C", "--check=silent"],
        ["--check=quiet", "--check=silent"],
    ] {
        new_ucmd!()
            .args(&args)
            .arg("check_fail.txt")
            .fails_with_code(1)
            .no_output();
    }

    new_ucmd!()
        .args(&["--check=diagnose-first", "-c", "check_fail.txt"])
        .fails_with_code(1)
        .stderr_only("sort: check_fail.txt:6: disorder: 5\n");
}

#[test]
fn test_check_stops_early_without_panicking() {
    // `--check` returns as soon as it finds the first disorder. That used to drop the
    // channel while the reader thread was still sending chunks, so the reader panicked
    // on a `SendError`. Under `panic = "abort"` (our release profile) that aborts the
    // whole process instead of exiting 1.
    //
    // The disorder sits midway through an input that is large relative to the buffer
    // size, so the reader is certain to be blocked on a full channel when we stop.
    // Note this cannot fail spuriously: once the receiver outlives the reader, no
    // panic is possible.
    const LINES_BEFORE: usize = 20_000;
    let mut input = "c\n".repeat(LINES_BEFORE);
    input.push_str("a\n");
    input.push_str(&"c\n".repeat(LINES_BEFORE));

    let (at, mut ucmd) = at_and_ucmd!();
    at.write("disorder.txt", &input);

    ucmd.args(&["-c", "--buffer-size=1K", "disorder.txt"])
        .fails_with_code(1)
        .stderr_only(format!(
            "sort: disorder.txt:{}: disorder: a\n",
            LINES_BEFORE + 1
        ));
}

#[test]
fn test_check_unique() {
    new_ucmd!()
        .args(&["-c", "-u"])
        .pipe_in("A\nA\n")
        .fails_with_code(1)
        .stderr_only("sort: -:2: disorder: A\n");
}

#[test]
fn test_check_unique_combined() {
    new_ucmd!()
        .args(&["-cu"])
        .pipe_in("A\nA\n")
        .fails_with_code(1)
        .stderr_only("sort: -:2: disorder: A\n");
}

#[test]
fn test_dictionary_and_nonprinting_conflicts() {
    let conflicting_args = ["n", "h", "g", "M"];
    for restricted_arg in ["d", "i"] {
        for conflicting_arg in &conflicting_args {
            new_ucmd!()
                .arg(format!("-{restricted_arg}{conflicting_arg}"))
                .fails();
        }
        for conflicting_arg in &conflicting_args {
            new_ucmd!()
                .args(&[
                    format!("-{restricted_arg}").as_str(),
                    "-k",
                    format!("1,1{conflicting_arg}").as_str(),
                ])
                .succeeds();
        }
        for conflicting_arg in &conflicting_args {
            new_ucmd!()
                .args(&[
                    "-k",
                    &format!("1{restricted_arg},1{conflicting_arg}"),
                ])
                .fails();
        }
    }
}

#[test]
fn test_trailing_separator() {
    new_ucmd!()
        .args(&["-t", "x", "-k", "1,1"])
        .pipe_in("aax\naaa\n")
        .succeeds()
        .stdout_is("aax\naaa\n");
}

#[test]
fn test_nonexistent_file() {
    new_ucmd!()
        .arg("nonexistent.txt")
        .fails_with_code(2)
        .stderr_only(
}

#[test]
fn sort_multiple() {
    new_ucmd!()
        .args(&[
            "no_trailing_newline1.txt",
            "no_trailing_newline2.txt",
        ])
        .succeeds()
        .stdout_is("a\nb\nb\n");
}

#[test]
fn sort_empty_chunk() {
    new_ucmd!()
        .args(&["-S", "40b"])
        .pipe_in("a\na\n")
        .succeeds()
        .stdout_is("a\na\n");
}

#[test]
fn test_compress_fail() {
    let result = new_ucmd!()
        .args(&[
            "ext_sort.txt",
            "-n",
            "--compress-program",
            "nonexistent-program",
            "-S",
            "10",
        ])
        .succeeds();

    result.stderr_contains("could not run compress program");

    // Check that it still produces correct sorted output to stdout
    let expected = new_ucmd!()
        .args(&["ext_sort.txt", "-n"])
        .succeeds()
        .stdout_move_str();
    assert_eq!(result.stdout_str(), expected);
}

#[test]
fn test_merge_batches() {
    new_ucmd!()
        .timeout(Duration::from_secs(120))
        .args(&["ext_sort.txt", "-n", "-S", "150b"])
        .succeeds()
        .stdout_only_fixture("ext_sort.expected");
}

#[test]
fn test_batch_size_invalid() {
    new_ucmd!()
        .arg("--batch-size=0")
        .fails_with_code(2)
        .stderr_contains("sort: invalid --batch-size argument '0'")
        .stderr_contains(
            "sort: minimum --batch-size argument is '2'",
        );

    // with -m, the error path is a bit different
    new_ucmd!()
        .args(&["-m", "--batch-size=a"])
        .fails_with_code(2)
        .stderr_contains("sort: invalid --batch-size argument 'a'");
}

#[test]
fn test_batch_size_too_large() {
    let large_batch_size = "18446744073709551616";
    new_ucmd!()
        .arg(format!("--batch-size={large_batch_size}"))
        .fails_with_code(2)
        .stderr_contains(format!(
            "--batch-size argument '{large_batch_size}' too large"
        ));

}

#[test]
fn test_merge_batch_size() {
    new_ucmd!()
        .arg("--batch-size=2")
        .arg("-m")
        .arg("--unique")
        .arg("merge_ints_interleaved_1.txt")
        .arg("merge_ints_interleaved_2.txt")
        .arg("merge_ints_interleaved_3.txt")
        .arg("merge_ints_interleaved_3.txt")
        .arg("merge_ints_interleaved_2.txt")
        .arg("merge_ints_interleaved_1.txt")
        .succeeds()
        .stdout_only_fixture("merge_ints_interleaved.expected");
}

#[test]
// TODO(#7542): Re-enable on Android once we figure out why setting limit is broken.
// #[cfg(any(target_os = "linux", target_os = "android"))]
#[test]
// TODO(#7542): Re-enable on Android once we figure out why setting limit is broken.
#[test]
fn test_sigpipe_panic() {
    let mut cmd = new_ucmd!();
    let mut child = cmd
        .args(&["ext_sort.txt"])
        .run_no_wait();
    // Dropping the stdout should not lead to an error.
    // The "Broken pipe" error should be silently ignored.
    child.close_stdout();
    child.wait().unwrap().no_stderr();
}

#[test]
fn test_conflict_check_out() {
    let cases = [
        ("-c=silent", "sort: options '-Co' are incompatible\n"),
        ("-c=quiet", "sort: options '-Co' are incompatible\n"),
        (
            "-c=diagnose-first",
            "sort: options '-co' are incompatible\n",
        ),
        ("-c", "sort: options '-co' are incompatible\n"),
        ("-C", "sort: options '-Co' are incompatible\n"),
    ];
    for (check_flag, expected) in &cases {
        new_ucmd!()
            .arg(check_flag)
            .arg("-o=/dev/null")
            .fails()
            .stderr_contains(expected);
    }
}

#[test]
fn test_key_takes_one_arg() {
    new_ucmd!()
        .args(&["-k", "2.3", "keys_open_ended.txt"])
        .succeeds()
        .stdout_is_fixture("keys_open_ended.expected");
}

#[test]
fn test_verifies_out_file() {
    let inputs = ["" /* no input */, "some input"];
    for &input in &inputs {
        new_ucmd!()
            .args(&["-o", "nonexistent_dir/nonexistent_file"])
            .pipe_in(input)
            .ignore_stdin_write_error()
            .fails_with_code(2)
            .stderr_only(
    }
}

#[test]
fn test_verifies_files_after_keys() {
    new_ucmd!()
        .args(&[
            "-o",
            "nonexistent_dir/nonexistent_file",
            "-k",
            "0",
            "nonexistent_dir/input_file",
        ])
        .fails_with_code(2)
        .stderr_contains("invalid field specification '0'");
}

#[test]
fn test_separator_null() {
    new_ucmd!()
        .args(&["-k1,1", "-k3,3", "-t", "\\0"])
        .pipe_in("z\0a\0b\nz\0b\0a\na\0z\0z\n")
        .succeeds()
        .stdout_only("a\0z\0z\nz\0b\0a\nz\0a\0b\n");
}

#[test]
fn test_separator_attached_equals() {
    // `-t=` must select `=` itself as the separator (clap strips a leading
    // `=` from attached short-option values), matching GNU sort. #14120
    new_ucmd!()
        .args(&["-t=", "-k", "2"])
        .pipe_in("a=b=c\nb=a=d\n")
        .succeeds()
        .stdout_only("b=a=d\na=b=c\n");
}

#[test]
fn test_separator_like_file_operand_after_double_dash() {
    // After `--`, a file named `-t=` is an operand and must not be rewritten
    // to `--field-separator==`.
    let (at, mut ucmd) = at_and_ucmd!();
    at.write("-t=", "b\na\n");
    ucmd.args(&["--", "-t="])
        .succeeds()
        .stdout_only("a\nb\n");
}

#[test]
fn test_separator_attached_equals_double() {
    // `-t==` selects the two-character separator `==`, which GNU rejects.
    new_ucmd!()
        .args(&["-t==", "-k", "2"])
        .fails()
        .stderr_contains(
            "separator must be exactly one character long: '=='",
        );
}

#[test]
fn test_separator_attached_equals_multi_char() {
    // `-t=a` selects the two-character separator `=a`, which GNU rejects.
    new_ucmd!()
        .args(&["-t=a", "-k", "2"])
        .fails()
        .stderr_contains(
            "separator must be exactly one character long: '=a'",
        );
}

#[rstest]
#[case::attached(&["-t@", "-t!"])]
#[case::separate(&["-t", "@", "-t", "!"])]
#[case::long_and_short(&["--field-separator=@", "-t", "!"])]
fn test_error_on_incompatible_separators(#[case] args: &[&str]) {
    new_ucmd!()
        .args(args)
        .fails_with_code(2)
        .stderr_only("sort: incompatible tabs\n");
}

#[rstest]
#[case::short_twice(&["-t:", "-t:", "-k2"])]
#[case::long_and_short(&["--field-separator=:", "-t", ":", "-k2"])]
fn test_same_separator_twice_ok(#[case] args: &[&str]) {
    new_ucmd!()
        .args(args)
        .pipe_in("a:2\nb:1\n")
        .succeeds()
        .stdout_only("b:1\na:2\n");
}

#[test]
fn test_output_is_input() {
    let input = "a\nb\nc\n";
    let (at, mut ucmd) = at_and_ucmd!();

    at.touch("file");
    at.append("file", input);

    ucmd.args(&["-m", "-u", "-o", "file", "file", "file", "file"])
        .succeeds();
    assert_eq!(at.read("file"), input);
}

#[rstest]
#[case::newline('\n', &[])]
#[case::newline_unique('\n', &["-u"])]
#[case::nul('\0', &["-z"])]
#[case::nul_unique('\0', &["-z", "-u"])]
// Android's app-private filesystem refuses hard links.
fn test_merge_output_is_hard_link_to_input(
    #[case] separator: char,
    #[case] args: &[&str],
) {
    // Exceed the merge reader's read-ahead so truncation cannot be hidden
    // by input that has already been buffered.
    let mut input = String::new();
    for i in 0..10_000 {
        write!(input, "{i:06}{separator}").unwrap();
    }
    let (at, mut ucmd) = at_and_ucmd!();
    at.write("input", &input);
    at.hard_link("input", "output");

    ucmd.args(&["-m", "-o", "output", "input"])
        .args(args)
        .succeeds()
        .no_output();

    assert_eq!(at.read("input"), input);
    assert_eq!(at.read("output"), input);
}

#[rstest]
#[case::single_batch(&[])]
#[case::multiple_batches(&["--batch-size=2"])]
// Android's app-private filesystem refuses hard links.
fn test_merge_output_is_hard_link_to_multiple_inputs(
    #[case] args: &[&str]
) {
    let mut input = String::new();
    let mut other = String::new();
    let mut expected = String::new();
    for i in 0..10_000 {
        let even = 2 * i;
        let odd = even + 1;
        writeln!(input, "{even:06}").unwrap();
        writeln!(other, "{odd:06}").unwrap();
        write!(expected, "{even:06}\n{even:06}\n{odd:06}\n")
            .unwrap();
    }

    let (at, mut ucmd) = at_and_ucmd!();
    at.write("input", &input);
    at.write("other", &other);
    at.hard_link("input", "alias");
    at.hard_link("input", "output");

    ucmd.args(&["-m", "-o", "output", "input", "alias", "other"])
        .args(args)
        .succeeds()
        .no_output();

    for file in ["input", "alias", "output"] {
        assert_eq!(at.read(file), expected);
    }
    assert_eq!(at.read("other"), other);
}

#[test]
fn test_output_file_is_truncated() {
    // The output file is opened without O_TRUNC (so it can also be an input),
    // then truncated before writing: no leftover bytes may survive the sort.
    let (at, mut ucmd) = at_and_ucmd!();
    at.write(
        "shrinking",
        "zzz-leftover-one\nzzz-leftover-two\nzzz-leftover-three\n",
    );

    ucmd.args(&["-o", "shrinking"])
        .pipe_in("kiwi\napple\n")
        .succeeds()
        .no_output();

    assert_eq!(at.read("shrinking"), "apple\nkiwi\n");
}

#[test]
fn test_merge_output_file_is_truncated() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.write("pears", "damson\nquince\n");
    at.write(
        "merged",
        "zzz-leftover-one\nzzz-leftover-two\nzzz-leftover-three\n",
    );

    ucmd.args(&["-m", "-o", "merged", "pears"])
        .succeeds()
        .no_output();

    assert_eq!(at.read("merged"), "damson\nquince\n");
}

#[test]
fn test_merge_empty_input() {
    new_ucmd!()
        .args(&["-m", "empty.txt"])
        .succeeds()
        .no_output();
}

#[test]
fn test_no_error_for_version() {
    new_ucmd!()
        .arg("--version")
        .succeeds()
        .stdout_contains("sort");
}

#[test]
fn test_wrong_args_exit_code() {
    new_ucmd!()
        .arg("--misspelled")
        .fails_with_code(2)
        .stderr_contains("--misspelled");
}

#[test]
fn test_same_sort_mode_twice() {
    new_ucmd!()
        .args(&["-k", "2n,2n", "empty.txt"])
        .succeeds();
}

#[test]
fn test_args_override() {
    new_ucmd!()
        .args(&["-f", "-f"])
        .pipe_in("foo")
        .succeeds();
}

#[test]
fn test_k_overflow() {
    let input = "2\n1\n";
    let output = "1\n2\n";
    new_ucmd!()
        .args(&["-k", "18446744073709551616"])
        .pipe_in(input)
        .succeeds()
        .stdout_is(output);
}

#[test]
fn test_human_blocks_r_and_q() {
    let input = "1Q\n1R\n";
    let output = "1R\n1Q\n";
    new_ucmd!()
        .args(&["-h"])
        .pipe_in(input)
        .succeeds()
        .stdout_is(output);
}

#[test]
fn test_args_check_conflict() {
    new_ucmd!().arg("-c").arg("-C").fails();
}

#[test]
// Test sort with output file (o2)
fn test_error_on_multiple_output_flags() {
    new_ucmd!()
        .args(&["-o", "alpha", "-o", "beta"])
        .fails_with_code(2)
        .stderr_is("sort: multiple output files specified\n");
}

#[test]
// Test sort with output file (o3)
fn test_same_output_flag_twice_ok() {
    new_ucmd!()
        .args(&["-o", "output", "-o", "output"])
        .pipe_in("")
        .succeeds()
        .no_stderr();
}

#[test]
fn test_error_on_multiple_compress_programs() {
    new_ucmd!()
        .args(&[
            "--compress-program",
            "pwd",
            "--compress-program",
            "python3",
        ])
        .fails_with_code(2)
        .stderr_only("sort: multiple compress programs specified\n");
}

#[test]
fn test_same_compress_program_twice_ok() {
    // The input is far below the buffer size, so the program is never spawned.
    new_ucmd!()
        .args(&[
            "--compress-program",
            "gzip",
            "--compress-program",
            "gzip",
        ])
        .pipe_in("b\na\n")
        .succeeds()
        .stdout_only("a\nb\n");
}

#[test]
fn test_output_file_with_leading_dash() {
    let test_cases = [
        (
            ["--output", "--dash-file"],
            "banana\napple\ncherry\n",
            "apple\nbanana\ncherry\n",
        ),
        (
            ["-o", "--another-dash-file"],
            "zebra\nxray\nyak\n",
            "xray\nyak\nzebra\n",
        ),
    ];

    for (args, input, expected) in test_cases {
        let (at, mut ucmd) = at_and_ucmd!();
        ucmd.args(&args)
            .pipe_in(input)
            .succeeds()
            .no_stdout();

        assert_eq!(at.read(args[1]), expected);
    }
}

#[test]
// Test files0-from with extra argument
fn test_files0_from_rejects_extra_positional() {
    new_ucmd!()
        .args(&["--files0-from", "-", "foo"])
        .fails_with_code(2)
        .stderr_contains(
            "sort: extra operand 'foo'\nfile operands cannot be combined with --files0-from\n",
        )
        .no_stdout();
}

#[test]
// Test files0-from with missing file
fn test_files0_from_nonexistent_file_fails() {
    new_ucmd!()
        .args(&["--files0-from", "missing_file"])
        .fails_with_code(2)
        .stderr_only(
}

#[test]
// Test files0-from reading from stdin
fn test_files0_from_reads_stdin_via_dash() {
    new_ucmd!()
        .args(&["--files0-from", "-"])
        .pipe_in("-")
        .fails_with_code(2)
        .stderr_only(
            "sort: when reading file names from standard input, no file name of '-' allowed\n",
        );
}

#[test]
// Test files0-from with empty file
fn test_files0_from_empty_input_file() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.touch("file");

    ucmd.args(&["--files0-from", "file"])
        .fails_with_code(2)
        .stderr_only("sort: no input from 'file'\n");
}

#[test]
// Test files0-from with NUL-separated input (case 1)
fn test_files0_from_single_nul_is_invalid() {
    new_ucmd!()
        .args(&["--files0-from", "-"])
        .pipe_in("\0")
        .fails_with_code(2)
        .stderr_only("sort: -:1: invalid zero-length file name\n");
}

#[test]
// Test files0-from with NUL-separated input (case 2)
fn test_files0_from_double_nul_is_invalid() {
    new_ucmd!()
        .args(&["--files0-from", "-"])
        .pipe_in("\0\0")
        .fails_with_code(2)
        .stderr_only("sort: -:1: invalid zero-length file name\n");
}

#[test]
// Test files0-from basic single file
fn test_files0_from_single_entry() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.touch("words");
    at.append("words", "mango\nkiwi");

    ucmd.args(&["--files0-from", "-"])
        .pipe_in("words")
        .succeeds()
        .stdout_only("kiwi\nmango\n");
}

#[test]
// Test files0-from basic single file variant
fn test_files0_from_single_entry_trailing_nul() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.touch("words");
    at.append("words", "mango\nkiwi");

    ucmd.args(&["--files0-from", "-"])
        .pipe_in("words\0")
        .succeeds()
        .stdout_only("kiwi\nmango\n");
}

#[test]
// Test files0-from with two files
fn test_files0_from_two_entries() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.touch("words");
    at.append("words", "mango\nkiwi");

    ucmd.args(&["--files0-from", "-"])
        .pipe_in("words\0words")
        .succeeds()
        .stdout_only("kiwi\nkiwi\nmango\nmango\n");
}

#[test]
// Test files0-from with two files variant
fn test_files0_from_two_entries_trailing_nul() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.touch("words");
    at.append("words", "mango\nkiwi");

    ucmd.args(&["--files0-from", "-"])
        .pipe_in("words\0words\0")
        .succeeds()
        .stdout_only("kiwi\nkiwi\nmango\nmango\n");
}

#[test]
// Test files0-from with non-UTF-8 filenames
#[test]
// Test files0-from with zero-length filename
fn test_files0_from_zero_length_entry_fails() {
    new_ucmd!()
        .args(&["--files0-from", "-"])
        .pipe_in("x\0\0y\0\0")
        .fails_with_code(2)
        .stderr_only("sort: -:2: invalid zero-length file name\n");
}

#[test]
// Test sort with floating point numbers
fn test_sort_general_numeric_extremes() {
    let input =
        "0\n-1.7976931348623157e+308\n1.7976931348623157e+308\n";
    let output =
        "-1.7976931348623157e+308\n0\n1.7976931348623157e+308\n";
    new_ucmd!()
        .args(&["-g"])
        .pipe_in(input)
        .succeeds()
        .stdout_is(output);
}

#[test]
fn test_g_float_locale_decimal_separator() {
    let Ok(locale_fr_utf8) = env::var("LOCALE_FR_UTF8") else {
        return;
    };
    if locale_fr_utf8 == "none" {
        return;
    }

    let ts = TestScenario::new("sort");

    ts.ucmd()
      .env("LC_ALL", &locale_fr_utf8)
      .args(&["-g", "--stable"])
      .pipe_in("1,9\n1,10\n")
      .succeeds()
      .stdout_is("1,10\n1,9\n");

    ts.ucmd()
      .env("LC_ALL", &locale_fr_utf8)
      .args(&["-g", "--stable"])
      .pipe_in("1.9\n1.10\n")
      .succeeds()
      .stdout_is("1.10\n1.9\n");
}

#[test]
// Test misc numbers ("'a" is not interpreted as literal, trailing text is ignored...)
fn test_g_misc() {
    let input = "1\n100\n90\n'a\n85hello\n";
    let output = "'a\n1\n85hello\n90\n100\n";
    new_ucmd!()
        .args(&["-g"])
        .pipe_in(input)
        .succeeds()
        .stdout_is(output);
}

#[test]
fn test_g_signed_inf_and_nan() {
    new_ucmd!()
        .arg("-g")
        .pipe_in("+inf\n1\n-inf\n+INFx\n2\n")
        .succeeds()
        .stdout_is("-inf\n1\n2\n+INFx\n+inf\n");
    new_ucmd!()
        .arg("-g")
        .pipe_in("+nan\n1\nnan\n-nan\nx\n-inf\n")
        .succeeds()
        .stdout_is("x\n-nan\n+nan\nnan\n-inf\n1\n");
}

#[test]
// Test numbers with a large number of digits, where only the last digit is different.
// We use scientific notation to make sure string sorting does not correctly order them.
fn test_g_arbitrary() {
    let input = [
        // GNU coreutils doesn't handle those correctly as they don't fit exactly in long double
        "3",
        "3.000000000000000000000000000000000000000000000000000000000000000004",
        "0.3000000000000000000000000000000000000000000000000000000000000000002e1",
        "0.03000000000000000000000000000000000000000000000000000000000000000003e2",
        "0.003000000000000000000000000000000000000000000000000000000000000000001e3",
        // GNU coreutils does handle those correctly though
        "10",
        "10.000000000000004",
        "1.0000000000000002e1",
        "0.10000000000000003e2",
        "0.010000000000000001e3",
    ]
        .join("\n");
    let output = [
        "3",
        "0.003000000000000000000000000000000000000000000000000000000000000000001e3",
        "0.3000000000000000000000000000000000000000000000000000000000000000002e1",
        "0.03000000000000000000000000000000000000000000000000000000000000000003e2",
        "3.000000000000000000000000000000000000000000000000000000000000000004",
        "10",
        "0.010000000000000001e3",
        "1.0000000000000002e1",
        "0.10000000000000003e2",
        "10.000000000000004",
    ]
        .join("\n")
        + "\n";
    new_ucmd!()
        .args(&["-g"])
        .pipe_in(input)
        .succeeds()
        .stdout_is(output);
}

#[test]
// Test hexadecimal numbers (and hex floats)
fn test_g_float_hex() {
    let input = "0x123\n0x0\n0x2p10\n0x9p-10\n";
    let output = "0x0\n0x9p-10\n0x123\n0x2p10\n";
    new_ucmd!()
        .args(&["-g"])
        .pipe_in(input)
        .succeeds()
        .stdout_is(output);
}

// spell-checker:disable
#[test]
fn test_interface_stays_english_with_a_french_locale() {
    // US English is the only interface language, so a French locale must not
    // change clap's error messages.
    let result = new_ucmd!()
        .env("LANG", "fr_FR.UTF-8")
        .env("LC_ALL", "fr_FR.UTF-8")
        .arg("--invalid-arg")
        .fails();

    let stderr = result.stderr_str();
    assert!(stderr.contains("error"));
    assert!(stderr.contains("unexpected argument"));
    assert!(stderr.contains("found"));
    assert!(!stderr.contains("erreur"));
}

#[test]
fn test_argument_suggestion() {
    let test_cases = vec![
        ("en_US.UTF-8", vec!["tip", "similar", "--reverse"]),
        ("fr_FR.UTF-8", vec!["tip", "similar", "--reverse"]),
    ];

    for (locale, expected_strings) in test_cases {
        let result = new_ucmd!()
            .env("LANG", locale)
            .env("LC_ALL", locale)
            .arg("--revrse") // Typo
            .fails();

        let stderr = result.stderr_str();
        for expected in expected_strings {
            assert!(stderr.contains(expected));
        }
    }
}

#[test]
fn test_clap_localization_unknown_argument() {
    let test_cases = vec![
        (
            "en_US.UTF-8",
            vec![
                "error: unexpected argument '--unknown-option' found",
                "Usage:",
                "For more information, try '--help'.",
            ],
        ),
        (
            "fr_FR.UTF-8",
            vec![
                "error: unexpected argument '--unknown-option' found",
                "Usage:",
                "For more information, try '--help'.",
            ],
        ),
    ];

    for (locale, expected_strings) in test_cases {
        let result = new_ucmd!()
            .env("LANG", locale)
            .env("LC_ALL", locale)
            .arg("--unknown-option")
            .fails();

        result.code_is(2); // sort uses exit code 2 for invalid options
        let stderr = result.stderr_str();
        for expected in expected_strings {
            assert!(stderr.contains(expected));
        }
    }
}

#[test]
fn test_clap_localization_help_message() {
    // Test help message in English
    let result_en = new_ucmd!()
        .env("LANG", "en_US.UTF-8")
        .env("LC_ALL", "en_US.UTF-8")
        .arg("--help")
        .succeeds();

    let stdout_en = result_en.stdout_str();
    assert!(stdout_en.contains("Usage:"));
    assert!(stdout_en.contains("Options:"));

    // A French locale keeps the US English help message
    let result_fr = new_ucmd!()
        .env("LANG", "fr_FR.UTF-8")
        .env("LC_ALL", "fr_FR.UTF-8")
        .arg("--help")
        .succeeds();

    let stdout_fr = result_fr.stdout_str();
    assert!(stdout_fr.contains("Usage:"));
    assert!(stdout_fr.contains("Options:"));
    assert!(!stdout_fr.contains("Utilisation:"));
}

#[test]
fn test_clap_localization_missing_required_argument() {
    // Test missing required argument
    let result_en = new_ucmd!()
        .env("LC_ALL", "en_US.UTF-8")
        .arg("-k")
        .fails_with_code(2);

    let stderr_en = result_en.stderr_str();
    assert!(stderr_en.contains(" a value is required for '--key <key>' but none was supplied"));
    assert!(stderr_en.contains("-k"));
}

#[test]
fn test_clap_localization_invalid_value() {
    let test_cases = vec![
        (
            "en_US.UTF-8",
            "sort: invalid number at field start: invalid count at start of 'invalid'",
        ),
        (
            "fr_FR.UTF-8",
            "sort: invalid number at field start: invalid count at start of 'invalid'",
        ),
    ];

    for (locale, expected_message) in test_cases {
        let result = new_ucmd!()
            .env("LANG", locale)
            .env("LC_ALL", locale)
            .arg("-k")
            .arg("invalid")
            .fails();

        let stderr = result.stderr_str();
        assert!(stderr.contains(expected_message));
    }
}

#[test]
fn test_help_colors_enabled() {
    // Test that help messages have ANSI color codes when colors are forced
    let test_cases = vec![
        ("en_US.UTF-8", "Usage"),
        ("fr_FR.UTF-8", "Usage"),
    ];

    for (locale, usage_word) in test_cases {
        let result = new_ucmd!()
            .env("LANG", locale)
            .env("LC_ALL", locale)
            .env("CLICOLOR_FORCE", "1")
            .arg("--help")
            .succeeds();

        let stdout = result.stdout_str();

        // Check for ANSI bold+underline codes around the usage header
        let expected_pattern =
            format!("\x1b[1m\x1b[4m{usage_word}:\x1b[0m");
        assert!(
            stdout.contains(&expected_pattern),
            "Expected bold+underline '{usage_word}:' in locale {locale}, got: {}",
            stdout
                .lines()
                .take(10)
                .collect::<Vec<_>>()
                .join("\\n")
        );
    }
}

#[test]
fn test_help_colors_disabled() {
    // Test that help messages don't have ANSI color codes when colors are disabled
    let test_cases = vec![
        ("en_US.UTF-8", "Usage"),
        ("fr_FR.UTF-8", "Usage"),
    ];

    for (locale, usage_word) in test_cases {
        let result = new_ucmd!()
            .env("LANG", locale)
            .env("LC_ALL", locale)
            .env("NO_COLOR", "1")
            .arg("--help")
            .succeeds();

        let stdout = result.stdout_str();

        // Check that we have the usage word but no ANSI codes
        assert!(stdout.contains(&format!("{usage_word}:")));
        assert!(
            !stdout.contains("\x1b["),
            "Found ANSI escape codes when colors should be disabled in locale {locale}"
        );
    }
}

#[test]
fn test_error_colors_enabled() {
    // Test that error messages have ANSI color codes when colors are forced
    let test_cases = vec![
        ("en_US.UTF-8", "error", "tip"),
        ("fr_FR.UTF-8", "error", "tip"),
    ];

    for (locale, error_word, tip_word) in test_cases {
        let result = new_ucmd!()
            .env("LANG", locale)
            .env("LC_ALL", locale)
            .env("CLICOLOR_FORCE", "1")
            .arg("--numerc") // Typo to trigger suggestion for --numeric-sort
            .fails();

        let stderr = result.stderr_str();

        // Check for colored error word (red)
        let colored_error = format!("\x1b[31m{error_word}\x1b[0m");
        assert!(
            stderr.contains(&colored_error),
            "Expected red '{error_word}' in locale {locale}, got: {}",
            stderr
                .lines()
                .take(5)
                .collect::<Vec<_>>()
                .join("\\n")
        );

        // Check for colored tip word (green)
        let colored_tip = format!("\x1b[32m{tip_word}\x1b[0m");
        assert!(
            stderr.contains(&colored_tip),
            "Expected green '{tip_word}' in locale {locale}, got: {}",
            stderr
                .lines()
                .take(5)
                .collect::<Vec<_>>()
                .join("\\n")
        );
    }
}

#[test]
fn test_error_colors_disabled() {
    // Test that error messages don't have ANSI color codes when colors are disabled
    let test_cases = vec![
        ("en_US.UTF-8", "error", "tip"),
        ("fr_FR.UTF-8", "error", "tip"),
    ];

    for (locale, error_word, tip_word) in test_cases {
        let result = new_ucmd!()
            .env("LANG", locale)
            .env("LC_ALL", locale)
            .env("NO_COLOR", "1")
            .arg("--numerc") // Typo to trigger suggestion for --numeric-sort
            .fails();

        let stderr = result.stderr_str();

        // Check that we have the error and tip words but no ANSI codes
        assert!(stderr.contains(error_word));
        assert!(stderr.contains(tip_word));
        assert!(
            !stderr.contains("\x1b["),
            "Found ANSI escape codes when colors should be disabled in locale {locale}"
        );
    }
}

#[test]
fn test_argument_suggestion_colors_enabled() {
    // Test that argument suggestions have colors
    let test_cases = vec![
        ("en_US.UTF-8", "tip", "--reverse"),
        ("fr_FR.UTF-8", "tip", "--reverse"),
    ];

    for (locale, _tip_word, suggestion) in test_cases {
        let result = new_ucmd!()
            .env("LANG", locale)
            .env("LC_ALL", locale)
            .env("CLICOLOR_FORCE", "1")
            .arg("--revrse") // Typo to trigger suggestion
            .fails();

        let stderr = result.stderr_str();

        // Check for colored invalid argument (yellow)
        let colored_invalid = "\x1b[33m--revrse\x1b[0m";
        assert!(
            stderr.contains(colored_invalid),
            "Expected yellow '--revrse' in locale {locale}, got: {}",
            stderr
                .lines()
                .take(10)
                .collect::<Vec<_>>()
                .join("\\n")
        );

        // Check for colored suggestion (green)
        let colored_suggestion =
            format!("\x1b[32m{suggestion}\x1b[0m");
        assert!(
            stderr.contains(&colored_suggestion),
            "Expected green '{suggestion}' in locale {locale}, got: {}",
            stderr
                .lines()
                .take(10)
                .collect::<Vec<_>>()
                .join("\\n")
        );
    }
}

#[test]
fn test_debug_key_annotations() {
    let ts = TestScenario::new("sort");
    let output = debug_key_annotation_output(&ts);

    assert_eq!(output, EXPECTED_DEBUG_KEY_ANNOTATION);
}

#[test]
fn test_debug_key_annotations_locale() {
    let ts = TestScenario::new("sort");

    if let Ok(locale_fr_utf8) = env::var("LOCALE_FR_UTF8")
        && locale_fr_utf8 != "none"
    {
        let probe = ts
            .ucmd()
            .args(&["-g", "--debug", "/dev/null"])
            .env("LC_NUMERIC", &locale_fr_utf8)
            .env("LC_MESSAGES", "C")
            .run();
        if probe
            .stderr_str()
            .contains("numbers use .*,.* as a decimal point")
        {
            let mut locale_output = String::new();
            locale_output.push_str(
                &ts.ucmd()
                   .env("LC_ALL", "C")
                   .args(&["--debug", "-k2g", "-k1b,1"])
                   .pipe_in("   1²---++3   1,234  Mi\n")
                   .succeeds()
                   .stdout_move_str(),
            );
            locale_output.push_str(
                &ts.ucmd()
                   .env("LC_ALL", &locale_fr_utf8)
                   .args(&["--debug", "-k2g", "-k1b,1"])
                   .pipe_in("   1²---++3   1,234  Mi\n")
                   .succeeds()
                   .stdout_move_str(),
            );
            locale_output.push_str(
                &ts.ucmd()
                   .env("LC_ALL", &locale_fr_utf8)
                   .args(&[
                       "--debug", "-k1,1n", "-k1,1g", "-k1,1h",
                       "-k2,2n", "-k2,2g", "-k2,2h", "-k3,3n",
                       "-k3,3g", "-k3,3h",
                   ])
                   .pipe_in("+1234 1234Gi 1,234M\n")
                   .succeeds()
                   .stdout_move_str(),
            );

            let normalized = locale_output
                .lines()
                .map(|line| {
                    if line.starts_with("^^ ") {
                        "^ no match for key".to_string()
                    } else {
                        line.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
                + "\n";

            assert_eq!(
                normalized,
                EXPECTED_DEBUG_KEY_ANNOTATION_LOCALE
            );
        }
    }
}

fn debug_key_annotation_output(ts: &TestScenario) -> String {
    let number = |input: &str| -> String {
        let mut out = String::new();
        for (idx, line) in input.split_terminator('\n').enumerate() {
            // build efficiently without collecting intermediary Strings
            writeln!(&mut out, "{}\t{line}", idx + 1).unwrap();
        }
        out
    };

    let run_sort = |args: &[&str], input: &str| -> String {
        ts.ucmd()
          .args(args)
          .pipe_in(input)
          .succeeds()
          .stdout_move_str()
    };

    let mut output = String::new();
    for mode in ["n", "h", "g"] {
        output.push_str(&run_sort(
            &["-s", &format!("-k2{mode}"), "--debug"],
            "1\n\n44\n33\n2\n",
        ));
        output.push_str(&run_sort(
            &["-s", &format!("-k1.3{mode}"), "--debug"],
            "1\n\n44\n33\n2\n",
        ));
        output.push_str(&run_sort(
            &["-s", &format!("-k1{mode}"), "--debug"],
            "1\n\n44\n33\n2\n",
        ));
        output.push_str(&run_sort(
            &["-s", "-k2g", "--debug"],
            &number("2\n\n1\n"),
        ));
    }

    output.push_str(&run_sort(
        &["-s", "-k1M", "--debug"],
        "FEB\n\nJAN\n",
    ));
    output.push_str(&run_sort(
        &["-s", "-k2,2M", "--debug"],
        "FEB\n\nJAN\n",
    ));
    output.push_str(&run_sort(
        &["-s", "-k1M", "--debug"],
        "FEB\nJAZZ\n\nJAN\n",
    ));
    output.push_str(&run_sort(
        &["-s", "-k2,2M", "--debug"],
        &number("FEB\nJAZZ\n\nJAN\n"),
    ));
    output.push_str(&run_sort(
        &["-s", "-k1M", "--debug"],
        "FEB\nJANZ\n\nJAN\n",
    ));
    output.push_str(&run_sort(
        &["-s", "-k2,2M", "--debug"],
        &number("FEB\nJANZ\n\nJAN\n"),
    ));

    output.push_str(&run_sort(
        &["-s", "-g", "--debug"],
        " 1.2ignore\n 1.1e4ignore\n",
    ));
    output.push_str(&run_sort(
        &["-s", "-d", "--debug"],
        "\tb\n\t\ta\n",
    ));
    output.push_str(&run_sort(&["-s", "-k2,2", "--debug"], "a\n\n"));
    output.push_str(&run_sort(&["-s", "-k1", "--debug"], "b\na\n"));
    output.push_str(&run_sort(
        &["-s", "--debug", "-k1,1h"],
        "-0\n1\n-2\n--Mi-1\n-3\n-0\n",
    ));
    output.push_str(&run_sort(&["-b", "--debug"], " 1\n1\n"));
    output.push_str(&run_sort(&["-s", "-b", "--debug"], " 1\n1\n"));
    output.push_str(&run_sort(&["--debug"], " 1\n1\n"));
    output.push_str(&run_sort(
        &["-s", "-k1n", "--debug"],
        "2,5\n2.4\n",
    ));
    output.push_str(&run_sort(
        &["-s", "-k1n", "--debug"],
        "2.,,3\n2.4\n",
    ));
    output.push_str(&run_sort(
        &["-s", "-k1n", "--debug"],
        "2,,3\n2.4\n",
    ));
    output.push_str(&run_sort(
        &["-s", "-n", "-z", "--debug"],
        concat!("1a\0", "2b\0"),
    ));

    let mut zero_mix = ts
        .ucmd()
        .args(&["-s", "-k2b,2", "--debug"])
        .pipe_in("\0\ta\n")
        .succeeds()
        .stdout_move_bytes();
    zero_mix.retain(|b| *b != 0);
    output.push_str(&String::from_utf8(zero_mix).unwrap());

    output.push_str(&run_sort(
        &["-s", "-k2.4b,2.3n", "--debug"],
        "A\tchr10\nB\tchr1\n",
    ));
    output.push_str(&run_sort(
        &["-s", "-k1.2b", "--debug"],
        "1 2\n1 3\n",
    ));

    output
}

const EXPECTED_DEBUG_KEY_ANNOTATION: &str = r"1
 ^ no match for key

^ no match for key
44
  ^ no match for key
33
  ^ no match for key
2
 ^ no match for key
1
 ^ no match for key

^ no match for key
44
  ^ no match for key
33
  ^ no match for key
2
 ^ no match for key

^ no match for key
1
_
2
_
33
__
44
__
2>
  ^ no match for key
3>1
  _
1>2
  _
1
 ^ no match for key

^ no match for key
44
  ^ no match for key
33
  ^ no match for key
2
 ^ no match for key
1
 ^ no match for key

^ no match for key
44
  ^ no match for key
33
  ^ no match for key
2
 ^ no match for key

^ no match for key
1
_
2
_
33
__
44
__
2>
  ^ no match for key
3>1
  _
1>2
  _
1
 ^ no match for key

^ no match for key
44
  ^ no match for key
33
  ^ no match for key
2
 ^ no match for key
1
 ^ no match for key

^ no match for key
44
  ^ no match for key
33
  ^ no match for key
2
 ^ no match for key

^ no match for key
1
_
2
_
33
__
44
__
2>
  ^ no match for key
3>1
  _
1>2
  _

^ no match for key
JAN
___
FEB
___
FEB
   ^ no match for key

^ no match for key
JAN
   ^ no match for key
JAZZ
^ no match for key

^ no match for key
JAN
___
FEB
___
2>JAZZ
  ^ no match for key
3>
  ^ no match for key
4>JAN
  ___
1>FEB
  ___

^ no match for key
JANZ
___
JAN
___
FEB
___
3>
  ^ no match for key
2>JANZ
  ___
4>JAN
  ___
1>FEB
  ___
 1.2ignore
 ___
 1.1e4ignore
 _____
>>a
___
>b
__
a
 ^ no match for key

^ no match for key
a
_
b
_
-3
__
-2
__
-0
__
--Mi-1
^ no match for key
-0
__
1
_
 1
 _
__
1
_
_
 1
 _
1
_
 1
__
1
_
2,5
_
2.4
___
2.,,3
__
2.4
___
2,,3
_
2.4
___
1a
_
2b
_
>a
 _
A>chr10
     ^ no match for key
B>chr1
     ^ no match for key
1 2
 __
1 3
 __
";

const EXPECTED_DEBUG_KEY_ANNOTATION_LOCALE: &str = r"   1²---++3   1,234  Mi
               _
   _________
________________________
   1²---++3   1,234  Mi
              _____
   ________
_______________________
+1234 1234Gi 1,234M
^ no match for key
_____
^ no match for key
      ____
      ____
      _____
             _____
             _____
             ______
___________________
";

#[test]
fn test_color_environment_variables() {
    // Test different color environment variable combinations
    let test_env_vars = vec![
        // Colors should be enabled
        (vec![("CLICOLOR_FORCE", "1")], true, "CLICOLOR_FORCE=1"),
        // Colors should be disabled
        (vec![("NO_COLOR", "1")], false, "NO_COLOR=1"),
        (
            vec![("NO_COLOR", "1"), ("CLICOLOR_FORCE", "1")],
            false,
            "NO_COLOR overrides CLICOLOR_FORCE",
        ),
    ];

    for (env_vars, should_have_colors, description) in test_env_vars
    {
        let mut cmd = new_ucmd!();
        cmd.env("LANG", "en_US.UTF-8");

        for (key, value) in env_vars {
            cmd.env(key, value);
        }

        let result = cmd.arg("--help").succeeds();
        let stdout = result.stdout_str();

        let has_ansi_codes = stdout.contains("\x1b[");
        assert_eq!(
            has_ansi_codes, should_have_colors,
            "Color test failed for {description}: expected colors={should_have_colors}, found ANSI codes={has_ansi_codes}"
        );
    }
}

#[test]
fn test_start_buffer() {
    // Test that a file with the exact same size as the start buffer is handled correctly
    const FILE_B: &[u8] = &[b'b'; 8_000];
    const FILE_A: &[u8] = b"aaa";

    let mut expected = FILE_A.to_vec();
    expected.push(b'\n');
    expected.extend_from_slice(FILE_B);
    expected.push(b'\n');

    let (at, mut ucmd) = at_and_ucmd!();

    at.write_bytes("b", FILE_B);
    at.write_bytes("a", FILE_A);

    ucmd.args(&["b", "a"])
        .succeeds()
        .stdout_only_bytes(&expected);
}

#[test]
fn test_locale_collation_c_locale() {
    // C locale uses byte order - this is deterministic and tests the fix for #9148
    // Accented characters (UTF-8 multibyte) sort after ASCII letters
    let input = "é\ne\nE\na\nA\nz\n";
    // C locale byte order: A=0x41, E=0x45, a=0x61, e=0x65, z=0x7A, é=0xC3 0xA9
    let expected = "A\nE\na\ne\nz\né\n";

    new_ucmd!()
        .env("LC_ALL", "C")
        .pipe_in(input)
        .succeeds()
        .stdout_is(expected);
}

#[test]
fn test_locale_collation_utf8() {
    // Test French UTF-8 locale handling - behavior depends on i18n-collator feature
    // With feature: locale-aware collation (é sorts near e)
    // Without feature: byte order (é after z, since 0xC3A9 > 0x7A)
    let input = "z\né\ne\na\n";

    let result = new_ucmd!()
        .env("LC_ALL", "fr_FR.UTF-8")
        .pipe_in(input)
        .succeeds();

    let output = result.stdout_str();
    let lines: Vec<&str> = output.lines().collect();

    assert_eq!(lines.len(), 4, "Expected 4 sorted lines");
    assert_eq!(lines[0], "a", "'a' (0x61) should always sort first");

    // Validate based on which collation mode is active
    if lines[3] == "é" {
        // Byte order mode: é (0xC3A9) > z (0x7A)
        assert_eq!(
            lines,
            vec!["a", "e", "z", "é"],
            "Byte order mode: expected a < e < z < é"
        );
    } else {
        // Locale collation mode: é sorts with base letter e
        assert_eq!(
            lines[3], "z",
            "Locale mode: 'z' should sort last"
        );
        let z_pos = lines
            .iter()
            .position(|&x| x == "z")
            .unwrap();
        let e_pos = lines
            .iter()
            .position(|&x| x == "e")
            .unwrap();
        let e_accent_pos = lines
            .iter()
            .position(|&x| x == "é")
            .unwrap();
        assert!(
            e_pos < z_pos && e_accent_pos < z_pos,
            "Locale mode: 'e' ({e_pos}) and 'é' ({e_accent_pos}) should sort before 'z' ({z_pos})"
        );
    }
}

#[test]
fn test_locale_interleaved_en_us_utf8() {
    // Test case for issue: locale-based collation support
    // In en_US.UTF-8, lowercase and uppercase letters should interleave
    // Expected: a, A, b, B (locale-aware)
    // Not: A, B, a, b (ASCII byte order)
    new_ucmd!()
        .env("LC_ALL", "en_US.UTF-8")
        .pipe_in("a\nA\nb\nB\n")
        .succeeds()
        .stdout_is("a\nA\nb\nB\n");
}

#[test]
fn test_locale_c_byte_order() {
    // Test case for issue: C locale should use ASCII byte order
    // In C locale: A < B < a < b (uppercase before lowercase)
    new_ucmd!()
        .env("LC_ALL", "C")
        .pipe_in("a\nA\nb\nB\n")
        .succeeds()
        .stdout_is("A\nB\na\nb\n");
}

#[test]
fn test_locale_posix_byte_order() {
    // POSIX locale should behave like C locale
    new_ucmd!()
        .env("LC_ALL", "POSIX")
        .pipe_in("a\nA\nb\nB\n")
        .succeeds()
        .stdout_is("A\nB\na\nb\n");
}

#[test]
fn test_locale_with_ignore_case_flag() {
    // When -f (ignore case) is used, the comparison uses custom_str_cmp
    // which converts to uppercase for comparison. With -f flag, all letters
    // are treated as equivalent regardless of case, so original order is preserved
    // for equal keys (stable sort behavior within equal elements).
    // Note: This may differ slightly from GNU in tie-breaking behavior.
    let result = new_ucmd!()
        .env("LC_ALL", "en_US.UTF-8")
        .arg("-f")
        .pipe_in("a\nA\nb\nB\n")
        .succeeds();

    // Verify that a/A come before b/B (case-insensitive grouping works)
    let output = result.stdout_str();
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(lines.len(), 4);
    // a and A should come before b and B
    let a_positions: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| **l == "a" || **l == "A")
        .map(|(i, _)| i)
        .collect();
    let b_positions: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| **l == "b" || **l == "B")
        .map(|(i, _)| i)
        .collect();
    assert!(
        a_positions
            .iter()
            .all(|&a| b_positions.iter().all(|&b| a < b)),
        "All 'a'/'A' should come before 'b'/'B' with -f flag"
    );
}

#[test]
fn test_locale_complex_utf8_sorting() {
    // More complex test with mixed case and special characters
    // In en_US.UTF-8, should respect locale collation rules
    // Locale collation is case-insensitive by default, with lowercase < uppercase for same base letter
    let input = "zebra\nApple\napple\nBanana\nbanana\nZebra\n";

    new_ucmd!()
        .env("LC_ALL", "en_US.UTF-8")
        .pipe_in(input)
        .succeeds()
        .stdout_is("apple\nApple\nbanana\nBanana\nzebra\nZebra\n");
}

#[test]
fn test_locale_posix_sort_debug_message() {
    new_ucmd!()
        .env("LC_ALL", "C")
        .arg("--debug")
        .pipe_in("a\nA\nb\nB\n")
        .succeeds()
        .stderr_contains(
            "text ordering performed using simple byte comparison",
        );
}

#[test]
fn test_locale_utf8_sort_debug_message() {
    new_ucmd!()
        .env("LC_ALL", "en_US.UTF-8")
        .arg("--debug")
        .pipe_in("a\nA\nb\nB\n")
        .succeeds()
        .stderr_contains("text ordering performed using ‘en_US.UTF-8’ sorting rules");
}

#[test]
fn test_locale_utf8_with_key_field() {
    // Regression test for issue #10909
    // Sort should not panic when using -k flag with UTF-8 locale
    // The bug occurred when rayon worker threads tried to access an uninitialized collator
    let input = "a b 5433 down data path1 path2 path3 path4 path5
c d 5435 down data path1 path2 path3 path4 path5
e f 5436 down data path1 path2 path3 path4 path5\n";

    new_ucmd!()
        .env("LANG", "en_US.utf8")
        .arg("-k3")
        .pipe_in(input)
        .succeeds()
        .stdout_is(input);
}

#[test]
fn test_empty_input_empty_output() {
    // check for inconsistency #11958
    let input = "test test test";
    let (at, mut ucmd) = at_and_ucmd!();

    at.write("file", input);

    ucmd.args(&["-o", "file"])
        .pipe_in("")
        .succeeds();
    assert_eq!(at.read("file"), "");
}

#[test]
fn test_consistent_sorting_with_i18n_collate() {
    // Regression test for issue #11980
    // Lexicographic fallback sorting for equal sorting keys for 01 and 0_1
    let expected_output = "0_1\n0_1\n01\n01\n02\n02\n";
    new_ucmd!()
        .env("LC_ALL", "en_US.UTF-8")
        .arg("fix_i18n_collate_inconsistency_1.txt")
        .arg("fix_i18n_collate_inconsistency_2.txt")
        .succeeds()
        .stdout_is(expected_output);

    let expected_output = "01\n01\n02\n02\n0_1\n0_1\n";
    new_ucmd!()
        .env("LC_ALL", "C")
        .arg("fix_i18n_collate_inconsistency_1.txt")
        .arg("fix_i18n_collate_inconsistency_2.txt")
        .succeeds()
        .stdout_is(expected_output);
}

#[test]
fn test_merge_locale_collation() {
    // `sort -m` compares lines lazily with the collator instead of precomputed
    // sort keys; the result must match what a full sort produces.
    let ts = TestScenario::new("sort");
    ts.fixtures
      .write("a.txt", "0_1\n01\napple\nbanana\nzebra\n");
    ts.fixtures
      .write("b.txt", "0_1\n01\nApple\nBanana\nZebra\n");
    ts.fixtures
      .write("single.txt", "apple\nApple\nbanana\nBanana\n");
    ts.fixtures
      .write("rev_a.txt", "zebra\nbanana\napple\n01\n0_1\n");
    ts.fixtures
      .write("rev_b.txt", "Zebra\nBanana\nApple\n01\n0_1\n");

    let cases: [(&[&str], &str); 4] = [
        (
            &["-m", "a.txt", "b.txt"],
            "0_1\n0_1\n01\n01\napple\nApple\nbanana\nBanana\nzebra\nZebra\n",
        ),
        (
            &["-m", "-u", "a.txt", "b.txt"],
            "0_1\n01\napple\nApple\nbanana\nBanana\nzebra\nZebra\n",
        ),
        (&["-m", "single.txt"], "apple\nApple\nbanana\nBanana\n"),
        (
            &["-m", "-r", "rev_a.txt", "rev_b.txt"],
            "Zebra\nzebra\nBanana\nbanana\nApple\napple\n01\n01\n0_1\n0_1\n",
        ),
    ];
    for (args, expected) in cases {
        ts.ucmd()
          .env("LC_ALL", "en_US.UTF-8")
          .args(args)
          .succeeds()
          .stdout_is(expected);
        // A full sort of the same input yields the same output.
        let sort_args: Vec<&str> = args
            .iter()
            .filter(|a| **a != "-m")
            .copied()
            .collect();
        ts.ucmd()
          .env("LC_ALL", "en_US.UTF-8")
          .args(&sort_args)
          .succeeds()
          .stdout_is(expected);
    }
}

#[test]
fn test_sort_locale_punctuation() {
    // Punctuation gets a distinguishing collation weight, so lines differing
    // only by punctuation sort in a stable order (issue #12542) and are never
    // merged by -u. This holds across the plain, explicit-key and stable paths,
    // and in both locales. The wildcard-domain case comes from dehydrated, which
    // relied on -u keeping a `*.domain.com` alias distinct from the bare domain.
    // (input, expected, [(locale, args)...])
    let cases = [
        (
            "file10\nfile-10\n",
            "file-10\nfile10\n",
            &[("en_US.UTF-8", &[][..]), ("C", &[][..])][..],
        ),
        (
            "EU\nE.U\nE-U\n",
            "E-U\nE.U\nEU\n",
            &[
                ("en_US.UTF-8", &["-u"][..]),
                ("C", &["-u"][..]),
                ("en_US.UTF-8", &["-u", "-k1,1"][..]),
                ("en_US.UTF-8", &["-s", "-k1,1"][..]),
            ][..],
        ),
        (
            "domain.com\n*.domain.com\ndomain.com\n",
            "*.domain.com\ndomain.com\n",
            &[("en_US.UTF-8", &["-u"][..]), ("C", &["-u"][..])][..],
        ),
    ];

    for (input, expected, runs) in cases {
        for (locale, args) in runs {
            new_ucmd!()
                .env("LC_ALL", *locale)
                .args(args)
                .pipe_in(input)
                .succeeds()
                .stdout_is(expected);
        }
    }
}

#[test]
fn test_locale_empty_env_vars_hungarian_lc_collate() {
    // Regression test for issue #11136
    let input = "gx\ngy\ngz\n";
    let output = "gx\ngz\ngy\n";

    let hungarian = "hu_HU.UTF-8";
    let env_vars_combos = [
        vec![("LC_ALL", ""), ("LC_COLLATE", hungarian)],
        vec![("LC_ALL", ""), ("LANG", hungarian)],
        vec![
            ("LC_ALL", ""),
            ("LC_COLLATE", ""),
            ("LANG", hungarian),
        ],
    ];

    for vars in env_vars_combos {
        new_ucmd!()
            .envs(vars)
            .pipe_in(input)
            .succeeds()
            .stdout_is(output);
    }

    // check that LC_ALL, LC_COLLATE, LANG being all empty implies
    // that locale falls back to C locale
    new_ucmd!()
        .env("LC_ALL", "")
        .env("LC_COLLATE", "")
        .env("LANG", "")
        .pipe_in(input)
        .succeeds()
        .stdout_is(input);
}

#[cfg(feature = "feat_diagnostics")]
mod diagnostics {
    use super::*;

    #[test]
    fn test_plain_message_when_stderr_is_not_a_terminal() {
        // The test harness pipes stderr, so the report must not appear.
        new_ucmd!()
            .args(&["-k2.3q", "/dev/null"])
            .fails_with_code(2)
            .stderr_only(
                "sort: stray character in field spec: invalid field specification '2.3q'\n",
            );
        new_ucmd!()
            .args(&["-S", "8zz", "/dev/null"])
            .fails_with_code(2)
            .stderr_only("sort: invalid suffix in --buffer-size argument '8zz'\n");
    }
}

// spell-checker:enable

#[rstest::rstest]
#[case(&["-k2,3"], "aa\n0aa\r\n", "0aa\r\naa\n")]
#[case(&["-k2,3"], "aa\n0aa\x0c\n", "0aa\x0c\naa\n")]
#[case(&["-d"], "a\rb\naab\n", "aab\na\rb\n")]
#[case(&["-d"], "a\x0cb\naab\n", "aab\na\x0cb\n")]
#[case(&["-n"], "\r4\na\n", "\r4\na\n")]
#[case(&["-n"], "\x0c4\na\n", "\x0c4\na\n")]
#[case(&["-z", "-k2"], "b\n1\0a\n2\0", "b\n1\0a\n2\0")]
#[case(&["-z", "-d"], "a\nb\0aab\0", "a\nb\0aab\0")]
#[case(&["-z", "-n"], "\n4\0a\0", "a\0\n4\0")]
fn test_control_whitespace(
    #[case] args: &[&str],
    #[case] input: &str,
    #[case] expected: &str,
) {
    new_ucmd!()
        .env("LC_ALL", "C")
        .args(args)
        .pipe_in(input)
        .succeeds()
        .stdout_only(expected);
}

#[test]
fn test_debug_incompatible_with_output() {
    let (at, mut ucmd) = at_and_ucmd!();
    ucmd.args(&["-o", "out", "--debug"])
        .fails_with_code(2)
        .stderr_only(
            "sort: options '-o --debug' are incompatible\n",
        );
    assert!(!at.file_exists("out"));
}

#[test]
fn test_debug_incompatible_with_check() {
    for (args, opt) in [
        (&["-c", "--debug"][..], "c"),
        (&["--debug", "--check=diagnose-first"], "c"),
        (&["-C", "--debug"], "C"),
        (&["--check=quiet", "--debug"], "C"),
        // reported before the other problems with -c
        (&["-c", "--debug", "-o", "out"], "c"),
        (&["-c", "--debug", "a", "b"], "c"),
    ] {
        new_ucmd!()
            .args(args)
            .fails_with_code(2)
            .stderr_only(format!(
                "sort: options '-{opt} --debug' are incompatible\n"
            ));
    }
}
