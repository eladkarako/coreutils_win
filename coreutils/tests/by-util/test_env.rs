// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore (words) bamf chdir rlimit prlimit COMSPEC cout cerr FFFD winsize xpixel ypixel Secho Sprintf Cdata iCdata uFOOa sighandler putenv

#![allow(clippy::missing_errors_doc)]

#[cfg(feature = "echo")]
use regex::Regex;
use rstest::rstest;
use std::env;
use std::path::Path;

use tempfile::tempdir;
use uutests::new_ucmd;

use uutests::util::TestScenario;

use uutests::util_name;

#[test]
fn test_command_environment_uses_last_override() {
    new_ucmd!()
        .env("LC_ALL", "POSIX")
        .env("UUTESTS_ENV_OVERRIDE", "first")
        .env("UUTESTS_ENV_OVERRIDE", "last")
        .succeeds()
        .stdout_contains_line("LC_ALL=POSIX")
        .stdout_does_not_contain("LC_ALL=C")
        .stdout_contains_line("UUTESTS_ENV_OVERRIDE=last")
        .stdout_does_not_contain("UUTESTS_ENV_OVERRIDE=first");
}

#[test]
fn test_invalid_arg() {
    new_ucmd!()
        .arg("--definitely-invalid")
        .fails_with_code(125);
}

#[test]
fn test_env_help() {
    new_ucmd!()
        .arg("--help")
        .succeeds()
        .no_stderr()
        .stdout_contains("Options:");
}

#[test]
fn test_env_version() {
    new_ucmd!()
        .arg("--version")
        .succeeds()
        .no_stderr()
        .stdout_is(format!("env {}\n", uucore::crate_version!()));
}

#[test]
fn test_echo() {
    let args = ["cmd", "/d/c", "echo"];

    let result = new_ucmd!()
        .args(&args)
        .arg("FOO-bar")
        .succeeds();

    assert_eq!(result.stdout_str().trim(), "FOO-bar");
}

#[test]
fn test_if_windows_batch_files_can_be_executed() {
    let result = new_ucmd!()
        .arg("./runBat.bat")
        .succeeds();

    assert!(
        result
            .stdout_str()
            .contains("Hello Windows World!")
    );
}

#[cfg(feature = "echo")]
#[test]
fn test_debug_1() {
    let ts = TestScenario::new(util_name!());
    let result = ts
        .ucmd()
        .arg("-v")
        .arg(&ts.bin_path)
        .args(&["echo", "hello"])
        .succeeds();
    result.stderr_matches(
        &Regex::new(concat!(
        r"executing: '[^\n]+(\/|\\)coreutils(\.exe)?'\n",
        r"   arg\[0\]= '[^\n]+(\/|\\)coreutils(\.exe)?'\n",
        r"   arg\[1\]= 'echo'\n",
        r"   arg\[2\]= 'hello'"
        ))
            .unwrap(),
    );
}

#[cfg(feature = "echo")]
#[test]
fn test_debug_2() {
    let ts = TestScenario::new(util_name!());
    let result = ts
        .ucmd()
        .arg("-vv")
        .arg(&ts.bin_path)
        .args(&["echo", "hello2"])
        .succeeds();
    result.stderr_matches(
        &Regex::new(concat!(
        r"input args:\n",
        r"arg\[0\]: 'env'\n",
        r"arg\[1\]: '-vv'\n",
        r"arg\[2\]: '[^\n]+(\/|\\)coreutils(.exe)?'\n",
        r"arg\[3\]: 'echo'\n",
        r"arg\[4\]: 'hello2'\n",
        r"executing: '[^\n]+(\/|\\)coreutils(.exe)?'\n",
        r"   arg\[0\]= '[^\n]+(\/|\\)coreutils(.exe)?'\n",
        r"   arg\[1\]= 'echo'\n",
        r"   arg\[2\]= 'hello2'"
        ))
            .unwrap(),
    );
}

#[cfg(feature = "echo")]
#[test]
fn test_debug1_part_of_string_arg() {
    let ts = TestScenario::new(util_name!());

    let result = ts
        .ucmd()
        .arg("-vS FOO=BAR")
        .arg(&ts.bin_path)
        .args(&["echo", "hello1"])
        .succeeds();
    result.stderr_matches(
        &Regex::new(concat!(
        r"executing: '[^\n]+(\/|\\)coreutils(\.exe)?'\n",
        r"   arg\[0\]= '[^\n]+(\/|\\)coreutils(\.exe)?'\n",
        r"   arg\[1\]= 'echo'\n",
        r"   arg\[2\]= 'hello1'"
        ))
            .unwrap(),
    );
}

#[cfg(feature = "echo")]
#[test]
fn test_debug2_part_of_string_arg() {
    let ts = TestScenario::new(util_name!());
    let result = ts
        .ucmd()
        .arg("-vvS FOO=BAR")
        .arg(&ts.bin_path)
        .args(&["echo", "hello2"])
        .succeeds();
    result.stderr_matches(
        &Regex::new(concat!(
        r"input args:\n",
        r"arg\[0\]: 'env'\n",
        r"arg\[1\]: '-vvS FOO=BAR'\n",
        r"arg\[2\]: '[^\n]+(\/|\\)coreutils(.exe)?'\n",
        r"arg\[3\]: 'echo'\n",
        r"arg\[4\]: 'hello2'\n",
        r"executing: '[^\n]+(\/|\\)coreutils(.exe)?'\n",
        r"   arg\[0\]= '[^\n]+(\/|\\)coreutils(.exe)?'\n",
        r"   arg\[1\]= 'echo'\n",
        r"   arg\[2\]= 'hello2'"
        ))
            .unwrap(),
    );
}

#[test]
fn test_unset_invalid_variables() {
    use uucore::display::Quotable;

    // Cannot test input with \0 in it, since output will also contain \0. rlimit::prlimit fails
    // with this error: Error { kind: InvalidInput, message: "nul byte found in provided data" }
    for var in ["", "a=b"] {
        new_ucmd!()
            .arg("-u")
            .arg(var)
            .fails()
            .stderr_only(format!(
                "env: cannot unset {}: Invalid argument\n",
                var.quote()
            ));
    }
}

