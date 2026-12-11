// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore (paths) atim sublink subwords azerty azeaze xcwww azeaz amaz azea qzerty tazerty tsublink testfile1 testfile2 filelist fpath testdir testfile
// spell-checker:ignore selfref ELOOP smallfile xstrtoumax

use uutests::util::TestScenario;

use uutests::{at_and_ucmd, new_ucmd, util_name};

const SUB_DIR: &str = "subdir/deeper";
const SUB_DEEPER_DIR: &str = "subdir/deeper/deeper_dir";
const SUB_DIR_LINKS: &str = "subdir/links";
const SUB_DIR_LINKS_DEEPER_SYM_DIR: &str = "subdir/links/deeper_dir";

const SUB_FILE: &str = "subdir/links/subwords.txt";

const SUB_LINK: &str = "subdir/links/sublink.txt";

#[test]
fn test_du_basics() {
    let ts = TestScenario::new(util_name!());

    let result = ts.ucmd().succeeds();

    du_basics(result.stdout_str());
}

fn du_basics(s: &str) {
    let answer = concat!(
    "0\t.\\subdir\\deeper\\deeper_dir\n",
    "0\t.\\subdir\\deeper\n",
    "8\t.\\subdir\\links\n",
    "8\t.\\subdir\n",
    "8\t.\n"
    );
    assert_eq!(s, answer);
}

#[test]
fn test_all_summarize() {
    new_ucmd!()
        .arg("-a")
        .arg("-s")
        .fails_with_code(1); //clap provided message
}

#[test]
fn test_invalid_arg() {
    new_ucmd!()
        .arg("--definitely-invalid")
        .fails_with_code(1);
}

#[test]
fn test_du_basics_subdir() {
    let ts = TestScenario::new(util_name!());

    let result = ts.ucmd().arg(SUB_DIR).succeeds();

    du_basics_subdir(result.stdout_str());
}

fn du_basics_subdir(s: &str) {
    assert_eq!(
        s,
        "0\tsubdir/deeper\\deeper_dir\n0\tsubdir/deeper\n"
    );
}

#[test]
fn test_du_invalid_size() {
    let args = &["block-size", "threshold"];
    let ts = TestScenario::new(util_name!());
    for s in args {
        ts.ucmd()
          .arg(format!("--{s}=1fb4t"))
          .arg("/tmp")
          .fails_with_code(1)
          .stderr_only(format!(
              "du: invalid suffix in --{s} argument '1fb4t'\n"
          ));
        ts.ucmd()
          .arg(format!("--{s}=x"))
          .arg("/tmp")
          .fails_with_code(1)
          .stderr_only(format!(
              "du: invalid --{s} argument 'x'\n"
          ));
        ts.ucmd()
          .arg(format!("--{s}=1Y"))
          .arg("/tmp")
          .fails_with_code(1)
          .stderr_only(format!(
              "du: --{s} argument '1Y' too large\n"
          ));
    }
}

#[test]
fn test_du_with_posixly_correct() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    let dir = "a";

    at.mkdir(dir);
    at.write(format!("{dir}/file"), "some content");

    let expected = ts
        .ucmd()
        .arg(dir)
        .arg("--block-size=512")
        .succeeds()
        .stdout_move_str();

    let result = ts
        .ucmd()
        .arg(dir)
        .env("POSIXLY_CORRECT", "1")
        .succeeds()
        .stdout_move_str();

    assert_eq!(expected, result);
}

#[test]
fn test_du_time_style_empty() {
    let ts = TestScenario::new(util_name!());
    ts.fixtures.mkdir("a");
    ts.ucmd()
      .args(&["--time", "--time-style=", "a"])
      .fails_with_code(1)
      .stderr_contains("du: invalid argument '' for 'time style'");
    ts.ucmd()
      .args(&["--time", "a"])
      .env("TIME_STYLE", "posix-")
      .fails_with_code(1)
      .stderr_contains("du: invalid argument '' for 'time style'");
}

#[test]
fn test_du_zero_env_block_size() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    let dir = "a";

    at.mkdir(dir);
    at.write(format!("{dir}/file"), "some content");

    let expected = ts
        .ucmd()
        .arg(dir)
        .arg("--block-size=1024")
        .succeeds()
        .stdout_move_str();

    let result = ts
        .ucmd()
        .arg(dir)
        .env("DU_BLOCK_SIZE", "0")
        .succeeds()
        .stdout_move_str();

    assert_eq!(expected, result);
}

#[test]
fn test_du_zero_env_block_size_hierarchy() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    let dir = "a";

    at.mkdir(dir);
    at.write(format!("{dir}/file"), "some content");

    let expected = ts
        .ucmd()
        .arg(dir)
        .arg("--block-size=1024")
        .succeeds()
        .stdout_move_str();

    let result1 = ts
        .ucmd()
        .arg(dir)
        .env("BLOCK_SIZE", "1")
        .env("DU_BLOCK_SIZE", "0")
        .succeeds()
        .stdout_move_str();

    let result2 = ts
        .ucmd()
        .arg(dir)
        .env("BLOCK_SIZE", "1")
        .env("BLOCKSIZE", "1")
        .env("DU_BLOCK_SIZE", "0")
        .succeeds()
        .stdout_move_str();

    assert_eq!(expected, result1);
    assert_eq!(expected, result2);
}

#[test]
fn test_du_env_block_size_hierarchy() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    let dir = "a";

    at.mkdir(dir);
    at.write(format!("{dir}/file"), "some content");

    let expected = ts
        .ucmd()
        .arg(dir)
        .arg("--block-size=1")
        .succeeds()
        .stdout_move_str();

    let result1 = ts
        .ucmd()
        .arg(dir)
        .env("BLOCK_SIZE", "0")
        .env("DU_BLOCK_SIZE", "1")
        .succeeds()
        .stdout_move_str();

    let result2 = ts
        .ucmd()
        .arg(dir)
        .env("BLOCK_SIZE", "1")
        .env("BLOCKSIZE", "0")
        .succeeds()
        .stdout_move_str();

    assert_eq!(expected, result1);
    assert_eq!(expected, result2);
}

#[test]
fn test_du_suffix_only_block_size() {
    let ts = TestScenario::new(util_name!());
    let file = "file";
    ts.fixtures.write(file, "x");

    for (arg, env, expected) in [
        (Some("-BM"), None, "1M"),
        (Some("-B1M"), None, "1"),
        (Some("-B'M"), None, "1M"),
        (Some("-B'1M"), None, "1"),
        (None, Some(("DU_BLOCK_SIZE", "M")), "1M"),
        (None, Some(("BLOCK_SIZE", "KB")), "1kB"),
        (None, Some(("BLOCKSIZE", "MiB")), "1MiB"),
        (None, Some(("DU_BLOCK_SIZE", "'KiB")), "1KiB"),
        (None, Some(("DU_BLOCK_SIZE", "'1KiB")), "1"),
        (None, Some(("DU_BLOCK_SIZE", "1M")), "1"),
    ] {
        let mut cmd = ts.ucmd();
        if let Some(arg) = arg {
            cmd.arg(arg);
        }
        if let Some((var, value)) = env {
            cmd.env(var, value);
        }
        cmd.arg("--apparent-size")
           .arg(file)
           .succeeds()
           .stdout_only(format!("{expected}\t{file}\n"));
    }
}

#[test]
fn test_du_block_size_locale_grouping() {
    let ts = TestScenario::new(util_name!());
    let file = "file";
    let fpath = ts.fixtures.plus(file);
    std::fs::File::create(&fpath)
        .expect("cannot create test file")
        .set_len(100_000_000)
        .expect("cannot set file size");

    for (block_size, expected) in
        [("'KiB", "97\u{202f}657KiB"), ("'1KiB", "97\u{202f}657")]
    {
        ts.ucmd()
          .arg("--apparent-size")
          .arg(format!("--block-size={block_size}"))
          .arg(file)
          .env("LC_ALL", "fr_FR.UTF-8")
          .succeeds()
          .stdout_only(format!("{expected}\t{file}\n"));
    }

    ts.ucmd()
      .arg("--apparent-size")
      .arg(file)
      .env("BLOCK_SIZE", "'KiB")
      .env("LC_ALL", "fr_FR.UTF-8")
      .succeeds()
      .stdout_only(format!("97\u{202f}657KiB\t{file}\n"));

    ts.ucmd()
      .arg("--apparent-size")
      .arg("--block-size='KiB")
      .arg(file)
      .env("LC_ALL", "fr_FR")
      .succeeds()
      .stdout_only_bytes(&b"97\xa0657KiB\tfile\n"[..]);
}

