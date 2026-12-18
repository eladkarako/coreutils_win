// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore regfile parentdir

use rstest::rstest;
use uutests::util::{get_root_path, TestScenario};
use uutests::{at_and_ucmd, new_ucmd, path_concat, util_name};

static GIBBERISH: &str = "supercalifragilisticexpialidocious";

static NOT_A_DIRECTORY: &str = "The directory name is invalid.";

#[test]
fn test_no_args() {
    new_ucmd!()
        .fails_with_code(1)
        .no_stdout()
        .stderr_contains(
            "the following required arguments were not provided",
        ); // clap provided message
}

#[test]
fn test_invalid_arg() {
    new_ucmd!()
        .arg("--definitely-invalid")
        .fails_with_code(1);
}

#[test]
fn test_resolve() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.touch("foo");
    at.relative_symlink_file("foo", "bar");

    ucmd.arg("bar")
        .succeeds()
        .stdout_contains("foo\n");
}

#[test]
fn test_keeps_going_after_an_operand_that_cannot_be_read() {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;
    at.touch("foo");
    at.relative_symlink_file("foo", "bar");
    at.touch("baz");
    at.relative_symlink_file("baz", "qux");

    // GNU prints the links it could read and reports the failure through
    // the exit status only, so nothing about `nope` stops `qux`.
    scene
        .ucmd()
        .args(&["bar", "nope", "qux"])
        .fails_with_code(1)
        .stdout_is("foo\nbaz\n")
        .no_stderr();

    scene
        .ucmd()
        .args(&["-v", "bar", "nope", "qux"])
        .fails_with_code(1)
        .stdout_is("foo\nbaz\n")
        .stderr_contains("nope: No such file or directory");
}

#[test]
fn test_canonicalize_existing_keeps_going_after_a_missing_operand() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.touch("a");
    at.touch("c");
    let actual = ucmd
        .args(&["-e", "a", "b", "c"])
        .fails_with_code(1)
        .stdout_move_str();
    let expect = path_concat!(at.root_dir_resolved(), "a")
        + "\n"
        + &path_concat!(at.root_dir_resolved(), "c")
        + "\n";
    assert_eq!(actual, expect);
}

#[rstest]
#[case::canonicalize("-f")]
#[case::canonicalize_existing("-e")]
#[case::canonicalize_missing("-m")]
fn test_canonicalize_empty_operand(#[case] mode: &str) {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;
    at.mkdir("dir");
    let dir = path_concat!(at.root_dir_resolved(), "dir") + "\n";

    // An empty operand is a missing file, not the current directory, and
    // does not stop the operands after it.
    scene
        .ucmd()
        .args(&[mode, "", "dir"])
        .fails_with_code(1)
        .stdout_is(&dir)
        .no_stderr();

    let result = scene
        .ucmd()
        .args(&["-v", mode, "", "dir"])
        .fails_with_code(1);
    result.stdout_is(&dir);

    result.stderr_contains("readlink: '': ");
}

#[test]
fn test_canonicalize() {
    let (at, mut ucmd) = at_and_ucmd!();
    let actual = ucmd
        .arg("-f")
        .arg(".")
        .succeeds()
        .stdout_move_str();
    let expect = at.root_dir_resolved() + "\n";
    println!("actual: {actual:?}");
    println!("expect: {expect:?}");
    assert_eq!(actual, expect);
}

#[test]
fn test_canonicalize_existing() {
    let (at, mut ucmd) = at_and_ucmd!();
    let actual = ucmd
        .arg("-e")
        .arg(".")
        .succeeds()
        .stdout_move_str();
    let expect = at.root_dir_resolved() + "\n";
    println!("actual: {actual:?}");
    println!("expect: {expect:?}");
    assert_eq!(actual, expect);
}

#[test]
fn test_canonicalize_missing() {
    let (at, mut ucmd) = at_and_ucmd!();
    let actual = ucmd
        .arg("-m")
        .arg(GIBBERISH)
        .succeeds()
        .stdout_move_str();
    let expect =
        path_concat!(at.root_dir_resolved(), GIBBERISH) + "\n";
    println!("actual: {actual:?}");
    println!("expect: {expect:?}");
    assert_eq!(actual, expect);
}

