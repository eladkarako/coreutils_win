// This file is part of the uutils diffutils package.
//
// For the full copyright and license information, please view the LICENSE-*
// files that was distributed with this source code.

// diff and cmp are separate executables. uutests resolves each one through
// its own CARGO_BIN_EXE_<name> variable when TestScenario::new("diff") or
// TestScenario::new("cmp") is used, so no shared dispatcher is needed.

#[path = "test_common.rs"]
mod test_common;

#[path = "by-util/test_cmp.rs"]
mod test_cmp;

#[path = "by-util/test_diff.rs"]
mod test_diff;