#[test]
fn test_single_name_value_pair() {
    new_ucmd!()
        .arg("FOO=bar")
        .succeeds()
        .stdout_str()
        .lines()
        .any(|line| line == "FOO=bar");
}

#[test]
fn test_multiple_name_value_pairs() {
    let out = new_ucmd!()
        .arg("FOO=bar")
        .arg("ABC=xyz")
        .succeeds();

    assert_eq!(
        out.stdout_str()
           .lines()
           .filter(|&line| line == "FOO=bar" || line == "ABC=xyz")
           .count(),
        2
    );
}

#[test]
fn test_ignore_environment() {
    let scene = TestScenario::new(util_name!());

    scene
        .ucmd()
        .arg("-i")
        .succeeds()
        .no_stdout();
    scene
        .ucmd()
        .arg("-")
        .succeeds()
        .no_stdout();
}

#[test]
fn test_empty_name() {
    new_ucmd!()
        .arg("-i")
        .arg("=xyz")
        .succeeds()
        .stderr_only(
            "env: warning: no name specified for value 'xyz'\n",
        );
}

// An empty name is dropped with a warning (GNU injects it via putenv, we
// can't with set_var); the other assignments must still go through.
#[test]
fn test_empty_name_does_not_affect_other_assignments() {
    let result = new_ucmd!()
        .args(&["-i", "MOTOR=idle", "=zap", "GEARBOX=locked"])
        .succeeds();
    result.stderr_is(
        "env: warning: no name specified for value 'zap'\n",
    );

    // Windows sorts the environment block, so don't depend on the order.
    let mut vars: Vec<_> = result.stdout_str().lines().collect();
    vars.sort_unstable();
    assert_eq!(vars, ["GEARBOX=locked", "MOTOR=idle"]);
}

// "=" alone is name and value both empty; still just a warning, exit 0.
#[test]
fn test_empty_name_and_empty_value() {
    new_ucmd!()
        .args(&["-i", "="])
        .succeeds()
        .no_stdout()
        .stderr_is("env: warning: no name specified for value ''\n");
}

#[test]
fn test_null_delimiter() {
    let out = new_ucmd!()
        .arg("-i")
        .arg("--null")
        .arg("FOO=bar")
        .arg("ABC=xyz")
        .succeeds()
        .stdout_move_str();

    let mut vars: Vec<_> = out.split('\0').collect();
    assert_eq!(vars.len(), 3);
    vars.sort_unstable();
    assert_eq!(vars[0], "");
    assert_eq!(vars[1], "ABC=xyz");
    assert_eq!(vars[2], "FOO=bar");
}

#[test]
fn test_unset_variable() {
    let out = TestScenario::new(util_name!())
        .ucmd()
        .env("HOME", "FOO")
        .arg("-u")
        .arg("HOME")
        .succeeds()
        .stdout_move_str();

    assert!(
        !out.lines()
            .any(|line| line.starts_with("HOME="))
    );
}

#[test]
fn test_fail_null_with_program() {
    new_ucmd!()
        .arg("--null")
        .arg("cd")
        .fails()
        .stderr_contains("cannot specify --null (-0) with command");
}