#[test]
fn test_long_redirection_to_current_dir() {
    let (at, mut ucmd) = at_and_ucmd!();
    // Create a 256-character path to current directory
    let dir = path_concat!(".", ..128);
    let actual = ucmd
        .arg("-n")
        .arg("-m")
        .arg(dir)
        .succeeds()
        .stdout_move_str();
    let expect = at.root_dir_resolved();
    println!("actual: {actual:?}");
    println!("expect: {expect:?}");
    assert_eq!(actual, expect);
}

#[test]
fn test_long_redirection_to_root() {
    // Create a 255-character path to root
    let dir = path_concat!("..", ..85);
    let actual = new_ucmd!()
        .arg("-n")
        .arg("-m")
        .arg(dir)
        .succeeds()
        .stdout_move_str();
    let expect = get_root_path();
    println!("actual: {actual:?}");
    println!("expect: {expect:?}");
    assert_eq!(actual, expect);
}

#[test]
fn test_symlink_to_itself_verbose() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.relative_symlink_file("a", "a");
    ucmd.args(&["-ev", "a"])
        .fails_with_code(1)
        .stderr_contains("Too many levels of symbolic links");
}

#[test]
fn test_trailing_slash_regular_file() {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;
    at.touch("regfile");
    scene
        .ucmd()
        .args(&["-ev", "./regfile/"])
        .fails_with_code(1)
        .stderr_contains(NOT_A_DIRECTORY)
        .no_stdout();
    scene
        .ucmd()
        .args(&["-e", "./regfile"])
        .succeeds()
        .stdout_contains("regfile");
}

#[test]
fn test_trailing_slash_symlink_to_regular_file() {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;
    at.touch("regfile");
    at.relative_symlink_file("regfile", "link");
    scene
        .ucmd()
        .args(&["-ev", "./link/"])
        .fails_with_code(1)
        .stderr_contains(NOT_A_DIRECTORY)
        .no_stdout();
    scene
        .ucmd()
        .args(&["-e", "./link"])
        .succeeds()
        .stdout_contains("regfile");
    scene
        .ucmd()
        .args(&["-e", "./link/more"])
        .fails_with_code(1)
        .no_stdout();
}

#[test]
fn test_trailing_slash_directory() {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;
    at.mkdir("directory");
    for query in ["./directory", "./directory/"] {
        scene
            .ucmd()
            .args(&["-e", query])
            .succeeds()
            .stdout_contains("directory");
    }
}

#[test]
fn test_trailing_slash_symlink_to_directory() {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;
    at.mkdir("directory");
    at.relative_symlink_dir("directory", "link");
    for query in ["./link", "./link/"] {
        scene
            .ucmd()
            .args(&["-e", query])
            .succeeds()
            .stdout_contains("directory");
    }
    scene
        .ucmd()
        .args(&["-ev", "./link/more"])
        .fails_with_code(1)
        .stderr_contains("No such file or directory")
        .no_stdout();
}

#[test]
fn test_trailing_slash_symlink_to_missing() {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;
    at.mkdir("subdir");
    at.relative_symlink_file("missing", "link");
    at.relative_symlink_file("subdir/missing", "link2");
    for query in [
        "missing",
        "./missing/",
        "link",
        "./link/",
        "link/more",
        "link2",
        "./link2/",
        "link2/more",
    ] {
        scene
            .ucmd()
            .args(&["-ev", query])
            .fails_with_code(1)
            .stderr_contains("No such file or directory")
            .no_stdout();
    }
}

#[test]
fn test_canonicalize_trailing_slash_regfile() {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;
    at.touch("regfile");
    at.relative_symlink_file("regfile", "link1");
    for name in ["regfile", "link1"] {
        scene
            .ucmd()
            .args(&["-f", name])
            .succeeds()
            .stdout_contains("regfile");
        scene
            .ucmd()
            .args(&["-fv", &format!("./{name}/")])
            .fails_with_code(1)
            .stderr_contains(NOT_A_DIRECTORY)
            .no_stdout();
        scene
            .ucmd()
            .args(&["-fv", &format!("{name}/more")])
            .fails_with_code(1)
            .stderr_contains(NOT_A_DIRECTORY)
            .no_stdout();
        scene
            .ucmd()
            .args(&["-fv", &format!("./{name}/more/")])
            .fails_with_code(1)
            .stderr_contains(NOT_A_DIRECTORY)
            .no_stdout();
    }
}