#[test]
fn test_du_binary_block_size() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    let dir = "a";

    at.mkdir(dir);
    let fpath = at.plus(format!("{dir}/file"));
    std::fs::File::create(&fpath)
        .expect("cannot create test file")
        .set_len(100_000)
        .expect("cannot set file size");

    let test_cases = [
        ("0b1", "1"),
        ("0b10100", "20"),
        ("0b1000000000", "512"),
        ("0b10K", "2K"),
    ];

    for (binary, decimal) in test_cases {
        let decimal = ts
            .ucmd()
            .arg(dir)
            .arg(format!("--block-size={decimal}"))
            .succeeds()
            .stdout_move_str();

        let binary = ts
            .ucmd()
            .arg(dir)
            .arg(format!("--block-size={binary}"))
            .succeeds()
            .stdout_move_str();

        assert_eq!(
            decimal, binary,
            "Binary {binary} should equal decimal {decimal}"
        );
    }
}

#[test]
fn test_du_binary_env_block_size() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    let dir = "a";

    at.mkdir(dir);
    let fpath = at.plus(format!("{dir}/file"));
    std::fs::File::create(&fpath)
        .expect("cannot create test file")
        .set_len(100_000)
        .expect("cannot set file size");

    let expected = ts
        .ucmd()
        .arg(dir)
        .arg("--block-size=1024")
        .succeeds()
        .stdout_move_str();

    let result = ts
        .ucmd()
        .arg(dir)
        .env("DU_BLOCK_SIZE", "0b10000000000")
        .succeeds()
        .stdout_move_str();

    assert_eq!(expected, result);
}

#[test]
fn test_du_invalid_binary_size() {
    let ts = TestScenario::new(util_name!());

    ts.ucmd()
      .arg("--block-size=0b123")
      .arg("/tmp")
      .fails_with_code(1)
      .stderr_only(
          "du: invalid suffix in --block-size argument '0b123'\n",
      );

    ts.ucmd()
      .arg("--threshold=0b123")
      .arg("/tmp")
      .fails_with_code(1)
      .stderr_only(
          "du: invalid suffix in --threshold argument '0b123'\n",
      );
}

#[test]
fn test_du_invalid_env_block_size_stops_lookup() {
    // When DU_BLOCK_SIZE is set but invalid, it should stop the lookup
    // and use the default block size — not fall through to BLOCK_SIZE.
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    let dir = "a";

    at.mkdir(dir);
    at.write(format!("{dir}/file"), "some content");

    let default_output = ts
        .ucmd()
        .arg(dir)
        .arg("--block-size=1024")
        .succeeds()
        .stdout_move_str();

    // Invalid DU_BLOCK_SIZE should use default (1024), not BLOCK_SIZE=1
    let result = ts
        .ucmd()
        .arg(dir)
        .env("DU_BLOCK_SIZE", "invalid")
        .env("BLOCK_SIZE", "1")
        .succeeds()
        .stdout_move_str();

    assert_eq!(default_output, result);

    // Empty DU_BLOCK_SIZE should also use default
    let result = ts
        .ucmd()
        .arg(dir)
        .env("DU_BLOCK_SIZE", "")
        .env("BLOCK_SIZE", "1")
        .succeeds()
        .stdout_move_str();

    assert_eq!(default_output, result);
}

#[test]
fn test_du_posixly_correct_default() {
    // With POSIXLY_CORRECT and no block size env vars, default is 512
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    let dir = "a";

    at.mkdir(dir);
    at.write(format!("{dir}/file"), "some content");

    let expected = ts
        .ucmd()
        .arg(dir)
        .arg("--block-size=512")
        .succeeds()
        .stdout_move_str();

    let result = ts
        .ucmd()
        .arg(dir)
        .env("POSIXLY_CORRECT", "1")
        .succeeds()
        .stdout_move_str();

    assert_eq!(expected, result);
}

#[test]
fn test_du_binary_edge_cases() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.write("foo", "test");

    ts.ucmd()
      .arg("-B0b")
      .arg("foo")
      .fails()
      .stderr_only("du: invalid --block-size argument '0b'\n");

    ts.ucmd()
      .arg("-B0B")
      .arg("foo")
      .fails()
      .stderr_only(
          "du: invalid suffix in --block-size argument '0B'\n",
      );

    ts.ucmd()
      .arg("--block-size=0b1111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111")
      .arg("foo")
      .fails_with_code(1)
      .stderr_contains("too large");
}

#[test]
fn test_du_non_existing_files() {
    new_ucmd!()
        .arg("non_existing_a")
        .arg("non_existing_b")
        .fails()
        .stderr_only(concat!(
        "du: cannot access 'non_existing_a': No such file or directory\n",
        "du: cannot access 'non_existing_b': No such file or directory\n"
        ));
}

#[test]
fn test_du_soft_link() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    // Create the directory and file structure explicitly for this test
    at.mkdir_all("subdir/links");
    at.write(
        "subdir/links/subwords.txt",
        &"hello world\n".repeat(100),
    );
    at.symlink_file(
        "subdir/links/subwords.txt",
        "subdir/links/sublink.txt",
    );

    let result = ts.ucmd().arg("subdir/links").succeeds();

    let s = result.stdout_str();
    println!("Output: {s}");

    // Helper closure to assert output matches one of the valid sizes
    let assert_valid_size = |output: &str, valid_sizes: &[&str]| {
        assert!(
            valid_sizes.contains(&output),
            "Expected one of {valid_sizes:?}, got {output}"
        );
    };

    {
        let valid_sizes = ["4\tsubdir/links\n", "8\tsubdir/links\n"];
        assert_valid_size(s, &valid_sizes);
    }

}

#[test]
fn test_du_hard_link() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.hard_link(SUB_FILE, SUB_LINK);

    let result = ts.ucmd().arg(SUB_DIR_LINKS).succeeds();

    // We do not double count hard links as the inodes are identical
    du_hard_link(result.stdout_str());
}

fn du_hard_link(s: &str) {
    assert_eq!(s, "8\tsubdir/links\n");
}

#[test]
fn test_du_d_flag() {
    let ts = TestScenario::new(util_name!());

    let result = ts.ucmd().arg("-d1").succeeds();

    du_d_flag(result.stdout_str());
}

fn du_d_flag(s: &str) {
    assert_eq!(s, "8\t.\\subdir\n8\t.\n");
}

#[test]
fn test_du_dereference() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.symlink_dir(SUB_DEEPER_DIR, SUB_DIR_LINKS_DEEPER_SYM_DIR);

    let result = ts
        .ucmd()
        .arg("-L")
        .arg(SUB_DIR_LINKS)
        .succeeds();

    du_dereference(result.stdout_str());
}

fn du_dereference(s: &str) {
    assert_eq!(s, "0\tsubdir/links\\deeper_dir\n8\tsubdir/links\n");
}

#[test]
fn test_du_inodes_basic() {
    let ts = TestScenario::new(util_name!());
    let result = ts.ucmd().arg("--inodes").succeeds();

    assert_eq!(
        result.stdout_str(),
        concat!(
        "2\t.\\subdir\\deeper\\deeper_dir\n",
        "4\t.\\subdir\\deeper\n",
        "3\t.\\subdir\\links\n",
        "8\t.\\subdir\n",
        "11\t.\n",
        )
    );
}

#[test]
fn test_du_inodes() {
    let ts = TestScenario::new(util_name!());

    ts.ucmd()
      .arg("--summarize")
      .arg("--inodes")
      .succeeds()
      .stdout_only("11\t.\n");

    let result = ts
        .ucmd()
        .arg("--separate-dirs")
        .arg("--inodes")
        .succeeds();

    result.stdout_contains("3\t.\\subdir\\links\n");

    result.stdout_contains("3\t.\n");

}

