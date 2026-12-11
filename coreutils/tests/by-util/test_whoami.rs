// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use uutests::new_ucmd;

use uutests::util::{is_ci, whoami};

#[test]
fn test_invalid_arg() {
    new_ucmd!()
        .arg("--definitely-invalid")
        .fails_with_code(1);
}

#[test]
fn test_normal_compare_env() {
    let whoami = whoami();

    if whoami == "nobody" {
        println!("test skipped:");
    } else if !is_ci() {
        new_ucmd!()
            .succeeds()
            .stdout_is(format!("{whoami}\n"));
    } else {
        println!("test skipped:");
    }
}

#[test]
fn test_succeeds_on_all_platforms() {
    new_ucmd!().succeeds().no_stderr();
}
