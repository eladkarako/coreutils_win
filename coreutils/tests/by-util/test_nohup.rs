// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore winsize Openpty openpty xpixel ypixel ptyprocess

use uutests::new_ucmd;

// General observation: nohup.out will not be created in tests run by cargo test
// because stdin/stdout is not attached to a TTY.
// All that can be tested is the side-effects.

#[test]
fn test_nohup_exit_codes() {
    // No args: 125 default, 127 with POSIXLY_CORRECT
    new_ucmd!().fails_with_code(125);
    new_ucmd!()
        .env("POSIXLY_CORRECT", "1")
        .fails_with_code(127);

    // Invalid arg: 125 default, 127 with POSIXLY_CORRECT
    new_ucmd!()
        .arg("--invalid")
        .fails_with_code(125);
    new_ucmd!()
        .env("POSIXLY_CORRECT", "1")
        .arg("--invalid")
        .fails_with_code(127);
}

// Note: Testing stdin preservation is complex because nohup's behavior depends on
// whether stdin is a TTY. When stdin is a TTY, nohup redirects it to /dev/null.
// When stdin is not a TTY (e.g., a pipe), nohup preserves it.
// This behavior is already tested indirectly through other tests.

// When stdin is a terminal, the replacement must be unreadable so that a
// command which mistakenly reads from it gets an error instead of a silent
// EOF (GNU opens /dev/null write-only). Since nohup execs the command, the
// exit status is the command's own.
// Test that nohup creates nohup.out in current directory
// Test that nohup appends to existing nohup.out
// Test that nohup falls back to $HOME/nohup.out when cwd is not writable
// Skipped on macOS as the permissions test is unreliable
// Test that nohup exits with 127 when command is not found
// or 126 when command exists but is not executable
#[test]
fn test_nohup_command_not_found() {
    let command = "this-command-definitely-does-not-exist-anywhere";
    let result = new_ucmd!().arg(command).fails();

    result.stderr_contains(format!(
        "failed to run command '{command}'"
    ));

    // Accept either 126 (cannot execute) or 127 (command not found)
    let code = result
        .try_exit_status()
        .and_then(|s| s.code());
    assert!(
        code == Some(126) || code == Some(127),
        "Expected exit code 126 or 127, got: {code:?}"
    );
}

// Test stderr is redirected to stdout
// The command's own exit status passes through nohup untouched, since the
// command replaces nohup's process image via exec.
// A freshly created nohup.out must be readable only by its owner (0600),
// so other users on a shared host cannot read the detached job's logs.
// If nohup.out already exists its permissions are left alone, and new
// output is still appended to it.
#[test]
fn test_nohup_help_and_version() {
    use regex::Regex;

    new_ucmd!()
        .arg("--help")
        .succeeds()
        .stdout_contains("nohup COMMAND");
    new_ucmd!()
        .arg("--version")
        .succeeds()
        .stdout_matches(
            &Regex::new(
                r"^nohup \(uutils coreutils\) (\d+\.\d+\.\d+)\n$",
            )
                .unwrap(),
        );
}
