// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore CLOEXEC NONBLOCK RDONLY RUSR unlinkat WRONLY WUSR

use std::sync::atomic::AtomicBool;
use std::{
    fs::File,
    path::PathBuf,
    sync::{atomic::Ordering, Arc, LazyLock},
};

use parking_lot::Mutex;

use uucore::error::UResult;
use uucore::{error::USimpleError, show_error, translate};

use crate::SortError;

/// A wrapper around [`tempfile::TempDir`] that may only exist once in a process.
///
/// `TmpDirWrapper` handles the allocation of new temporary files in this temporary directory and
/// deleting the whole directory when `SIGINT` is received. Creating a second `TmpDirWrapper` will
/// fail because `ctrlc::set_handler()` fails when there's already a handler.
/// The directory is only created once the first file is requested.
pub struct TmpDirWrapper {
    dir: Option<Arc<SortTmpDir>>,
    parent_path: PathBuf,
    lock: Arc<Mutex<()>>,
}

#[derive(Default, Clone)]
struct HandlerRegistration {
    lock: Option<Arc<Mutex<()>>>,
    dir: Option<Arc<SortTmpDir>>,
}

// Lazily create the global HandlerRegistration so all TmpDirWrapper instances and the
// SIGINT handler operate on the same lock/directory snapshot.
static HANDLER_STATE: LazyLock<Arc<Mutex<HandlerRegistration>>> =
    LazyLock::new(|| {
        Arc::new(Mutex::new(HandlerRegistration::default()))
    });

fn ensure_signal_handler_installed(
    state: Arc<Mutex<HandlerRegistration>>
) -> UResult<()> {
    // This shared state must originate from `HANDLER_STATE` so the handler always sees
    // the current lock/directory pair and can clean up the active temp directory on SIGINT.
    // Install a shared SIGINT handler so the active temp directory is deleted when the user aborts.
    // Guard to ensure the SIGINT handler is registered once per process and reused.
    static HANDLER_INSTALLED: AtomicBool = AtomicBool::new(false);

    if HANDLER_INSTALLED
        .compare_exchange(
            false,
            true,
            Ordering::AcqRel,
            Ordering::Acquire,
        )
        .is_err()
    {
        return Ok(());
    }

    if let Err(e) = ctrlc::set_handler(move || {
        // Load the latest lock/directory snapshot so the handler cleans the active temp dir.
        let (lock, dir) = {
            let state = state.lock();
            (state.lock.clone(), state.dir.clone())
        };

        if let Some(lock) = lock {
            let _guard = lock.lock();
            if let Some(dir) = dir
                && let Err(e) = dir.remove()
            {
                show_error!(
                    "{}",
                    translate!(
                        "sort-failed-to-delete-temporary-directory",
                        "error" => e
                    )
                );
            }
        }

        std::process::exit(2)
    }) {
        HANDLER_INSTALLED.store(false, Ordering::Release);
        return Err(USimpleError::new(
            2,
            translate!("sort-failed-to-set-up-signal-handler", "error" => e),
        ));
    }

    Ok(())
}

impl TmpDirWrapper {
    pub fn new(path: PathBuf) -> Self {
        Self {
            parent_path: path,
            dir: None,
            lock: Arc::default(),
        }
    }

    fn init_tmp_dir(&mut self) -> UResult<()> {
        assert!(self.dir.is_none());
        let mut builder = tempfile::Builder::new();
        builder.prefix("uutils_sort");

        let dir = SortTmpDir::new(&mut builder, &self.parent_path)
            .map_err(|_| SortError::TmpFileCreationFailed {
                path: self.parent_path.clone(),
            })?;
        let dir = Arc::new(dir);
        self.dir = Some(Arc::clone(&dir));

        let state = HANDLER_STATE.clone();
        {
            let mut guard = state.lock();
            guard.lock = Some(self.lock.clone());
            guard.dir = Some(dir);
        }

        // Always attempt to install the signal handler so that Ctrl+C
        // triggers cleanup. Failure is non-fatal: sort still works,
        // just without SIGINT-triggered temp directory removal.
        let _ = ensure_signal_handler_installed(state);
        Ok(())
    }

    pub fn next_file(&mut self) -> UResult<(File, TmpPath)> {
        if self.dir.is_none() {
            self.init_tmp_dir()?;
        }
        let dir = self.dir.as_ref().unwrap();

        let _lock = self.lock.lock();
        // Count the name first, so cleanup removes the file even if creating it
        // fails after the file exists.
        let index = dir
            .created
            .fetch_add(1, Ordering::Relaxed);
        dir.create(index).map_err(|error| {
            SortError::OpenTmpFileFailed { error }.into()
        })
    }

    /// Function just waits if signal handler was called
    pub fn wait_if_signal(&self) {
        let _lock = self.lock.lock();
    }
}

impl Drop for TmpDirWrapper {
    fn drop(&mut self) {
        let state = HANDLER_STATE.clone();
        let mut guard = state.lock();

        if guard
            .lock
            .as_ref()
            .is_some_and(|current| Arc::ptr_eq(current, &self.lock))
        {
            guard.lock = None;
            guard.dir = None;
        }
        drop(guard);

        if let Some(dir) = &self.dir {
            let _ = dir.remove();
        }
    }
}

/// The directory created by [`TmpDirWrapper`], whose files are named `0`, `1`, ...
mod imp {
    use std::fs::{File, OpenOptions};
    use std::io;

    use std::path::{Path, PathBuf};
    use std::sync::atomic::AtomicUsize;
    use std::sync::atomic::Ordering;
    use tempfile::{Builder, TempDir};

    pub struct SortTmpDir {
        temp_dir: TempDir,
        pub created: AtomicUsize,
    }

    impl SortTmpDir {
        /// Create the directory in `parent`.
        pub fn new(
            builder: &mut Builder<'_, '_>,
            parent: &Path,
        ) -> io::Result<Self> {
            Ok(Self {
                temp_dir: builder.tempdir_in(parent)?,
                created: AtomicUsize::new(0),
            })
        }

        /// Create the file `index`, which must not exist yet.
        pub fn create(
            &self,
            index: usize,
        ) -> io::Result<(File, TmpPath)> {
            let path = self
                .temp_dir
                .path()
                .join(index.to_string());
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);

            let file = options.open(&path)?;
            Ok((file, TmpPath { path }))
        }

        /// Remove the files created in the directory, then the directory itself.
        /// Errors while deleting the files are ignored.
        pub fn remove(&self) -> io::Result<()> {
            for index in 0..self.created.load(Ordering::Relaxed) {
                let _ = std::fs::remove_file(
                    self.temp_dir
                        .path()
                        .join(index.to_string()),
                );
            }
            std::fs::remove_dir(self.temp_dir.path())
        }
    }

    /// A file created by [`super::TmpDirWrapper::next_file`].
    pub struct TmpPath {
        path: PathBuf,
    }

    impl TmpPath {
        pub fn path(&self) -> &Path {
            &self.path
        }

        pub fn open(&self) -> io::Result<File> {
            File::open(&self.path)
        }

        /// Delete the file, ignoring failures.
        pub fn remove(self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

use imp::SortTmpDir;

pub use imp::TmpPath;