#[test]
fn test_change_directory() {
    let scene = TestScenario::new(util_name!());
    let temporary_directory = tempdir().unwrap();

    let temporary_path = temporary_directory.path();
    let temporary_path = temporary_path
        .strip_prefix(r"\\?\")
        .unwrap_or(temporary_path);

    let env_cd = env::current_dir().unwrap();
    let env_cd = env_cd
        .strip_prefix(r"\\?\")
        .unwrap_or(&env_cd);

    assert_ne!(env_cd, temporary_path);

    // COMSPEC is a variable that contains the full path to cmd.exe
    let cmd_path = env::var("COMSPEC").unwrap();

    // command to print out current working directory
    let pwd = [&*cmd_path, "/C", "cd"];

    let out = scene
        .ucmd()
        .arg("--chdir")
        .arg(temporary_path)
        .args(&pwd)
        .succeeds()
        .stdout_move_str();
    assert_eq!(out.trim(), temporary_path.as_os_str());
}

#[test]
fn test_fail_change_directory() {
    let scene = TestScenario::new(util_name!());
    let some_non_existing_path = "some_nonexistent_path";
    assert!(!Path::new(some_non_existing_path).is_dir());

    let out = scene
        .ucmd()
        .arg("--chdir")
        .arg(some_non_existing_path)
        .arg("pwd")
        .fails()
        .stderr_move_str();
    assert!(out.contains("env: cannot change directory to "));
}

#[test]
fn test_help_lists_debug_without_ellipsis() {
    new_ucmd!()
        .arg("--help")
        .succeeds()
        .stdout_contains("-v, --debug ")
        .stdout_does_not_contain("--debug...");
}

#[test]
fn test_debug_counts_repeated_flags() {
    // a second -v (in any spelling) also prints the input arguments
    new_ucmd!()
        .args(&["-v", "--debug", "-i"])
        .succeeds()
        .stderr_contains("input args:");
}

#[test]
fn test_argv0_without_command_fails() {
    for arg in ["-a", "--argv0"] {
        let out = new_ucmd!()
            .args(&[arg, "foo"])
            .fails_with_code(125)
            .stderr_move_str();
        assert!(
            out.contains("must specify command with --argv0 (-a)")
        );
    }
}

#[test]
fn test_split_string_after_assignment_is_an_assignment() {
    // options end at the first NAME=VALUE, so "-Sx=y" sets a variable named "-Sx"
    new_ucmd!()
        .args(&["-i", "FIRST=1", "-Sx=y"])
        .succeeds()
        .stdout_contains_line("FIRST=1")
        .stdout_contains_line("-Sx=y");
}

#[rstest]
#[case::literal("literal", "my key=a value\n")]
#[case::shell_always("shell-always", "'my key'='a value'\n")]
#[case::c("c", "\"my key\"=\"a value\"\n")]
fn test_quoting_style_option(
    #[case] style: &str,
    #[case] expected: &str,
) {
    new_ucmd!()
        .args(&[
            "-i",
            &format!("--quoting-style={style}"),
            "my key=a value",
        ])
        .succeeds()
        .stdout_only(expected);
}

#[test]
fn test_quoting_style_env_var_ignored_when_redirected() {
    new_ucmd!()
        .args(&[
            "-i",
            "QUOTING_STYLE=shell-always",
            "my key=a value",
        ])
        .succeeds()
        // the order of the variables is platform dependent
        .stdout_contains_line("QUOTING_STYLE=shell-always")
        .stdout_contains_line("my key=a value");
}

#[test]
fn test_split_string_into_args_s_escaped_c_not_allowed() {
    let scene = TestScenario::new(util_name!());

    let out = scene
        .ucmd()
        .args(&[r#"-S"\c""#])
        .fails()
        .stderr_move_str();
    assert_eq!(
        out,
        "env: '\\c' must not appear in double-quoted -S string at position 2\n"
    );
}

// FixMe: This test fails on MACOS:
// thread 'test_env::test_env_split_quoted_with_backslash_space' panicked at 'assertion failed: `(left == right)`
// left: `"X=Y Z=W\n__CF_USER_TEXT_ENCODING=0x1F5:0x0:0x0\n"`,
// right: `"X=Y Z=W\n"`', tests/by-util/test_env.rs:369:5
#[test]
fn test_env_split_quoted_with_backslash_space() {
    let scene = TestScenario::new(util_name!());

    let env_bin = String::from(uutests::util::get_tests_binary())
        + " "
        + util_name!();
    let input = [
        String::from("-i"),
        String::from(r#"-SX="Y\_Z=W" "#)
            + env_bin
            .escape_default()
            .to_string()
            .as_str()
            + "",
    ];

    let mut output = "X=Y Z=W\n".to_string();

    // Workaround for the test to pass when coverage is being run.
    // If enabled, the binary called by env_bin will most probably be
    // instrumented for coverage, and thus will set the
    // __LLVM_PROFILE_RT_INIT_ONCE
    if env::var("__LLVM_PROFILE_RT_INIT_ONCE").is_ok() {
        output.push_str("__LLVM_PROFILE_RT_INIT_ONCE=__LLVM_PROFILE_RT_INIT_ONCE\n");
    }

    let out = scene.ucmd().args(&input).succeeds();
    // Windows hands PROCESSOR_ARCHITECTURE to every process it starts, so it
    // shows up even in the empty environment `-i` asks for (seen on arm64).
    let stdout: Vec<&str> = out
        .stdout_str()
        .lines()
        .filter(|line| !line.starts_with("PROCESSOR_ARCHITECTURE="))
        .collect();
    assert_eq!(stdout, output.lines().collect::<Vec<_>>());
}

#[test]
#[allow(
    clippy::cognitive_complexity
)] // Ignore clippy lint of too long function sign
fn test_env_parsing_errors() {
    let ts = TestScenario::new(util_name!());

    ts.ucmd()
      .arg("-S\\|echo hallo") // no quotes, invalid escape sequence |
      .fails_with_code(125)
      .no_stdout()
      .stderr_is(
          "env: invalid sequence '\\|' in -S at position 1\n",
      );

    ts.ucmd()
      .arg("-S\\a") // no quotes, invalid escape sequence a
      .fails_with_code(125)
      .no_stdout()
      .stderr_is(
          "env: invalid sequence '\\a' in -S at position 1\n",
      );

    ts.ucmd()
      .arg("-S\"\\a\"") // double quotes, invalid escape sequence a
      .fails_with_code(125)
      .no_stdout()
      .stderr_is(
          "env: invalid sequence '\\a' in -S at position 2\n",
      );

    ts.ucmd()
      .arg(r#"-S"\a""#) // same as before, just using r#""#
      .fails_with_code(125)
      .no_stdout()
      .stderr_is(
          "env: invalid sequence '\\a' in -S at position 2\n",
      );

    ts.ucmd()
      .arg(r"-S\|\&\;") // no quotes, invalid escape sequence |
      .fails_with_code(125)
      .no_stdout()
      .stderr_is(
          "env: invalid sequence '\\|' in -S at position 1\n",
      );

    ts.ucmd()
      .arg(r"-S\<\&\;") // no quotes, invalid escape sequence <
      .fails_with_code(125)
      .no_stdout()
      .stderr_is(
          "env: invalid sequence '\\<' in -S at position 1\n",
      );

    ts.ucmd()
      .arg(r"-S\>\&\;") // no quotes, invalid escape sequence >
      .fails_with_code(125)
      .no_stdout()
      .stderr_is(
          "env: invalid sequence '\\>' in -S at position 1\n",
      );

    ts.ucmd()
      .arg(r"-S\`\&\;") // no quotes, invalid escape sequence `
      .fails_with_code(125)
      .no_stdout()
      .stderr_is(
          "env: invalid sequence '\\`' in -S at position 1\n",
      );

    ts.ucmd()
      .arg(r#"-S"\`\&\;""#) // double quotes, invalid escape sequence `
      .fails_with_code(125)
      .no_stdout()
      .stderr_is(
          "env: invalid sequence '\\`' in -S at position 2\n",
      );

    ts.ucmd()
      .arg(r"-S\`") // ` escaped without quotes
      .fails_with_code(125)
      .no_stdout()
      .stderr_is(
          "env: invalid sequence '\\`' in -S at position 1\n",
      );

    ts.ucmd()
      .arg(r#"-S"\`""#) // ` escaped in double quotes
      .fails_with_code(125)
      .no_stdout()
      .stderr_is(
          "env: invalid sequence '\\`' in -S at position 2\n",
      );

    ts.ucmd()
      .args(&[r"-S\🦉"]) // ` escaped in single quotes
      .fails_with_code(125)
      .no_stdout()
      .stderr_is("env: invalid sequence '\\\u{FFFD}' in -S at position 1\n"); // gnu doesn't show the owl. Instead a invalid unicode ?
}

#[test]
fn test_env_with_empty_executable_single_quotes() {
    let ts = TestScenario::new(util_name!());

    ts.ucmd()
      .args(&["-S''"]) // empty single quotes, considered as program name
      .fails_with_code(127)
      .no_stdout()
      .stderr_is("env: '': No such file or directory\n"); // gnu version again adds escaping here
}

#[test]
fn test_env_with_empty_executable_double_quotes() {
    let ts = TestScenario::new(util_name!());

    ts.ucmd()
      .args(&["-S\"\""]) // empty double quotes, considered as program name
      .fails_with_code(127)
      .no_stdout()
      .stderr_is("env: '': No such file or directory\n");
}

// Do not assume that coreutils uses argv0
// Do not assume that coreutils uses argv0
// Do not assume that coreutils uses argv0
#[test]
fn disallow_equals_sign_on_short_unset_option() {
    let ts = TestScenario::new(util_name!());

    ts.ucmd()
      .arg("-u=")
      .fails_with_code(125)
      .stderr_contains("env: cannot unset '=': Invalid argument");
    ts.ucmd()
      .arg("-u=A1B2C3")
      .fails_with_code(125)
      .stderr_contains(
          "env: cannot unset '=A1B2C3': Invalid argument",
      );
    ts.ucmd()
      .arg("-vu=A1B2C3")
      .fails_with_code(125)
      .stderr_contains(
          "env: cannot unset '=A1B2C3': Invalid argument",
      );
    ts.ucmd()
      .arg("--split-string=A1B=2C3=")
      .succeeds();
    ts.ucmd()
      .arg("--unset=")
      .fails_with_code(125)
      .stderr_contains("env: cannot unset '': Invalid argument");
}

#[cfg(test)]
mod tests_split_iterator {
    enum EscapeStyle {
        /// No escaping.
        None,
        /// Wrap in single quotes.
        SingleQuoted,
        /// Single quotes combined with backslash.
        Mixed,
    }

    /// Determines escaping style to use.
    fn escape_style(s: &str) -> EscapeStyle {
        if s.is_empty() {
            return EscapeStyle::SingleQuoted;
        }

        let mut special = false;
        let mut newline = false;
        let mut single_quote = false;

        for c in s.chars() {
            match c {
                '\n' => {
                    newline = true;
                    special = true;
                }
                '\'' => {
                    single_quote = true;
                    special = true;
                }
                '|' | '&' | ';' | '<' | '>' | '(' | ')' | '$'
                | '`' | '\\' | '"' | ' ' | '\t' | '*' | '?'
                | '[' | '#' | '˜' | '=' | '%' => {
                    special = true;
                }
                _ => (),
            }
        }

        if !special {
            EscapeStyle::None
        } else if newline && !single_quote {
            EscapeStyle::SingleQuoted
        } else {
            EscapeStyle::Mixed
        }
    }

    /// Escapes special characters in a string, so that it will retain its literal
    /// meaning when used as a part of command in Unix shell.
    ///
    /// It tries to avoid introducing any unnecessary quotes or escape characters,
    /// but specifics regarding quoting style are left unspecified.
    pub fn quote(s: &str) -> std::borrow::Cow<'_, str> {
        // We are going somewhat out of the way to provide
        // minimal amount of quoting in typical cases.
        match escape_style(s) {
            EscapeStyle::None => s.into(),
            EscapeStyle::SingleQuoted => format!("'{s}'").into(),
            EscapeStyle::Mixed => {
                let mut quoted = String::new();
                quoted.push('\'');
                for c in s.chars() {
                    if c == '\'' {
                        quoted.push_str("'\\''");
                    } else {
                        quoted.push(c);
                    }
                }
                quoted.push('\'');
                quoted.into()
            }
        }
    }

    /// Joins arguments into a single command line suitable for execution in Unix
    /// shell.
    ///
    /// Each argument is quoted using [`quote`] to preserve its literal meaning when
    /// parsed by Unix shell.
    ///
    /// Note: This function is essentially an inverse of [`split`].
    ///
    /// # Examples
    ///
    /// Logging executed commands in format that can be easily copied and pasted
    /// into an actual shell:
    ///
    /// ```rust,no_run
    /// fn execute(args: &[&str]) {
    ///     use std::process::Command;
    ///     println!("Executing: {}", shell_words::join(args));
    ///     Command::new(&args[0])
    ///         .args(&args[1..])
    ///         .spawn()
    ///         .expect("failed to start subprocess")
    ///         .wait()
    ///         .expect("failed to wait for subprocess");
    /// }
    ///
    /// execute(&["python", "-c", "print('Hello world!')"]);
    /// ```
    ///
    /// [`quote`]: fn.quote.html
    /// [`split`]: fn.split.html
    pub fn join<I, S>(words: I) -> String
        where
            I: IntoIterator<Item=S>,
            S: AsRef<str>,
    {
        let mut line = words.into_iter().fold(
            String::new(),
            |mut line, word| {
                let quoted = quote(word.as_ref());
                line.push_str(quoted.as_ref());
                line.push(' ');
                line
            },
        );
        line.pop();
        line
    }

    use std::ffi::OsString;

    use env::{
        native_int_str::{
            from_native_int_representation_owned, Convert, NCvt,
        },
        EnvError,
    };

    fn split(input: &str) -> Result<Vec<OsString>, EnvError> {
        ::env::split_iterator::split(&NCvt::convert(input)).map(
            |vec| {
                vec.into_iter()
                   .map(from_native_int_representation_owned)
                   .collect()
            },
        )
    }

    fn split_ok(cases: &[(&str, &[&str])]) {
        for (i, &(input, expected)) in cases.iter().enumerate() {
            match split(input) {
                Err(actual) => {
                    panic!(
                        "[{i}] calling split({input:?}):\nexpected: Ok({expected:?})\n  actual: Err({actual:?})\n"
                    );
                }
                Ok(actual) => {
                    assert_eq!(
                        expected,
                        actual.as_slice(),
                        "[{i}] After split({input:?}).unwrap()\nexpected: {expected:?}\n  actual: {actual:?}\n"
                    );
                }
            }
        }
    }

    #[test]
    fn split_empty() {
        split_ok(&[("", &[])]);
    }

    #[test]
    fn split_initial_whitespace_is_removed() {
        split_ok(&[
            ("     a", &["a"]),
            ("\t\t\t\tbar", &["bar"]),
            ("\t \nc", &["c"]),
        ]);
    }

    #[test]
    fn split_trailing_whitespace_is_removed() {
        split_ok(&[
            ("a  ", &["a"]),
            ("b\t", &["b"]),
            ("c\t \n \n \n", &["c"]),
            ("d\n\n", &["d"]),
        ]);
    }

    #[test]
    fn split_carriage_return() {
        split_ok(&[("c\ra\r'\r'\r", &["c", "a", "\r"])]);
    }

    #[test]
    fn split_() {
        split_ok(&[("\\'\\'", &["''"])]);
    }

    #[test]
    fn split_single_quotes() {
        split_ok(&[
            (r"''", &[r""]),
            (r"'a'", &[r"a"]),
            (r"'\\'", &[r"\"]),
            (r"' \\ '", &[r" \ "]),
            (r"'#'", &[r"#"]),
        ]);
    }

    #[test]
    fn split_double_quotes() {
        split_ok(&[
            (r#""""#, &[""]),
            (r#""""""#, &[""]),
            (r#""a b c' d""#, &["a b c' d"]),
            (r#""\$""#, &["$"]),
            (r#""`""#, &["`"]),
            (r#""\"""#, &["\""]),
            (r#""\\""#, &["\\"]),
            ("\"\n\"", &["\n"]),
            ("\"\\\n\"", &[""]),
        ]);
    }

    #[test]
    fn split_unquoted() {
        split_ok(&[
            (r"\\|\\&\\;", &[r"\|\&\;"]),
            (r"\\<\\>", &[r"\<\>"]),
            (r"\\(\\)", &[r"\(\)"]),
            (r"\$", &[r"$"]),
            (r#"\""#, &[r#"""#]),
            (r"\'", &[r"'"]),
            ("\\\n", &[]),
            (" \\\n \n", &[]),
            ("a\nb\nc", &["a", "b", "c"]),
            ("a\\\nb\\\nc", &["abc"]),
            ("foo bar baz", &["foo", "bar", "baz"]),
        ]);
    }

    #[test]
    fn split_trailing_backslash() {
        assert_eq!(
            split("\\"),
            Err(EnvError::EnvInvalidBackslashAtEndOfStringInMinusS(
                1,
                "Delimiter".into()
            ))
        );
        assert_eq!(
            split(" \\"),
            Err(EnvError::EnvInvalidBackslashAtEndOfStringInMinusS(
                2,
                "Delimiter".into()
            ))
        );
        assert_eq!(
            split("a\\"),
            Err(EnvError::EnvInvalidBackslashAtEndOfStringInMinusS(
                2,
                "Unquoted".into()
            ))
        );
    }

    #[test]
    fn split_errors() {
        assert_eq!(
            split("'abc"),
            Err(EnvError::EnvMissingClosingQuote(4, '\''))
        );
        assert_eq!(
            split("\""),
            Err(EnvError::EnvMissingClosingQuote(1, '"'))
        );
        assert_eq!(
            split("'\\"),
            Err(EnvError::EnvMissingClosingQuote(2, '\''))
        );
        assert_eq!(
            split("'\\"),
            Err(EnvError::EnvMissingClosingQuote(2, '\''))
        );
        assert_eq!(
            split(r#""$""#),
            Err(EnvError::EnvParsingOfVariableOnlyBracedName(2)),
        );
    }

    #[test]
    fn split_error_fail_with_unknown_escape_sequences() {
        assert_eq!(
            split("\\a"),
            Err(EnvError::EnvInvalidSequenceBackslashXInMinusS(
                1, 'a'
            ))
        );
        assert_eq!(
            split("\"\\a\""),
            Err(EnvError::EnvInvalidSequenceBackslashXInMinusS(
                2, 'a'
            ))
        );
        assert_eq!(split("'\\a'"), Ok(vec![OsString::from("\\a")]));
        assert_eq!(split("'\\`'"), Ok(vec![OsString::from("\\`")]));
        assert_eq!(
            split(r#""\a""#),
            Err(EnvError::EnvInvalidSequenceBackslashXInMinusS(
                2, 'a'
            ))
        );
        assert_eq!(
            split(r"\🦉"),
            Err(EnvError::EnvInvalidSequenceBackslashXInMinusS(
                1, '\u{FFFD}'
            ))
        );
    }

    #[test]
    fn split_comments() {
        split_ok(&[
            (r" x # comment ", &["x"]),
            (r" w1#w2 ", &["w1#w2"]),
            (
                r"'not really a # comment'",
                &["not really a # comment"],
            ),
            (
                " a # very long comment \n b # another comment",
                &["a", "b"],
            ),
        ]);
    }

    #[test]
    fn split_unset_variable_on_its_own_adds_no_word() {
        assert!(std::env::var_os("UU_UNSET").is_none());
        split_ok(&[
            ("${UU_UNSET}", &[]),
            ("a ${UU_UNSET}", &["a"]),
            ("a ${UU_UNSET} b", &["a", "b"]),
            ("${UU_UNSET} a", &["a"]),
            ("a ${UU_UNSET}#c d", &["a"]),
            (r"a ${UU_UNSET}\_b", &["a", "b"]),
            (r"a ${UU_UNSET}\c", &["a"]),
        ]);
    }

    #[test]
    fn split_unset_variable_next_to_other_text_keeps_the_word() {
        assert!(std::env::var_os("UU_UNSET").is_none());
        split_ok(&[
            ("x${UU_UNSET}", &["x"]),
            ("${UU_UNSET}x", &["x"]),
            ("a ${UU_UNSET}${UU_UNSET}x", &["a", "x"]),
            (r#""${UU_UNSET}""#, &[""]),
            (r#"""${UU_UNSET}"#, &[""]),
            (r#"${UU_UNSET}"""#, &[""]),
        ]);
    }

    #[test]
    fn test_quote() {
        assert_eq!(quote(""), "''");
        assert_eq!(quote("'"), "''\\'''");
        assert_eq!(quote("abc"), "abc");
        assert_eq!(quote("a \n  b"), "'a \n  b'");
        assert_eq!(quote("X'\nY"), "'X'\\''\nY'");
    }

    #[test]
    fn test_join() {
        assert_eq!(join(["a", "b", "c"]), "a b c");
        assert_eq!(join([" ", "$", "\n"]), "' ' '$' '\n'");
    }

    #[test]
    fn join_followed_by_split_is_identity() {
        let cases: Vec<&[&str]> = vec![
            &["a"],
            &["python", "-c", "print('Hello world!')"],
            &["echo", " arg with spaces ", "arg \' with \" quotes"],
            &[
                "even newlines are quoted correctly\n",
                "\n",
                "\n\n\t ",
            ],
            &["$", "`test`"],
            &["cat", "~user/log*"],
            &["test", "'a \"b", "\"X'"],
            &["empty", "", "", ""],
        ];
        for argv in cases {
            let args = join(argv);
            assert_eq!(split(&args).unwrap(), argv);
        }
    }
}

mod test_raw_string_parser {
    use std::{
        borrow::Cow,
        ffi::{OsStr, OsString},
    };

    use env::{
        native_int_str::{
            from_native_int_representation, from_native_int_representation_owned,
            to_native_int_representation,
            NativeStr,
        },
        string_expander::StringExpander,
        string_parser,
    };

    const LEN_OWL: usize = 2;

    #[test]
    fn test_ascii_only_take_one_look_at_correct_data_and_end_behavior()
    {
        let input = "hello";
        let cow = to_native_int_representation(OsStr::new(input));
        let mut uut = StringExpander::new(&cow);
        for c in input.chars() {
            assert_eq!(c, uut.get_parser().peek().unwrap());
            uut.take_one().unwrap();
        }
        assert_eq!(
            uut.get_parser().peek(),
            Err(string_parser::Error {
                peek_position: 5,
                err_type: string_parser::ErrorType::EndOfInput
            })
        );
        uut.take_one().unwrap_err();
        uut.take_one().unwrap_err();
        assert_eq!(
            from_native_int_representation_owned(
                uut.take_collected_output()
            ),
            input
        );
        uut.take_one().unwrap_err();
        assert_eq!(
            from_native_int_representation_owned(
                uut.take_collected_output()
            ),
            ""
        );
    }

    #[test]
    fn test_multi_byte_codes_take_one_look_at_correct_data_and_end_behavior()
    {
        let input = OsString::from("🦉🦉🦉x🦉🦉x🦉x🦉🦉🦉🦉");
        let cow = to_native_int_representation(input.as_os_str());
        let mut uut = StringExpander::new(&cow);
        for _i in 0..3 {
            assert_eq!(uut.get_parser().peek().unwrap(), '\u{FFFD}');
            uut.take_one().unwrap();
            assert_eq!(uut.get_parser().peek().unwrap(), 'x');
            uut.take_one().unwrap();
        }
        assert_eq!(uut.get_parser().peek().unwrap(), '\u{FFFD}');
        uut.take_one().unwrap();
        assert_eq!(
            uut.get_parser().peek(),
            Err(string_parser::Error {
                peek_position: 10 * LEN_OWL + 3,
                err_type: string_parser::ErrorType::EndOfInput
            })
        );
        uut.take_one().unwrap_err();
        uut.take_one().unwrap_err();
        assert_eq!(
            from_native_int_representation_owned(
                uut.take_collected_output()
            ),
            input
        );
        uut.take_one().unwrap_err();
        assert_eq!(
            from_native_int_representation_owned(
                uut.take_collected_output()
            ),
            ""
        );
    }

    #[test]
    fn test_multi_byte_codes_put_one_ascii_start_middle_end_try_invalid_ascii()
    {
        let input = OsString::from("🦉🦉🦉x🦉🦉x🦉x🦉🦉🦉🦉");
        let cow = to_native_int_representation(input.as_os_str());
        let owl: char = '🦉';
        let mut uut = StringExpander::new(&cow);
        uut.put_one_char('a');
        for _i in 0..3 {
            assert_eq!(uut.get_parser().peek().unwrap(), '\u{FFFD}');
            uut.take_one().unwrap();
            uut.put_one_char('a');
            assert_eq!(uut.get_parser().peek().unwrap(), 'x');
            uut.take_one().unwrap();
            uut.put_one_char('a');
        }
        assert_eq!(uut.get_parser().peek().unwrap(), '\u{FFFD}');
        uut.take_one().unwrap();
        uut.put_one_char(owl);
        uut.put_one_char('a');
        assert_eq!(
            uut.get_parser().peek(),
            Err(string_parser::Error {
                peek_position: LEN_OWL * 10 + 3,
                err_type: string_parser::ErrorType::EndOfInput
            })
        );
        uut.take_one().unwrap_err();
        uut.put_one_char('a');
        uut.take_one().unwrap_err();
        assert_eq!(
            from_native_int_representation_owned(
                uut.take_collected_output()
            ),
            "a🦉🦉🦉axa🦉🦉axa🦉axa🦉🦉🦉🦉🦉aa"
        );
        uut.take_one().unwrap_err();
        assert_eq!(
            from_native_int_representation_owned(
                uut.take_collected_output()
            ),
            ""
        );
    }

    #[test]
    fn test_multi_byte_codes_skip_one_take_one_skip_until_ascii_char_or_end()
    {
        let input = OsString::from("🦉🦉🦉x🦉🦉x🦉x🦉🦉🦉🦉");
        let cow = to_native_int_representation(input.as_os_str());
        let mut uut = StringExpander::new(&cow);

        uut.skip_one().unwrap(); // skip 🦉🦉🦉
        let p = LEN_OWL * 3;
        assert_eq!(uut.get_peek_position(), p);

        uut.skip_one().unwrap(); // skip x
        assert_eq!(uut.get_peek_position(), p + 1);
        uut.take_one().unwrap(); // take 🦉🦉
        let p = p + 1 + LEN_OWL * 2;
        assert_eq!(uut.get_peek_position(), p);

        uut.skip_one().unwrap(); // skip x
        assert_eq!(uut.get_peek_position(), p + 1);
        uut.get_parser_mut()
           .skip_until_char_or_end('x'); // skip 🦉
        let p = p + 1 + LEN_OWL;
        assert_eq!(uut.get_peek_position(), p);
        uut.take_one().unwrap(); // take x
        uut.get_parser_mut()
           .skip_until_char_or_end('x'); // skip 🦉🦉🦉🦉 till end
        let p = p + 1 + LEN_OWL * 4;
        assert_eq!(uut.get_peek_position(), p);

        uut.take_one().unwrap_err();
        assert_eq!(
            from_native_int_representation_owned(
                uut.take_collected_output()
            ),
            "🦉🦉x"
        );
    }

    #[test]
    fn test_multi_byte_codes_skip_multiple_ascii_bounded_good_and_bad()
    {
        let input = OsString::from("🦉🦉🦉x🦉🦉x🦉x🦉🦉🦉🦉");
        let cow = to_native_int_representation(input.as_os_str());
        let mut uut = StringExpander::new(&cow);

        uut.get_parser_mut().skip_multiple(0);
        assert_eq!(uut.get_peek_position(), 0);
        let p = LEN_OWL * 3;
        uut.get_parser_mut().skip_multiple(p); // skips 🦉🦉🦉
        assert_eq!(uut.get_peek_position(), p);

        uut.take_one().unwrap(); // take x
        assert_eq!(uut.get_peek_position(), p + 1);
        let step = LEN_OWL * 3 + 1;
        uut.get_parser_mut().skip_multiple(step); // skips 🦉🦉x🦉
        let p = p + 1 + step;
        assert_eq!(uut.get_peek_position(), p);
        uut.take_one().unwrap(); // take x

        assert_eq!(uut.get_peek_position(), p + 1);
        let step = 4 * LEN_OWL;
        uut.get_parser_mut().skip_multiple(step); // skips 🦉🦉🦉🦉
        let p = p + 1 + step;
        assert_eq!(uut.get_peek_position(), p);

        uut.take_one().unwrap_err();
        assert_eq!(
            from_native_int_representation_owned(
                uut.take_collected_output()
            ),
            "xx"
        );
    }

    #[test]
    fn test_multi_byte_codes_put_string_utf8_start_middle_end() {
        let input = OsString::from("🦉🦉🦉x🦉🦉x🦉x🦉🦉🦉🦉");
        let cow = to_native_int_representation(input.as_os_str());
        let mut uut = StringExpander::new(&cow);

        uut.put_string("🦔oo");
        uut.take_one().unwrap(); // takes 🦉🦉🦉
        uut.put_string("oo🦔");
        uut.take_one().unwrap(); // take x
        uut.get_parser_mut()
           .skip_until_char_or_end('\n'); // skips till end
        uut.put_string("o🦔o");

        uut.take_one().unwrap_err();
        assert_eq!(
            from_native_int_representation_owned(
                uut.take_collected_output()
            ),
            "🦔oo🦉🦉🦉oo🦔xo🦔o"
        );
    }

    #[test]
    fn test_multi_byte_codes_look_at_remaining_start_middle_end() {
        let input = "🦉🦉🦉x🦉🦉x🦉x🦉🦉🦉🦉";
        let cow = to_native_int_representation(OsStr::new(input));
        let mut uut = StringExpander::new(&cow);

        assert_eq!(
            uut.get_parser().peek_remaining(),
            OsStr::new(input)
        );
        uut.take_one().unwrap(); // takes 🦉🦉🦉
        assert_eq!(
            uut.get_parser().peek_remaining(),
            OsStr::new(&input[12..])
        );
        uut.get_parser_mut()
           .skip_until_char_or_end('\n'); // skips till end
        assert_eq!(
            uut.get_parser().peek_remaining(),
            OsStr::new("")
        );

        uut.take_one().unwrap_err();
        assert_eq!(
            from_native_int_representation_owned(
                uut.take_collected_output()
            ),
            "🦉🦉🦉"
        );
    }

    #[test]
    fn test_deal_with_invalid_encoding() {
        let owl_invalid_part;
        let (brace_1, brace_2);

        {
            let mut buffer = [0u16; 2];
            let owl = '🦉'.encode_utf16(&mut buffer);
            owl_invalid_part = owl[0];
            brace_1 = '<'.encode_utf16(&mut buffer).to_vec();
            brace_2 = '>'.encode_utf16(&mut buffer).to_vec();
        }

        let mut input_ux = brace_1;
        input_ux.push(owl_invalid_part);
        input_ux.extend(brace_2);
        let input_str =
            from_native_int_representation(Cow::Borrowed(&input_ux));
        let mut uut = StringExpander::new(&input_ux);

        assert_eq!(uut.get_parser().peek_remaining(), input_str);
        assert_eq!(uut.get_parser().peek().unwrap(), '<');
        uut.take_one().unwrap(); // takes "<"
        assert_eq!(
            uut.get_parser().peek_remaining(),
            NativeStr::new(&input_str).split_at(1).1
        );
        assert_eq!(uut.get_parser().peek().unwrap(), '\u{FFFD}');
        uut.take_one().unwrap(); // takes owl_b
        assert_eq!(
            uut.get_parser().peek_remaining(),
            NativeStr::new(&input_str).split_at(2).1
        );
        assert_eq!(uut.get_parser().peek().unwrap(), '>');
        uut.get_parser_mut()
           .skip_until_char_or_end('\n');
        assert_eq!(
            uut.get_parser().peek_remaining(),
            OsStr::new("")
        );

        uut.take_one().unwrap_err();
        assert_eq!(
            from_native_int_representation_owned(
                uut.take_collected_output()
            ),
            NativeStr::new(&input_str).split_at(2).0
        );
    }
}

#[test]
fn test_env_french() {
    new_ucmd!()
        .arg("--verbo")
        .env("LANG", "fr_FR")
        .fails()
        .stderr_contains("erreur : argument inattendu");
}

#[test]
fn test_shebang_error() {
    new_ucmd!()
        .arg("\'-v \'")
        .fails()
        .stderr_contains(
            "use -[v]S to pass options in shebang lines",
        );
}

#[test]
fn test_braced_variable_error_missing_closing_brace() {
    new_ucmd!()
        .arg("-Secho ${FOO")
        .fails_with_code(125)
        .stderr_contains("only ${VARNAME} expansion is supported, error at: ${FOO");
}

#[test]
fn test_braced_variable_error_rejects_default_syntax() {
    new_ucmd!()
        .arg("-Secho ${FOO:-value}")
        .fails_with_code(125)
        .stderr_contains("only ${VARNAME} expansion is supported");
}

#[test]
fn test_braced_variable_error_starts_with_digit() {
    new_ucmd!()
        .arg("-Secho ${1FOO}")
        .fails_with_code(125)
        .stderr_contains("only ${VARNAME} expansion is supported, error at: ${1FOO}");
}

#[test]
fn test_braced_variable_error_unexpected_character() {
    new_ucmd!()
        .arg("-Secho ${FOO?}")
        .fails_with_code(125)
        .stderr_contains("only ${VARNAME} expansion is supported");
}

#[test]
fn test_env0_from_basic() {
    new_ucmd!()
        .args(&["-i", "--env0-from=-"])
        .pipe_in("A=1\0B=2\0")
        .succeeds()
        .stdout_is("A=1\nB=2\n");
}

#[test]
fn test_env0_from_preserve_duplicates() {
    new_ucmd!()
        .args(&["-i", "--env0-from=-"])
        .pipe_in("DUP=1\0DUP=2\0")
        .succeeds()
        .stdout_is("DUP=1\nDUP=2\n");
}

#[test]
fn test_env0_from_nonstandard_entries() {
    new_ucmd!()
        .args(&["-i", "-0", "--env0-from=-"])
        .pipe_in("NOEQUAL\0=STARTEQUAL\0\0A=B\0")
        .succeeds()
        .stdout_is("NOEQUAL\0=STARTEQUAL\0\0A=B\0");
}

#[test]
fn test_env0_from_nonstandard_entries_preserved_when_merging() {
    let out = new_ucmd!()
        .arg("--env0-from=-")
        .pipe_in("UU_ENV0_OPAQUE_14609\0")
        .succeeds()
        .stdout_move_str();

    assert!(
        out.lines()
           .any(|line| line == "UU_ENV0_OPAQUE_14609")
    );
}

#[test]
fn test_env0_from_unset_and_override() {
    new_ucmd!()
        .args(&["-i", "--env0-from=-", "-u", "DUP"])
        .pipe_in("DUP=1\0DUP=2\0OTHER=3\0")
        .succeeds()
        .stdout_is("OTHER=3\n");

    new_ucmd!()
        .args(&["-i", "--env0-from=-", "DUP=4"])
        .pipe_in("DUP=1\0DUP=2\0")
        .succeeds()
        .stdout_is("DUP=4\nDUP=2\n");
}

#[test]
fn test_env0_from_empty_file() {
    let tmp = tempfile::NamedTempFile::new().unwrap();
    new_ucmd!()
        .arg("-i")
        .arg(format!("--env0-from={}", tmp.path().display()))
        .succeeds()
        .no_stdout();
}

#[test]
fn test_env0_from_missing_trailing_nul() {
    new_ucmd!()
        .args(&["-i", "--env0-from=-"])
        .pipe_in("A=1\0B=2")
        .fails_with_code(125)
        .stderr_is("env: -: file must end with a NUL byte\n");
}

#[test]
fn test_env0_from_nonexistent_file() {
    new_ucmd!()
        .arg("--env0-from=/nonexistent_file_12345")
        .fails_with_code(125)
        .stderr_contains("cannot read '/nonexistent_file_12345'");
}

#[test]
fn test_env0_from_with_command() {
    new_ucmd!()
        .args(&["-i", "--env0-from=-", "echo", "hello"])
        .pipe_in("FOO=BAR\0")
        .succeeds()
        .stdout_is("hello\n");
}

#[test]
fn test_env0_from_multiple_last_wins() {
    let mut tmp1 = tempfile::NamedTempFile::new().unwrap();
    std::io::Write::write_all(&mut tmp1, b"A=1\0").unwrap();
    let mut tmp2 = tempfile::NamedTempFile::new().unwrap();
    std::io::Write::write_all(&mut tmp2, b"B=2\0").unwrap();

    new_ucmd!()
        .args(&[
            "-i",
            &format!("--env0-from={}", tmp1.path().display()),
            &format!("--env0-from={}", tmp2.path().display()),
        ])
        .succeeds()
        .stdout_is("B=2\n");
}

#[test]
fn test_env0_from_hyphen_value_not_split() {
    let dir = tempdir().unwrap();
    std::fs::write(dir.path().join("-S env"), b"A=1\0").unwrap();

    new_ucmd!()
        .current_dir(dir.path())
        .args(&["-i", "--env0-from", "-S env"])
        .succeeds()
        .stdout_is("A=1\n");
}