#[test]
fn test_du_inodes_with_count_links() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir("dir");
    at.touch("dir/file");
    at.hard_link("dir/file", "dir/hard_link_a");
    at.hard_link("dir/file", "dir/hard_link_b");

    // ensure the hard links are not counted without --count-links
    ts.ucmd()
      .arg("--inodes")
      .arg("dir")
      .succeeds()
      .stdout_is("2\tdir\n");

    for arg in ["-l", "--count-links"] {
        ts.ucmd()
          .arg("--inodes")
          .arg(arg)
          .arg("dir")
          .succeeds()
          .stdout_is("4\tdir\n");
    }
}

#[test]
fn test_du_inodes_with_count_links_all() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir("d");
    at.mkdir("d/d");
    at.touch("d/f");
    at.hard_link("d/f", "d/h");

    let result = ts
        .ucmd()
        .arg("--inodes")
        .arg("-al")
        .arg("d")
        .succeeds();
    result.no_stderr();

    let mut result_seq: Vec<String> = result
        .stdout_str()
        .split('\n')
        .filter(|x| !x.is_empty())
        .map(|x| x.parse().unwrap())
        .collect();
    result_seq.sort_unstable();

    assert_eq!(
        result_seq,
        ["1\td\\d", "1\td\\f", "1\td\\h", "4\td"]
    );

}

#[test]
fn test_du_count_links_hardlinks_separately() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir("dir");
    at.touch("dir/file");
    at.hard_link("dir/file", "dir/hard_link");

    let result_without_l = ts
        .ucmd()
        .arg("-b")
        .arg("dir")
        .succeeds();
    let size_without_l: u64 = result_without_l
        .stdout_str()
        .split('\t')
        .next()
        .unwrap()
        .trim()
        .parse()
        .unwrap();

    for arg in ["-l", "--count-links"] {
        let result_with_l = ts
            .ucmd()
            .arg("-b")
            .arg(arg)
            .arg("dir")
            .succeeds();
        let size_with_l: u64 = result_with_l
            .stdout_str()
            .split('\t')
            .next()
            .unwrap()
            .trim()
            .parse()
            .unwrap();

        assert!(
            size_with_l >= size_without_l,
            "With {arg}, size ({size_with_l}) should be >= size without -l ({size_without_l})"
        );
    }
}

#[test]
fn test_du_h_flag_empty_file() {
    new_ucmd!()
        .arg("-h")
        .arg("empty.txt")
        .succeeds()
        .stdout_only("0\tempty.txt\n");
}

#[test]
fn test_du_h_precision() {
    let test_cases = [
        (133_456_345, "128M"),
        (12 * 1024 * 1024, "12M"),
        (8500, "8.4K"),
    ];

    for &(test_len, expected_output) in &test_cases {
        let (at, mut ucmd) = at_and_ucmd!();

        let fpath = at.plus("test.txt");
        std::fs::File::create(&fpath)
            .expect("cannot create test file")
            .set_len(test_len)
            .expect("cannot truncate test len to size");
        ucmd.arg("-h")
            .arg("--apparent-size")
            .arg(&fpath)
            .succeeds()
            .stdout_only(format!(
                "{expected_output}\t{}\n",
                fpath.to_string_lossy()
            ));
    }
}

#[test]
fn test_du_h_locale_decimal_separator() {
    for (locale, expected) in
        [("fr_FR.UTF-8", "8,4K"), ("C", "8.4K")]
    {
        let (at, mut ucmd) = at_and_ucmd!();

        let fpath = at.plus("test.txt");
        std::fs::File::create(&fpath)
            .expect("cannot create test file")
            .set_len(8500)
            .expect("cannot truncate test len to size");
        ucmd.env("LC_ALL", locale)
            .arg("-h")
            .arg("--apparent-size")
            .arg(&fpath)
            .succeeds()
            .stdout_only(format!(
                "{expected}\t{}\n",
                fpath.to_string_lossy()
            ));
    }
}

#[allow(clippy::too_many_lines)]
#[cfg(feature = "touch")]
#[test]
fn test_du_time() {
    use regex::Regex;

    let ts = TestScenario::new(util_name!());

    // du --time formats the timestamp according to the local timezone. We set the TZ
    // environment variable to UTC in the commands below to ensure consistent outputs
    // and test results regardless of the timezone of the machine this test runs in.

    ts.ccmd("touch")
      .env("TZ", "UTC")
      .arg("-a")
      .arg("-t")
      .arg("201505150000")
      .arg("date_test")
      .succeeds();

    ts.ccmd("touch")
      .env("TZ", "UTC")
      .arg("-m")
      .arg("-t")
      .arg("201606160000")
      .arg("date_test")
      .succeeds();

    let result = ts
        .ucmd()
        .env("TZ", "UTC")
        .arg("--time")
        .arg("date_test")
        .succeeds();
    result.stdout_only("0\t2016-06-16 00:00\tdate_test\n");

    // long-iso (same as default)
    let result = ts
        .ucmd()
        .env("TZ", "UTC")
        .arg("--time")
        .arg("--time-style=long-iso")
        .arg("date_test")
        .succeeds();
    result.stdout_only("0\t2016-06-16 00:00\tdate_test\n");

    // full-iso
    let result = ts
        .ucmd()
        .env("TZ", "UTC")
        .arg("--time")
        .arg("--time-style=full-iso")
        .arg("date_test")
        .succeeds();
    result.stdout_only(
        "0\t2016-06-16 00:00:00.000000000 +0000\tdate_test\n",
    );

    // iso
    let result = ts
        .ucmd()
        .env("TZ", "UTC")
        .arg("--time")
        .arg("--time-style=iso")
        .arg("date_test")
        .succeeds();
    result.stdout_only("0\t2016-06-16\tdate_test\n");

    // custom +FORMAT
    let result = ts
        .ucmd()
        .env("TZ", "UTC")
        .arg("--time")
        .arg("--time-style=+%Y__%H")
        .arg("date_test")
        .succeeds();
    result.stdout_only("0\t2016__00\tdate_test\n");

    // ls has special handling for new line in format, du doesn't.
    let result = ts
        .ucmd()
        .env("TZ", "UTC")
        .arg("--time")
        .arg("--time-style=+%Y_\n_%H")
        .arg("date_test")
        .succeeds();
    result.stdout_only("0\t2016_\n_00\tdate_test\n");

    // Time style can also be setup from environment
    let result = ts
        .ucmd()
        .env("TZ", "UTC")
        .env("TIME_STYLE", "full-iso")
        .arg("--time")
        .arg("date_test")
        .succeeds();
    result.stdout_only(
        "0\t2016-06-16 00:00:00.000000000 +0000\tdate_test\n",
    );

    // For compatibility reason, we also allow posix- prefix.
    let result = ts
        .ucmd()
        .env("TZ", "UTC")
        .env("TIME_STYLE", "posix-full-iso")
        .arg("--time")
        .arg("date_test")
        .succeeds();
    result.stdout_only(
        "0\t2016-06-16 00:00:00.000000000 +0000\tdate_test\n",
    );

    // ... and we strip content after a new line
    let result = ts
        .ucmd()
        .env("TZ", "UTC")
        .env("TIME_STYLE", "+XXX\nYYY")
        .arg("--time")
        .arg("date_test")
        .succeeds();
    result.stdout_only("0\tXXX\tdate_test\n");

    // ... and we ignore "locale", fall back to full-iso.
    let result = ts
        .ucmd()
        .env("TZ", "UTC")
        .env("TIME_STYLE", "locale")
        .arg("--time")
        .arg("date_test")
        .succeeds();
    result.stdout_only("0\t2016-06-16 00:00\tdate_test\n");

    // Command line option takes precedence
    let result = ts
        .ucmd()
        .env("TZ", "UTC")
        .env("TIME_STYLE", "full-iso")
        .arg("--time")
        .arg("--time-style=iso")
        .arg("date_test")
        .succeeds();
    result.stdout_only("0\t2016-06-16\tdate_test\n");

    for argument in ["--time=atime", "--time=atim", "--time=a"] {
        let result = ts
            .ucmd()
            .env("TZ", "UTC")
            .arg(argument)
            .arg("date_test")
            .succeeds();
        result.stdout_only("0\t2015-05-15 00:00\tdate_test\n");
    }

    // Change (and birth) times can't be easily modified, so we just do a regex
    let re_change_birth =
        Regex::new(r"0\t[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}\tdate_test").unwrap();
    let result = ts
        .ucmd()
        .arg("--time=ctime")
        .arg("date_test")
        .succeeds();

    result.stdout_only("0\t???\tdate_test\n"); // ctime not supported on Windows
    if birth_supported() {
        let result = ts
            .ucmd()
            .arg("--time=birth")
            .arg("date_test")
            .succeeds();
        result.stdout_matches(&re_change_birth);
    }
}

