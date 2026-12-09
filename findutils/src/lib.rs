// Copyright 2017 Google Inc.
//
// Use of this source code is governed by a MIT-style
// license that can be found in the LICENSE file or at
// https://opensource.org/licenses/MIT.

pub mod find;

pub mod locate;

pub mod updatedb;

pub mod xargs;

use std::ffi::OsStr;
use std::path::PathBuf;

/// Split a `PATH`-style list of paths using the platform separator.
pub(crate) fn split_paths(
    paths: &OsStr
) -> impl Iterator<Item=PathBuf> + '_ {
    std::env::split_paths(paths)
}

pub(crate) fn bytes_to_path(bytes: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(list: &str) -> Vec<PathBuf> {
        split_paths(OsStr::new(list)).collect()
    }

    #[test]
    fn split_paths_single_entry() {
        assert_eq!(
            split("/srv/locate.db"),
            [PathBuf::from("/srv/locate.db")]
        );
    }
}
