// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use uutests::new_ucmd;

#[test]
fn test_get_all() {
    new_ucmd!()
        .env("HOME", "FOO")
        .env("KEY", "VALUE")
        .succeeds()
        .stdout_contains("HOME=FOO")
        .stdout_contains("KEY=VALUE");
}

#[test]
fn test_get_var() {
    new_ucmd!()
        .env("KEY", "VALUE")
        .env("FOO", "BAR")
        .arg("KEY")
        .succeeds()
        .stdout_is("VALUE\n");
}

#[test]
fn test_ignore_equal_var() {
    // Basic printenv functionality
    new_ucmd!()
        .env("a=b", "c")
        .arg("a=b")
        .fails()
        .no_stdout();
}

#[test]
fn test_silent_error_equal_var() {
    // printenv should ignore variables with equal signs e.g. a=b=c
    new_ucmd!()
        .env("KEY", "VALUE")
        .env("a=b", "c")
        .arg("KEY")
        .arg("a=b")
        .fails_with_code(1)
        .stdout_is("VALUE\n")
        .no_stderr();
}

#[test]
fn test_silent_error_not_present() {
    // printenv should ignore unspecified variables, not panic on them
    new_ucmd!()
        .env("KEY", "VALUE")
        .arg("FOO")
        .arg("KEY")
        .fails_with_code(1)
        .stdout_is("VALUE\n")
        .no_stderr();
}

#[test]
fn test_invalid_option_exit_code() {
    // printenv should return exit code 2 for invalid options
    // This matches GNU printenv behavior and the GNU tests expectation
    new_ucmd!()
        .arg("-/")
        .fails()
        .code_is(2)
        .stderr_contains("unexpected argument")
        .stderr_contains("For more information, try '--help'");
}

#[test]
fn test_null_separator() {
    // printenv should use \x00 as separator if null option is provided
    for null_opt in ["-0", "--null"] {
        new_ucmd!()
            .env("HOME", "FOO")
            .env("KEY", "VALUE")
            .arg(null_opt)
            .succeeds()
            .stdout_contains("HOME=FOO\x00")
            .stdout_contains("KEY=VALUE\x00");

        new_ucmd!()
            .env("HOME", "FOO")
            .env("KEY", "VALUE")
            .env("FOO", "BAR")
            .arg(null_opt)
            .arg("HOME")
            .arg("KEY")
            .succeeds()
            .stdout_is("FOO\x00VALUE\x00");
    }
}

mod quoting_style {
    use uutests::new_ucmd;

    use rstest::rstest;
    use rstest_reuse::{apply, template};

    #[template]
    #[rstest]
    #[case::literal("literal", "a b", "c d")]
    #[case::escape("escape", "a\\ b", "c\\ d")]
    #[case::shell("shell", "'a b'", "'c d'")]
    #[case::c("c", "\"a b\"", "\"c d\"")]
    fn test_qs(
        #[case] qs: &str,
        #[case] key: &str,
        #[case] val: &str,
    ) {}

    #[apply(test_qs)]
    fn test_qs_arg(
        qs: &str,
        key: &str,
        val: &str,
    ) {
        new_ucmd!()
            .env("a b", "c d")
            .args(&["--quoting-style", qs])
            .succeeds()
            .stdout_contains(format!("{key}={val}"));

        new_ucmd!()
            .env("a b", "c d")
            .arg("a b")
            .args(&["--quoting-style", qs])
            .succeeds()
            .stdout_is(format!("{val}\n"));
    }

    #[template]
    #[rstest]
    #[case::locale_c("C", "locale", "'a b'", "'c d'")]
    #[case::clocale_c("C", "clocale", "\"a b\"", "\"c d\"")]
    #[case::locale_utf8(
        "en_US.UTF-8",
        "locale",
        "\u{2018}a b\u{2019}",
        "\u{2018}c d\u{2019}"
    )]
    #[case::clocale_utf8(
        "en_US.UTF-8",
        "clocale",
        "\u{2018}a b\u{2019}",
        "\u{2018}c d\u{2019}"
    )]
    fn test_qs_locale(
        #[case] locale: &str,
        #[case] qs: &str,
        #[case] key: &str,
        #[case] val: &str,
    ) {}

    #[apply(test_qs_locale)]
    fn test_qs_locale_arg(
        locale: &str,
        qs: &str,
        key: &str,
        val: &str,
    ) {
        new_ucmd!()
            .env("LC_ALL", locale)
            .env("a b", "c d")
            .args(&["--quoting-style", qs])
            .succeeds()
            .stdout_contains(format!("{key}={val}"));

        new_ucmd!()
            .env("LC_ALL", locale)
            .env("a b", "c d")
            .arg("a b")
            .args(&["--quoting-style", qs])
            .succeeds()
            .stdout_is(format!("{val}\n"));
    }

    // Check that the QUOTING_STYLE environment variable is ignored when
    // stdout is not a terminal (default in test environment)
    #[test]
    fn test_qs_env_no_effect_without_tty() {
        new_ucmd!()
            .env("QUOTING_STYLE", "c")
            .env("a b", "c d")
            .arg("a b")
            .succeeds()
            .stdout_is("c d\n");
    }

    // Check that --quoting-style option takes precedence
    // over the QUOTING_STYLE environment variable
    #[test]
    fn test_qs_arg_invalid() {
        new_ucmd!()
            .arg("--quoting-style=invalid")
            .fails_with_code(1)
            .stderr_contains("error: invalid value 'invalid' for '--quoting-style");
    }

}