#[cfg(feature = "touch")]
fn birth_supported() -> bool {
    let ts = TestScenario::new(util_name!());
    let m = match std::fs::metadata(&ts.fixtures.subdir) {
        Ok(m) => m,
        Err(e) => panic!("{e}"),
    };
    m.created().is_ok()
}

#[cfg(feature = "touch")]
#[test]
fn test_du_time_directory() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir("d");
    at.touch("d/old");

    ts.ccmd("touch")
      .env("TZ", "UTC")
      .arg("-m")
      .arg("-t")
      .arg("202001010000")
      .arg(at.plus("d/old"))
      .succeeds();

    at.touch("d/new");

    ts.ccmd("touch")
      .env("TZ", "UTC")
      .arg("-m")
      .arg("-t")
      .arg("202301010000")
      .arg(at.plus("d/new"))
      .succeeds();

    // Backdate dir mtime to 2019-01-01 so the aggregated max comes from a child
    ts.ccmd("touch")
      .env("TZ", "UTC")
      .arg("-m")
      .arg("-t")
      .arg("201901010000")
      .arg(at.plus("d"))
      .succeeds();

    let result = ts
        .ucmd()
        .env("TZ", "UTC")
        .arg("--time")
        .arg("d/old")
        .succeeds();

    result.stdout_only("0\t2020-01-01 00:00\td/old\n");

    let result = ts
        .ucmd()
        .env("TZ", "UTC")
        .arg("--time")
        .arg("d")
        .succeeds();
    let stdout = result.stdout_str();

    assert!(
        stdout.contains("2023-01-01 00:00"),
        "wrong time in: {stdout}"
    );
    assert!(stdout.contains("\td\n"), "missing dir entry: {stdout}");

    let result = ts
        .ucmd()
        .env("TZ", "UTC")
        .arg("--time")
        .arg("-a")
        .arg("d")
        .succeeds();
    let stdout = result.stdout_str();

    {
        assert!(
            stdout.contains("2020-01-01 00:00\td\\old\n"),
            "{stdout}"
        );
        assert!(
            stdout.contains("2023-01-01 00:00\td\\new\n"),
            "{stdout}"
        );
    }
    assert!(stdout.contains("2023-01-01 00:00\td\n"), "{stdout}");
}

#[cfg(feature = "touch")]
#[test]
fn test_du_time_directory_nested() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir_all("d/sub");
    at.touch("d/old");

    ts.ccmd("touch")
      .env("TZ", "UTC")
      .arg("-m")
      .arg("-t")
      .arg("202001010000")
      .arg(at.plus("d/old"))
      .succeeds();

    at.touch("d/sub/new");

    ts.ccmd("touch")
      .env("TZ", "UTC")
      .arg("-m")
      .arg("-t")
      .arg("202301010000")
      .arg(at.plus("d/sub/new"))
      .succeeds();

    // Backdate dir mtime to 2019-01-01 so the aggregated max comes from a child
    ts.ccmd("touch")
      .env("TZ", "UTC")
      .arg("-m")
      .arg("-t")
      .arg("201901010000")
      .arg(at.plus("d/sub"))
      .succeeds();

    ts.ccmd("touch")
      .env("TZ", "UTC")
      .arg("-m")
      .arg("-t")
      .arg("201901010000")
      .arg(at.plus("d"))
      .succeeds();

    // The root directory should show the max time from its subtree
    let result = ts
        .ucmd()
        .env("TZ", "UTC")
        .arg("--time")
        .arg("-a")
        .arg("d")
        .succeeds();
    let stdout = result.stdout_str();

    {
        assert!(
            stdout.contains("2020-01-01 00:00\td\\old\n"),
            "{stdout}"
        );
        assert!(
            stdout.contains("2023-01-01 00:00\td\\sub\\new\n"),
            "{stdout}"
        );
        assert!(
            stdout.contains("2023-01-01 00:00\td\\sub\n"),
            "{stdout}"
        );
    }
    assert!(stdout.contains("2023-01-01 00:00\td\n"), "{stdout}");
}

#[cfg(feature = "touch")]
#[test]
fn test_du_time_atime() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.touch("f");

    ts.ccmd("touch")
      .env("TZ", "UTC")
      .arg("-a")
      .arg("-t")
      .arg("202201010000")
      .arg(at.plus("f"))
      .succeeds();

    let result = ts
        .ucmd()
        .env("TZ", "UTC")
        .arg("--time=atime")
        .arg("f")
        .succeeds();
    result.stdout_only("0\t2022-01-01 00:00\tf\n");
}

#[cfg(feature = "touch")]
#[test]
fn test_du_time_unaffected_by_exclude() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir("d");
    at.touch("d/keep");
    at.touch("d/ignore");

    ts.ccmd("touch")
      .env("TZ", "UTC")
      .arg("-m")
      .arg("-t")
      .arg("202001010000")
      .arg(at.plus("d/keep"))
      .succeeds();

    ts.ccmd("touch")
      .env("TZ", "UTC")
      .arg("-m")
      .arg("-t")
      .arg("202301010000")
      .arg(at.plus("d/ignore"))
      .succeeds();

    // Backdate dir mtime to 2019-01-01 so the aggregated max comes from a child
    ts.ccmd("touch")
      .env("TZ", "UTC")
      .arg("-m")
      .arg("-t")
      .arg("201901010000")
      .arg(at.plus("d"))
      .succeeds();

    // Exclude "ignore" so the reported time for "d" should reflect only "keep"'s mtime
    let result = ts
        .ucmd()
        .env("TZ", "UTC")
        .arg("--time")
        .arg("--exclude=ignore")
        .arg("d")
        .succeeds();
    let stdout = result.stdout_str();

    assert!(
        stdout.contains("2020-01-01 00:00"),
        "wrong time in: {stdout}"
    );
    assert!(stdout.contains("\td\n"), "missing dir entry: {stdout}");
}

/// `du -S -c` still totals every directory. `--separate-dirs` only changes
/// the per-directory figure; the grand total keeps subdirectory usage.
#[test]
fn test_du_total_separate_dirs_includes_subdirectories() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir_all("d/sub");
    at.write("d/a.txt", "aaaaaaaa");
    at.write("d/sub/nested.txt", "bbbb");

    let sub = "d\\sub";

    let args = ["-b", "--separate-dirs", "--total", "d"];
    ts.ucmd()
      .args(&args)
      .succeeds()
      .stdout_only(format!("4\t{sub}\n8\td\n12\ttotal\n"));
    assert_du_matches_gnu(&ts, &args);

    // `--max-depth=0` hides the subdirectory line, but its bytes stay in the total.
    let args = ["-b", "-S", "-c", "-d", "0", "d"];
    ts.ucmd()
      .args(&args)
      .succeeds()
      .stdout_only("8\td\n12\ttotal\n");
    assert_du_matches_gnu(&ts, &args);

    // Without -S the top entry already includes the subdirectory, so the total
    // must not add it a second time.
    let args = ["-b", "--total", "d"];
    ts.ucmd()
      .args(&args)
      .succeeds()
      .stdout_only(format!("4\t{sub}\n12\td\n12\ttotal\n"));
    assert_du_matches_gnu(&ts, &args);

    // `-a` lists files, which are already counted in their directory.
    let args = ["-b", "-S", "-a", "-c", "d"];
    let result = ts.ucmd().args(&args).succeeds();
    let total = result
        .stdout_str()
        .lines()
        .next_back()
        .unwrap();
    assert_eq!(
        total,
        "12\ttotal",
        "file lines double-counted: {}",
        result.stdout_str()
    );
    assert_du_matches_gnu(&ts, &args);
}

