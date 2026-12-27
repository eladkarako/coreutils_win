// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use std::cell::Cell;

use uucore::bindings::{
    close_handle, open_process, wait_for_single_object, FALSE, HANDLE,
    PROCESS_SYNCHRONIZE, WAIT_FAILED, WAIT_OBJECT_0,
};

pub type Pid = u32;

pub struct ProcessChecker {
    dead: Cell<bool>,
    handle: HANDLE,
}

impl ProcessChecker {
    pub fn new(process_id: Pid) -> Self {
        let h = unsafe {
            open_process(PROCESS_SYNCHRONIZE, FALSE, process_id)
        };
        Self {
            dead: Cell::new(h.is_null()),
            handle: h,
        }
    }

    pub fn is_dead(&self) -> bool {
        if !self.dead.get() {
            self.dead.set(unsafe {
                let status = wait_for_single_object(self.handle, 0);
                status == WAIT_OBJECT_0 || status == WAIT_FAILED
            });
        }

        self.dead.get()
    }
}

impl Drop for ProcessChecker {
    fn drop(&mut self) {
        unsafe {
            close_handle(self.handle);
        }
    }
}

pub fn supports_pid_checks(_pid: Pid) -> bool {
    true
}
