// This file is part of the uutils tar package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use std::fmt::Display;
use std::io::{self, Write};

#[cfg(test)]
use std::path::{Path, PathBuf};

#[cfg(test)]
use parking_lot::{Mutex, MutexGuard};

pub mod create;

pub mod extract;

pub mod list;

/// The warning GNU tar gives when it strips a leading prefix (`/`, `../`)
/// from a member name.
pub(crate) fn warn_removed_prefix(
    prefix: impl Display
) -> io::Result<()> {
    writeln!(
        io::stderr(),
        "tar: Removing leading `{prefix}' from member names"
    )
}

#[cfg(test)]
pub(crate) fn test_cwd_lock() -> &'static Mutex<()> {
    // parking_lot's `Mutex::new` is a const fn, so the lock can live directly
    // in a static without an initialization cell.
    static LOCK: Mutex<()> = Mutex::new(());
    &LOCK
}

#[cfg(test)]
pub(crate) struct TestDirGuard {
    old_dir: PathBuf,
    _guard: MutexGuard<'static, ()>,
}

#[cfg(test)]
impl TestDirGuard {
    pub(crate) fn enter(path: &Path) -> Self {
        let guard = test_cwd_lock().lock();
        let old_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(path).unwrap();
        Self {
            old_dir,
            _guard: guard,
        }
    }
}

#[cfg(test)]
impl Drop for TestDirGuard {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.old_dir);
    }
}