/// Block size is applied to the summed byte count, not to each directory line.
#[test]
fn test_du_total_separate_dirs_block_size() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir_all("d/sub");
    at.write("d/a.txt", "aa");
    at.write("d/sub/nested.txt", "bb");

    let sub = "d\\sub";

    // ceil(2/3) = 1 per directory, ceil(4/3) = 2 for the total.
    let args = ["--apparent-size", "-B", "3", "-S", "-c", "d"];
    ts.ucmd()
      .args(&args)
      .succeeds()
      .stdout_only(format!("1\t{sub}\n1\td\n2\ttotal\n"));
    assert_du_matches_gnu(&ts, &args);
}

fn assert_du_matches_gnu(
    _ts: &TestScenario,
    _args: &[&str],
) {}

#[cfg(feature = "touch")]
#[test]
fn test_du_total_time_column() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir_all("d/sub");
    at.write("d/old.txt", "a");
    at.write("d/sub/new.txt", "b");

    for path in ["d/old.txt", "d", "d/sub"] {
        ts.ccmd("touch")
          .env("TZ", "UTC")
          .args(&["-m", "-t", "202001010000"])
          .arg(at.plus(path))
          .succeeds();
    }
    ts.ccmd("touch")
      .env("TZ", "UTC")
      .args(&["-m", "-t", "202403011800"])
      .arg(at.plus("d/sub/new.txt"))
      .succeeds();

    let sub = "d\\sub";

    let args = ["-b", "--time", "--total", "d"];
    ts.ucmd()
      .env("TZ", "UTC")
      .args(&args)
      .succeeds()
      .stdout_only(format!(
          "1\t2024-03-01 18:00\t{sub}\n2\t2024-03-01 18:00\td\n2\t2024-03-01 18:00\ttotal\n"
      ));
    assert_du_matches_gnu(&ts, &args);

    let args = ["-b", "--time", "--time-style=iso", "-c", "d"];
    ts.ucmd()
      .env("TZ", "UTC")
      .args(&args)
      .succeeds()
      .stdout_only(format!(
          "1\t2024-03-01\t{sub}\n2\t2024-03-01\td\n2\t2024-03-01\ttotal\n"
      ));
    assert_du_matches_gnu(&ts, &args);

    let args = ["-b", "--time", "--time-style=full-iso", "-c", "d"];
    ts.ucmd()
      .env("TZ", "UTC")
      .args(&args)
      .succeeds()
      .stdout_only(format!(
          "1\t2024-03-01 18:00:00.000000000 +0000\t{sub}\n\
             2\t2024-03-01 18:00:00.000000000 +0000\td\n\
             2\t2024-03-01 18:00:00.000000000 +0000\ttotal\n"
      ));
    assert_du_matches_gnu(&ts, &args);

    // -S keeps the subdirectory's newer mtime off the top line, but the total
    // still uses the newest time in the tree. `--max-depth=0` hides the sub line.
    let args = ["-b", "--time", "-S", "-c", "-d", "0", "d"];
    ts.ucmd()
      .env("TZ", "UTC")
      .args(&args)
      .succeeds()
      .stdout_only(
          "1\t2020-01-01 00:00\td\n2\t2024-03-01 18:00\ttotal\n",
      );
    assert_du_matches_gnu(&ts, &args);
}

#[cfg(feature = "touch")]
#[test]
fn test_du_total_time_atime_ctime() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.write("file", "z");
    ts.ccmd("touch")
      .env("TZ", "UTC")
      .args(&["-a", "-t", "201505150000"])
      .arg(at.plus("file"))
      .succeeds();
    ts.ccmd("touch")
      .env("TZ", "UTC")
      .args(&["-m", "-t", "201606160000"])
      .arg(at.plus("file"))
      .succeeds();

    let args = ["-b", "--time=atime", "--total", "file"];
    ts.ucmd()
      .env("TZ", "UTC")
      .args(&args)
      .succeeds()
      .stdout_only("1\t2015-05-15 00:00\tfile\n1\t2015-05-15 00:00\ttotal\n");
    assert_du_matches_gnu(&ts, &args);

    // ctime cannot be set from touch. The total line carries the same stamp.
    let args = ["-b", "--time=ctime", "-c", "file"];
    let result = ts
        .ucmd()
        .env("TZ", "UTC")
        .args(&args)
        .succeeds();

    result.stdout_only("1\t???\tfile\n1\t1970-01-01 00:00\ttotal\n");

}

#[cfg(feature = "touch")]
#[test]
fn test_du_total_time_before_epoch() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    // The file keeps its pre-1970 mtime. The total does not move backward.
    at.write("old", "x");
    ts.ccmd("touch")
      .env("TZ", "UTC")
      .args(&["-m", "-t", "196001011200"])
      .arg(at.plus("old"))
      .succeeds();
    let args = ["-b", "--time", "-c", "old"];
    ts.ucmd()
      .env("TZ", "UTC")
      .args(&args)
      .succeeds()
      .stdout_only(
          "1\t1960-01-01 12:00\told\n1\t1970-01-01 00:00\ttotal\n",
      );
    assert_du_matches_gnu(&ts, &args);

    // A path that cannot be statted still prints the epoch on the total line.
    ts.ucmd()
      .env("TZ", "UTC")
      .args(&["--time", "-c", "missing"])
      .fails()
      .stdout_is("0\t1970-01-01 00:00\ttotal\n")
      .stderr_contains("cannot access 'missing'");
}

#[test]
fn test_du_one_file_system() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    // Create the directory structure explicitly for this test
    at.mkdir_all("subdir/deeper/deeper_dir");
    at.write(
        "subdir/deeper/deeper_dir/deeper_words.txt",
        "hello world",
    );
    at.write("subdir/deeper/words.txt", "world");

    let result = ts
        .ucmd()
        .arg("-x")
        .arg("subdir/deeper")
        .succeeds();

    du_basics_subdir(result.stdout_str());
}

#[test]
fn test_du_threshold() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    // Create the directory structure explicitly for this test
    at.mkdir_all("subdir/links");
    at.mkdir_all("subdir/deeper/deeper_dir");
    // Create files with specific sizes to test threshold
    at.write("subdir/links/bigfile.txt", &"x".repeat(10000)); // ~10K file
    at.write("subdir/deeper/deeper_dir/smallfile.txt", "small"); // small file

    let threshold = "10K";

    ts.ucmd()
      .arg("--apparent-size")
      .arg(format!("--threshold={threshold}"))
      .succeeds()
      .stdout_contains("links")
      .stdout_does_not_contain("deeper_dir");

    ts.ucmd()
      .arg("--apparent-size")
      .arg(format!("--threshold=-{threshold}"))
      .succeeds()
      .stdout_does_not_contain("links")
      .stdout_contains("deeper_dir");
}

#[test]
fn test_du_binary_threshold() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir_all("subdir/links");
    at.mkdir_all("subdir/deeper/deeper_dir");
    at.write("subdir/links/bigfile.txt", &"x".repeat(10000));
    at.write("subdir/deeper/deeper_dir/smallfile.txt", "small");

    let threshold_bin = "0b10011100010000";

    ts.ucmd()
      .arg("--apparent-size")
      .arg(format!("--threshold={threshold_bin}"))
      .succeeds()
      .stdout_contains("links")
      .stdout_does_not_contain("deeper_dir");
}

#[test]
fn test_du_invalid_threshold() {
    let ts = TestScenario::new(util_name!());

    let threshold = "-0";

    ts.ucmd()
      .arg(format!("--threshold={threshold}"))
      .fails();
}

/// GNU du hands `--threshold` to `xstrtoumax` without trimming, so a padded
/// value is rejected rather than read as the size it surrounds.
#[test]
fn test_du_threshold_with_leading_whitespace() {
    new_ucmd!()
        .arg("--threshold=  -1K")
        .fails()
        .stderr_only("du: invalid --threshold argument '  -1K'\n");
}

