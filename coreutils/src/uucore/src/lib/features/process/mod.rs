// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

//! Process helpers, most notably [`ChildExt`], which extends
//! [`std::process::Child`] with signal delivery and a wait-with-timeout.
//!
//! Windows emulates POSIX signals in the `windows` submodule.

use std::io;
use std::process::ExitStatus;
use std::time::Duration;

/// Missing methods for Child objects
pub trait ChildExt {
    /// Send a signal to a Child process.
    ///
    /// Caller beware: if the process already exited then you may accidentally
    /// send the signal to an unrelated process that recycled the PID.
    fn send_signal(
        &mut self,
        signal: usize,
    ) -> io::Result<()>;

    /// Send a signal to a process group.
    fn send_signal_group(
        &mut self,
        signal: usize,
    ) -> io::Result<()>;

    /// Wait for a process to finish or return after the specified duration.
    /// A `timeout` of zero disables the timeout.
    ///
    /// `ignore_term` keeps waiting through an external request to deliver
    /// the termination signal (used for the kill-after grace period).
    fn wait_or_timeout(
        &mut self,
        timeout: Duration,
        ignore_term: bool,
    ) -> io::Result<TimeoutRet>;
}

/// The outcome of [`ChildExt::wait_or_timeout`].
pub enum TimeoutRet {
    /// The wait was interrupted by an externally received signal (on Windows,
    /// a console control event), identified by its POSIX signal number.
    Interrupted(usize),
    /// The child exited before the timeout elapsed.
    Exited(ExitStatus),
    /// The timeout elapsed with the child still running.
    TimedOut,
}

mod windows;

pub use windows::*;