#[test]
fn test_canonicalize_trailing_slash_subdir() {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;
    at.mkdir("subdir");
    at.relative_symlink_dir("subdir", "link2");
    for name in ["subdir", "link2"] {
        scene
            .ucmd()
            .args(&["-f", name])
            .succeeds()
            .stdout_contains("subdir");
        scene
            .ucmd()
            .args(&["-f", &format!("./{name}/")])
            .succeeds()
            .stdout_contains("subdir");
        scene
            .ucmd()
            .args(&["-f", &format!("{name}/more")])
            .succeeds()
            .stdout_contains(path_concat!("subdir", "more"));
        scene
            .ucmd()
            .args(&["-f", &format!("./{name}/more/")])
            .succeeds()
            .stdout_contains(path_concat!("subdir", "more"));
        scene
            .ucmd()
            .args(&["-f", &format!("{name}/more/more2")])
            .fails_with_code(1)
            .no_stdout();
        scene
            .ucmd()
            .args(&["-f", &format!("./{name}/more/more2/")])
            .fails_with_code(1)
            .no_stdout();
    }
}

#[test]
fn test_canonicalize_trailing_slash_missing() {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;
    at.relative_symlink_file("missing", "link3");
    for name in ["missing", "link3"] {
        scene
            .ucmd()
            .args(&["-f", name])
            .succeeds()
            .stdout_contains("missing");
        scene
            .ucmd()
            .args(&["-f", &format!("./{name}/")])
            .succeeds()
            .stdout_contains("missing");
        scene
            .ucmd()
            .args(&["-f", &format!("{name}/more")])
            .fails_with_code(1)
            .no_stdout();
        scene
            .ucmd()
            .args(&["-f", &format!("./{name}/more/")])
            .fails_with_code(1)
            .no_stdout();
    }
}

#[test]
fn test_canonicalize_trailing_slash_subdir_missing() {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;
    at.mkdir("subdir");
    at.relative_symlink_file("subdir/missing", "link4");
    for query in ["link4", "./link4/"] {
        scene
            .ucmd()
            .args(&["-f", query])
            .succeeds()
            .stdout_contains(path_concat!("subdir", "missing"));
    }
    for query in ["link4/more", "./link4/more/"] {
        scene
            .ucmd()
            .args(&["-f", query])
            .fails_with_code(1)
            .no_stdout();
    }
}

#[test]
fn test_canonicalize_trailing_slash_symlink_loop() {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;
    at.relative_symlink_file("link5", "link5");
    for query in ["link5", "./link5/", "link5/more", "./link5/more/"]
    {
        scene
            .ucmd()
            .args(&["-f", query])
            .fails_with_code(1)
            .no_stdout();
    }
}

#[test]
fn test_canonicalize_growing_symlink_loop() {
    // `link6 -> link6/more` grows the path on every expansion; it must fail
    // instead of looping forever.
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;
    at.relative_symlink_file("link6/more", "link6");
    for mode in ["-f", "-e", "-m"] {
        scene
            .ucmd()
            .args(&[mode, "link6"])
            .fails_with_code(1)
            .no_stdout();
    }
}

#[test]
fn test_verbose_or_silent() {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;
    at.touch("regfile");
    scene
        .ucmd()
        .arg("regfile")
        .fails_with_code(1)
        .no_output();
    scene
        .ucmd()
        .args(&["-v", "regfile"])
        .fails_with_code(1)
        .stderr_contains(
            scene
                .ucmd()
                .args(&["-vs", "regfile"])
                .fails_with_code(1)
                .no_output();
    scene
        .ucmd()
        .args(&["-sv", "regfile"])
        .fails_with_code(1)
        .stderr_contains(
}