#[test]
fn test_du_threshold_error_handling() {
    // Test missing threshold value
    new_ucmd!()
        .arg("--threshold")
        .fails()
        .stderr_contains(
            "error: a value is required for '--threshold <SIZE>' but none was supplied",
        )
        .stderr_contains("For more information, try '--help'.");
}

#[test]
fn test_du_apparent_size() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.mkdir_all("a/b");

    at.write("a/b/file1", "foo");
    at.write("a/b/file2", "foobar");

    let result = ucmd
        .args(&["--apparent-size", "--all", "a"])
        .succeeds();

    {
        result.stdout_contains_line("1\ta\\b\\file2");
        result.stdout_contains_line("1\ta\\b\\file1");
        result.stdout_contains_line("1\ta\\b");
        result.stdout_contains_line("1\ta");
    }
}

#[test]
fn test_du_bytes() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.mkdir_all("a/b");

    at.write("a/b/file1", "foo");
    at.write("a/b/file2", "foobar");

    let result = ucmd
        .args(&["--bytes", "--all", "a"])
        .succeeds();

    {
        result.stdout_contains_line("6\ta\\b\\file2");
        result.stdout_contains_line("3\ta\\b\\file1");
        result.stdout_contains_line("9\ta\\b");
        result.stdout_contains_line("9\ta");
    }
}

#[test]
fn test_du_exclude() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.symlink_dir(SUB_DEEPER_DIR, SUB_DIR_LINKS_DEEPER_SYM_DIR);
    at.mkdir_all(SUB_DIR_LINKS);

    ts.ucmd()
      .arg("--exclude=subdir")
      .arg(SUB_DEEPER_DIR)
      .succeeds()
      .stdout_contains("subdir/deeper/deeper_dir");
    ts.ucmd()
      .arg("--exclude=subdir")
      .arg("subdir")
      .succeeds()
      .no_output();
    ts.ucmd()
      .arg("--exclude=subdir")
      .arg("--verbose")
      .arg("subdir")
      .succeeds()
      .stdout_contains("'subdir' ignored");
}

#[test]
// Disable on Windows because we are looking for /
// And the tests would be more complex if we have to support \ too
#[test]
// Disable on Windows because we are looking for /
// And the tests would be more complex if we have to support \ too
#[test]
// Disable on Windows because we are looking for /
// And the tests would be more complex if we have to support \ too
#[test]
fn test_du_exclude_several_components() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir_all("a/b/c");
    at.mkdir_all("a/x/y");
    at.mkdir_all("a/u/y");

    // Exact match
    let result = ts
        .ucmd()
        .arg("--exclude=a/u")
        .arg("--exclude=a/b")
        .arg("a")
        .succeeds();
    assert!(!result.stdout_str().contains("a/u"));
    assert!(!result.stdout_str().contains("a/b"));
}

#[test]
fn test_du_exclude_invalid_syntax() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir_all("azerty/xcwww/azeaze");

    ts.ucmd()
      .arg("--exclude=a[ze")
      .arg("azerty")
      .fails()
      .stderr_contains("du: Invalid exclude syntax");
}

#[test]
fn test_du_option_values_starting_with_hyphen() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir("dir");
    at.write("dir/-skip", "content");
    at.write("dir/keep", "content");
    at.write("-patterns", "-skip\n");
    at.write("-list", "dir/keep\0");

    ts.ucmd()
      .args(&["-a", "--exclude", "-skip", "dir"])
      .succeeds()
      .stdout_contains("keep")
      .stdout_does_not_contain("-skip");

    ts.ucmd()
      .args(&["-a", "-X", "-patterns", "dir"])
      .succeeds()
      .stdout_contains("keep")
      .stdout_does_not_contain("-skip");

    ts.ucmd()
      .args(&["--files0-from", "-list"])
      .succeeds()
      .stdout_contains("keep");
}

#[test]
fn test_du_exclude_from_nonexistent_file() {
    new_ucmd!()
        .arg("--exclude-from=nonexistent-file")
        .fails()
        .stderr_contains("du: No such file or directory");
}

#[test]
fn test_du_exclude_from_stdin() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir_all("d/skip");
    at.write("d/a", "x");
    at.write("d/skip/b", "y");
    ucmd.args(&["--inodes", "-X", "-", "d"])
        .pipe_in("skip\n")
        .succeeds()
        .stdout_only("2\td\n");
}

#[test]
// Disable on Windows because of different path separators and handling of null characters
#[test]
fn test_du_files0_from_ignore_duplicate_file_names() {
    // The same file listed twice is counted once via inode tracking.
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    let file = "testfile";

    at.touch(file);
    at.write("filelist", &format!("{file}\0{file}\0"));

    ts.ucmd()
      .arg("--files0-from=filelist")
      .succeeds()
      .stdout_is(format!("0\t{file}\n"));
}

#[test]
fn test_du_files0_from_duplicate_file_names_with_count_links() {
    // With -l the inode dedup is disabled, so a repeated name is listed each time.
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    let file = "testfile";

    at.touch(file);
    at.write("filelist", &format!("{file}\0{file}\0"));

    ts.ucmd()
      .arg("-l")
      .arg("--files0-from=filelist")
      .succeeds()
      .stdout_is(format!("0\t{file}\n0\t{file}\n"));
}

#[test]
fn test_du_files0_from_missing_file_listed_twice() {
    // A missing file listed twice must be reported each time, not deduplicated.
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.write("filelist", "missing\0missing\0");

    ts.ucmd()
      .arg("--files0-from=filelist")
      .fails_with_code(1)
      .stderr_only(
          "du: cannot access 'missing': No such file or directory\n\
             du: cannot access 'missing': No such file or directory\n",
      );
}

#[test]
fn test_du_files0_from_with_invalid_zero_length_file_names() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.touch("testfile");

    at.write("filelist", "\0testfile\0\0");

    ts.ucmd()
      .arg("--files0-from=filelist")
      .fails_with_code(1)
      .stdout_contains("testfile")
      .stderr_contains("filelist:1: invalid zero-length file name")
      .stderr_contains(
          "filelist:3: invalid zero-length file name",
      );
}

#[test]
fn test_du_files0_from_stdin() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.write("testfile1", "content1");
    at.write("testfile2", "content2");

    let input = "testfile1\0testfile2\0";

    ts.ucmd()
      .arg("--files0-from=-")
      .pipe_in(input)
      .succeeds()
      .stdout_contains("testfile1")
      .stdout_contains("testfile2");
}

#[test]
fn test_du_files0_from_stdin_ignore_duplicate_file_names() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    let file = "testfile";

    at.touch(file);

    let input = format!("{file}\0{file}");

    ts.ucmd()
      .arg("--files0-from=-")
      .pipe_in(input)
      .succeeds()
      .stdout_is(format!("0\t{file}\n"));
}

#[test]
fn test_du_files0_from_stdin_with_invalid_zero_length_file_names() {
    new_ucmd!()
        .arg("--files0-from=-")
        .pipe_in("\0\0")
        .fails_with_code(1)
        .stderr_contains("-:1: invalid zero-length file name")
        .stderr_contains("-:2: invalid zero-length file name");
}

#[test]
fn test_du_files0_from_stdin_with_stdin_as_input() {
    new_ucmd!()
        .arg("--files0-from=-")
        .pipe_in("-")
        .fails_with_code(1)
        .stderr_is(
            "du: when reading file names from standard input, no file name of '-' allowed\n",
        );
}

#[test]
fn test_du_files0_from_dir() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir("dir");

    let result = ts
        .ucmd()
        .arg("--files0-from=dir")
        .fails();
    assert_eq!(
        result.stderr_str(),
        "du: dir: read error: Is a directory\n"
    );
}

#[test]
fn test_du_files0_from_combined() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir("dir");

    let result = ts
        .ucmd()
        .arg("--files0-from=-")
        .arg("foo")
        .fails();
    let stderr = result.stderr_str();

    assert!(stderr.contains(
        "file operands cannot be combined with --files0-from"
    ));
}

#[test]
fn test_invalid_time_style() {
    let ts = TestScenario::new(util_name!());
    ts.ucmd()
      .arg("-s")
      .arg("--time-style=banana")
      .succeeds()
      .stdout_does_not_contain(
          "du: invalid argument 'banana' for 'time style'",
      );
}

