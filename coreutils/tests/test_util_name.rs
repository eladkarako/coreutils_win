// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore readelf

use uutests::util::TestScenario;

// Use the ctor attribute to run this function before any tests
#[ctor::ctor(unsafe)]
fn init() {
    uutests::util::set_default_tests_binary("coreutils");
    // Print for debugging
    eprintln!(
        "UUTESTS_BINARY_PATH={}",
        uutests::util::try_get_tests_binary()
            .unwrap_or("<not found>")
    );
}

// missing /proc/self/fd on Android?
#[rstest::rstest]
fn test_coreutils_help_ignore_args(
    #[values("--h", "--he", "--hel", "--help", "-h")] flag: &str
) {
    let scenario = TestScenario::new("help_ignoring_args");
    let output = std::process::Command::new(&scenario.bin_path)
        .arg(flag)
        .arg("---")
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("(multi-call binary)")
    );
}

#[rstest::rstest]
fn test_coreutils_help_near_misses(
    #[values("--", "--hell", "--helps", "--helpless")] flag: &str
) {
    let scenario = TestScenario::new("invalid_help");
    let output = std::process::Command::new(&scenario.bin_path)
        .arg(flag)
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains(&format!("unrecognized option '{flag}'"))
    );
}

#[test]
#[cfg(feature = "echo")]
fn test_coreutils_help_argument_is_forwarded() {
    TestScenario::new("echo")
        .ucmd()
        .arg("--hel")
        .succeeds()
        .stdout_only("--hel\n");
}

#[test]
#[cfg(feature = "ls")]
fn execution_phrase_double() {
    use std::process::Command;

    let scenario = TestScenario::new("ls");
    if !scenario.bin_path.exists() {
        println!(
            "Skipping test: Binary not found at {:?}",
            scenario.bin_path
        );
        return;
    }
    let output = Command::new(&scenario.bin_path)
        .arg("ls")
        .arg("--some-invalid-arg")
        .env("LANG", "en_US.UTF-8")
        .output()
        .unwrap();
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains(&"Usage: ls".to_string())
    );
}

#[test]
#[ignore = "Test assumes error upon non-UTF8"]
#[cfg(feature = "sort")]
fn util_name_double() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };

    let scenario = TestScenario::new("sort");
    if !scenario.bin_path.exists() {
        println!(
            "Skipping test: Binary not found at {:?}",
            scenario.bin_path
        );
        return;
    }
    let mut child = Command::new(&scenario.bin_path)
        .arg("sort")
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // input invalid utf8 to cause an error
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&[255])
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("sort: ")
    );
}

#[test]
// The exact set of permitted filenames depends on many factors. Non-UTF-8 strings
// work on very few platforms, but linux works, especially because it also increases
// the likelihood that a filesystem is being used that supports non-UTF-8 filenames.
#[test]
fn util_version() {
    use std::process::{Command, Stdio};

    let scenario = TestScenario::new("--version");
    if !scenario.bin_path.exists() {
        println!(
            "Skipping test: Binary not found at {:?}",
            scenario.bin_path
        );
        return;
    }
    for arg in ["-V", "--version"] {
        let child = Command::new(&scenario.bin_path)
            .arg(arg)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(output.stderr, b"");
        let output_str = String::from_utf8(output.stdout).unwrap();
        let ver = env!("CARGO_PKG_VERSION");
        assert_eq!(
            format!("coreutils {ver} (multi-call binary)\n"),
            output_str
        );
    }
}

#[test]
fn test_sorted_utils() {
    let s = TestScenario::new("list_sorted");
    let out = String::from_utf8(
        std::process::Command::new(&s.bin_path)
            .arg("--list")
            .output()
            .unwrap()
            .stdout,
    )
        .unwrap();
    assert!(
        out.lines()
           .filter(|s| !s.is_empty())
           .is_sorted()
    );
}

#[test]
#[cfg(all(feature = "echo", feature = "true", feature = "false"))]
fn coreutils_prog_option() {
    use std::process::Command;
    let scene = TestScenario::new("dispatch");
    let output = Command::new(&scene.bin_path)
        .args(["--coreutils-prog=echo", "hello", "world"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"hello world\n");
    assert!(output.stderr.is_empty());
    for (name, expected) in [("true", 0), ("false", 1)] {
        let output = Command::new(&scene.bin_path)
            .arg(format!("--coreutils-prog={name}"))
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(expected),
            "{name}: {output:?}"
        );
    }
    for name in ["missing_program", "", "--list", "--version"] {
        let output = Command::new(&scene.bin_path)
            .arg(format!("--coreutils-prog={name}"))
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(1),
            "{name}: {output:?}"
        );
        assert!(output.stdout.is_empty());
        let expected = if name.is_empty() {
            "coreutils: unknown program ''''\n".to_owned()
        } else {
            format!("coreutils: unknown program '{name}'\n")
        };
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            expected
        );
    }
}

#[test]
#[cfg(feature = "ls")]
fn coreutils_prog_diagnostics_use_selected_name() {
    let scene = TestScenario::new("dispatch");
    let output = std::process::Command::new(&scene.bin_path)
        .args([
            "--coreutils-prog=ls",
            "/coreutils-nonexistent-diagnostic-path",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).starts_with("ls:")
    );
}

// keep this test even if we dropped support of legacy kernel to avoid unnecessary syscall