#[test]
fn test_human_size() {
    use std::fs::File;

    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    let dir = at.plus_as_string("d");
    at.mkdir(&dir);

    for i in 1..=1023 {
        let file_path = format!("{dir}/file{i}");
        File::create(&file_path).expect("Failed to create file");
    }

    ts.ucmd()
      .arg("--inodes")
      .arg("-h")
      .arg(&dir)
      .succeeds()
      .stdout_contains(format!("1.0K	{dir}"));
}

#[test]
fn test_du_deduplicated_input_args() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir("d");
    at.mkdir("d/d");
    at.touch("d/f");
    at.hard_link("d/f", "d/h");

    let result = ts
        .ucmd()
        .arg("--inodes")
        .arg("d")
        .arg("d")
        .arg("d")
        .succeeds();
    result.no_stderr();

    let result_seq: Vec<String> = result
        .stdout_str()
        .lines()
        .map(|x| x.parse().unwrap())
        .collect();

    assert_eq!(result_seq, ["1\td\\d", "3\td"]);

}

#[test]
fn test_du_no_deduplicated_input_args() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir("d");
    at.touch("d/d");

    let result = ts
        .ucmd()
        .arg("--inodes")
        .arg("-l")
        .arg("d")
        .arg("d")
        .arg("d")
        .succeeds();
    result.no_stderr();

    let result_seq: Vec<String> = result
        .stdout_str()
        .lines()
        .map(|x| x.parse().unwrap())
        .collect();
    assert_eq!(result_seq, ["2\td", "2\td", "2\td"]);
}

#[test]
fn test_du_blocksize_zero_do_not_panic() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.write("foo", "some content");
    for block_size in ["0", "00", "000", "0x0", "0b0"] {
        ts.ucmd()
          .arg(format!("-B{block_size}"))
          .arg("foo")
          .fails()
          .stderr_only(format!(
              "du: invalid --block-size argument '{block_size}'\n"
          ));
    }
}

#[test]
fn test_du_inodes_blocksize_ineffective() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    let fpath = at.plus("test.txt");
    at.touch(fpath);
    for method in ["-B3", "--block-size=3", "-BM"] {
        // No warning
        ts.ucmd()
          .arg(method)
          .arg("--inodes")
          .arg("test.txt")
          .succeeds()
          .stdout_only("1\ttest.txt\n");
    }
    for method in ["--apparent-size", "-b"] {
        // A warning appears!
        ts.ucmd()
          .arg(method)
          .arg("--inodes")
          .arg("test.txt")
          .succeeds()
          .stdout_is("1\ttest.txt\n")
          .stderr_is(
              "du: warning: options --apparent-size and -b are ineffective with --inodes\n",
          );
    }
}

#[test]
fn test_du_inodes_total_text() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir_all("d/d");

    let result = ts
        .ucmd()
        .arg("--inodes")
        .arg("-c")
        .arg("d")
        .succeeds();

    let lines: Vec<&str> = result.stdout_str().lines().collect();

    assert_eq!(lines.len(), 3);

    let total_line = lines.last().unwrap();
    assert!(total_line.contains("total"));

    let parts: Vec<&str> = total_line.split('\t').collect();
    assert_eq!(parts.len(), 2);

    assert!(parts[0].parse::<u64>().is_ok());
}

#[test]
fn test_du_threshold_no_suggested_values() {
    // tested by tests/du/threshold
    let ts = TestScenario::new(util_name!());

    let result = ts.ucmd().arg("--threshold").fails();
    assert!(
        !result
            .stderr_str()
            .contains("[possible values: ]")
    );
}

#[test]
fn test_block_size_args_override() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    let dir = "override_args_dir";
    let nested_dir = "override_args_dir/nested_dir";
    let nested_dir_2 = "override_args_dir/nested_dir_2";

    at.mkdir_all(nested_dir);
    at.mkdir_all(nested_dir_2);
    let fpath = at.plus(format!("{nested_dir}/file"));
    std::fs::File::create(fpath)
        .expect("cannot create test file")
        .set_len(100_000_000)
        .expect("cannot set file size");

    let fpath2 = at.plus(format!("{nested_dir}/file_2"));
    std::fs::File::create(fpath2)
        .expect("cannot create test file")
        .set_len(100_000_000)
        .expect("cannot set file size");

    let fpath = at.plus(format!("{nested_dir_2}/file_3"));
    std::fs::File::create(fpath)
        .expect("cannot create test file")
        .set_len(100_000)
        .expect("cannot set file size");

    let fpath2 = at.plus(format!("{nested_dir_2}/file_4"));
    std::fs::File::create(fpath2)
        .expect("cannot create test file")
        .set_len(100)
        .expect("cannot set file size");

    let test_cases = [
        (["-sk", "-m"], vec!["-sm"]),
        (["-sk", "-b"], vec!["-sb"]),
        (["-sm", "-k"], vec!["-sk"]),
        (["-sk", "--si"], vec!["-s", "--si"]),
        (["-sk", "-h"], vec!["-s", "-h"]),
        (
            ["-sm", "--block-size=128"],
            vec!["-s", "--block-size=128"],
        ),
        (["--block-size=128", "-b"], vec!["-b"]),
        (["--si", "-b"], vec!["-b"]),
        (["-h", "-b"], vec!["-b"]),
    ];

    for (idx, (overwriting_args, expected)) in
        test_cases.into_iter().enumerate()
    {
        let overridden_args = ts
            .ucmd()
            .arg(dir)
            .args(&overwriting_args)
            .succeeds()
            .stdout_move_str();

        let single_args = ts
            .ucmd()
            .arg(dir)
            .args(&expected)
            .succeeds()
            .stdout_move_str();

        assert_eq!(
            overridden_args, single_args,
            "The last argument of m, k and b should overwrite. Run: {idx}"
        );
    }
}

#[test]
fn test_block_override_b_still_has_apparent_size() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    let dir = "override_args_dir";
    let nested_dir = "override_args_dir/nested_dir";

    at.mkdir_all(nested_dir);
    let fpath = at.plus(format!("{nested_dir}/file"));
    std::fs::File::create(fpath)
        .expect("cannot create test file")
        .set_len(100_000_000)
        .expect("cannot set file size");

    let fpath2 = at.plus(format!("{nested_dir}/file_2"));
    std::fs::File::create(fpath2)
        .expect("cannot create test file")
        .set_len(100_000_000)
        .expect("cannot set file size");

    let test_cases = [
        (["-b", "-m"], ["-m", "--apparent-size"]),
        (["-b", "-k"], ["-k", "--apparent-size"]),
        (["-b", "--si"], ["--si", "--apparent-size"]),
        (["-b", "-h"], ["-h", "--apparent-size"]),
        (
            ["-b", "--block-size=128"],
            ["--block-size=128", "--apparent-size"],
        ),
    ];

    for (idx, (overwriting_args, expected)) in
        test_cases.into_iter().enumerate()
    {
        let overridden_args = ts
            .ucmd()
            .arg(dir)
            .args(&overwriting_args)
            .succeeds()
            .stdout_move_str();

        let single_args = ts
            .ucmd()
            .arg(dir)
            .args(&expected)
            .succeeds()
            .stdout_move_str();

        assert_eq!(
            overridden_args, single_args,
            "Overwriting the b flag should still leave --apparent-size active. Run: {idx}"
        );
    }
}

#[test]
fn test_overriding_block_size_arg_with_invalid_value_still_errors() {
    new_ucmd!()
        .args(&["--block-size=abc", "-m"])
        .fails_with_code(1)
        .stderr_contains("invalid --block-size argument 'abc'");
    new_ucmd!()
        .args(&["--block-size=abc", "-k"])
        .fails_with_code(1)
        .stderr_contains("invalid --block-size argument 'abc'");
    new_ucmd!()
        .args(&["--block-size=abc", "-b"])
        .fails_with_code(1)
        .stderr_contains("invalid --block-size argument 'abc'");
    new_ucmd!()
        .args(&["--block-size=abc", "-h"])
        .fails_with_code(1)
        .stderr_contains("invalid --block-size argument 'abc'");
    new_ucmd!()
        .args(&["--block-size=abc", "--si"])
        .fails_with_code(1)
        .stderr_contains("invalid --block-size argument 'abc'");
}

#[test]
fn test_du_repeated_h() {
    new_ucmd!()
        .args(&["-s", "-h", "-h"])
        .succeeds();
}

#[test]
fn test_du_repeated_a() {
    new_ucmd!()
        .args(&["-a", "-a"])
        .succeeds();
}

#[test]
fn test_du_repeated_apparent_size() {
    new_ucmd!()
        .args(&["-s", "-A", "-A"])
        .succeeds()
        .stdout_only("6\t.\n");
}

#[test]
fn test_du_repeated_block_size() {
    new_ucmd!()
        .args(&["-s", "-B", "100", "-B", "100"])
        .succeeds();
}

#[test]
fn test_du_repeated_b() {
    new_ucmd!()
        .args(&["-s", "-b", "-b"])
        .succeeds()
        .stdout_only("5148\t.\n");
}

#[test]
fn test_du_repeated_c() {
    new_ucmd!()
        .args(&["-s", "-c", "-c"])
        .succeeds();
}

#[test]
fn test_du_repeated_d() {
    new_ucmd!()
        .args(&["-d", "2", "-d", "2"])
        .succeeds();
}

#[test]
fn test_du_repeated_inodes() {
    new_ucmd!()
        .args(&["-s", "--inodes", "--inodes"])
        .succeeds()
        .stdout_only("11\t.\n");
}

#[test]
fn test_du_repeated_k() {
    new_ucmd!()
        .args(&["-s", "-k", "-k"])
        .succeeds();
}

#[test]
fn test_du_repeated_l() {
    new_ucmd!()
        .args(&["-s", "-l", "-l"])
        .succeeds();
}

#[test]
fn test_du_repeated_dereference() {
    new_ucmd!()
        .args(&["-s", "-L", "-L"])
        .succeeds();
}

#[test]
fn test_du_repeated_dereference_args() {
    new_ucmd!()
        .args(&["-s", "-D", "-D"])
        .succeeds();
}

#[test]
fn test_du_repeated_no_dereference() {
    new_ucmd!()
        .args(&["-s", "-P", "-P"])
        .succeeds();
}

#[test]
fn test_du_repeated_m() {
    new_ucmd!()
        .args(&["-s", "-m", "-m"])
        .succeeds()
        .stdout_only("1\t.\n");
}

#[test]
fn test_du_repeated_0() {
    new_ucmd!()
        .args(&["-s", "-0", "-0"])
        .succeeds();
}

#[test]
fn test_du_repeated_separate_dirs() {
    new_ucmd!()
        .args(&["-s", "-S", "-S"])
        .succeeds();
}

#[test]
fn test_du_repeated_s() {
    new_ucmd!()
        .args(&["-s", "-s"])
        .succeeds();
}

#[test]
fn test_du_repeated_si() {
    new_ucmd!()
        .args(&["-s", "--si", "--si"])
        .succeeds();
}

#[test]
fn test_du_repeated_x() {
    new_ucmd!()
        .args(&["-s", "-x", "-x"])
        .succeeds();
}

#[test]
fn test_du_repeated_t() {
    new_ucmd!()
        .args(&["-s", "-t", "100", "-t", "100"])
        .succeeds();
}

#[test]
fn test_du_negative_max_depth_is_rejected() {
    // A negative depth must reach du's own parser instead of being taken for
    // an option by the argument parser.
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.mkdir("deep");
    at.mkdir("deep/deeper");

    for depth in ["-7", "-1"] {
        ts.ucmd()
          .args(&["-d", depth, "deep"])
          .fails_with_code(1)
          .no_stdout()
          .stderr_contains(format!(
              "du: invalid maximum depth '{depth}'"
          ));
    }

    ts.ucmd()
      .args(&["--max-depth=-3", "deep"])
      .fails_with_code(1)
      .no_stdout()
      .stderr_contains("du: invalid maximum depth '-3'");
}

#[test]
fn test_du_summarize_with_max_depth() {
    use uucore::display::Quotable;
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.mkdir("deep");
    at.mkdir("deep/deeper");

    // A depth of 0 is what -s means anyway: GNU only warns.
    for args in
        [&["-s", "--max-depth=0"][..], &["-d", "0", "-s"][..]]
    {
        ts.ucmd()
          .args(args)
          .arg("deep")
          .succeeds()
          .stdout_contains("deep")
          .stdout_does_not_contain("deeper")
          .stderr_is("du: warning: summarizing is the same as using --max-depth=0\n");
    }

    // Any other depth conflicts with -s.
    ts.ucmd()
      .args(&["-s", "--max-depth=1", "deep"])
      .fails_with_code(1)
      .no_stdout()
      .stderr_contains(format!(
          "du: summarizing conflicts with --max-depth={}\n",
          "1".maybe_quote()
      ));

    // An invalid depth is reported as such, -s or not.
    ts.ucmd()
      .args(&["-s", "--max-depth=abc", "deep"])
      .fails_with_code(1)
      .no_stdout()
      .stderr_contains("du: invalid maximum depth 'abc'");
}

#[test]
fn test_du_repeated_v() {
    new_ucmd!()
        .args(&["-s", "-v", "-v"])
        .succeeds();
}

#[test]
fn test_du_repeated_files0_from() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    // Set up the data for use with command 'du' and argument '--files0-from'.
    // File 'somefile' has to contain a list of NUL-terminated directory and
    // file names.
    at.mkdir("dir");
    at.write("dir/file2", "xyz");
    at.write("./somefile", "dir\0");

    ts.ucmd()
      .args(&[
          "-s",
          "--files0-from",
          "somefile",
          "--files0-from",
          "somefile",
      ])
      .succeeds();
}

#[test]
#[cfg(feature = "touch")]
fn test_du_repeated_time() {
    let ts = TestScenario::new(util_name!());

    // du --time formats the timestamp according to the local timezone. We set the TZ
    // environment variable to UTC in the commands below to ensure consistent outputs
    // and test results regardless of the timezone of the machine this test runs in.

    ts.ccmd("touch")
      .env("TZ", "UTC")
      .arg("-a")
      .arg("-t")
      .arg("201505150000")
      .arg("date_test")
      .succeeds();

    ts.ccmd("touch")
      .env("TZ", "UTC")
      .arg("-m")
      .arg("-t")
      .arg("201606160000")
      .arg("date_test")
      .succeeds();

    let result = ts
        .ucmd()
        .env("TZ", "UTC")
        .arg("--time")
        .arg("date_test")
        .arg("--time")
        .arg("date_test")
        .succeeds();
    result.stdout_only("0\t2016-06-16 00:00\tdate_test\n");
}

#[test]
#[cfg(feature = "touch")]
fn test_du_repeated_time_style() {
    let ts = TestScenario::new(util_name!());

    // du --time formats the timestamp according to the local timezone. We set the TZ
    // environment variable to UTC in the commands below to ensure consistent outputs
    // and test results regardless of the timezone of the machine this test runs in.

    ts.ccmd("touch")
      .env("TZ", "UTC")
      .arg("-a")
      .arg("-t")
      .arg("201505150000")
      .arg("date_test")
      .succeeds();

    ts.ccmd("touch")
      .env("TZ", "UTC")
      .arg("-m")
      .arg("-t")
      .arg("201606160000")
      .arg("date_test")
      .succeeds();

    // full-iso
    let result = ts
        .ucmd()
        .env("TZ", "UTC")
        .arg("--time")
        .arg("--time-style=full-iso")
        .arg("--time-style=full-iso")
        .arg("date_test")
        .succeeds();
    result.stdout_only(
        "0\t2016-06-16 00:00:00.000000000 +0000\tdate_test\n",
    );
}

#[cfg(feature = "feat_diagnostics")]
mod diagnostics {
    use super::*;

    #[test]
    fn test_plain_message_when_stderr_is_a_pipe() {
        new_ucmd!()
            .args(&["-B", "1fb"])
            .fails_with_code(1)
            .stderr_is("du: invalid suffix in --block-size argument '1fb'\n");
    }
}
