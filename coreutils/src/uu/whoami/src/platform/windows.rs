// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStringExt;

use uucore::bindings::{UNLEN, cvt_bool, get_user_name_w};

pub fn get_username() -> io::Result<OsString> {
    const BUF_LEN: u32 = UNLEN + 1;
    let mut buffer = [0_u16; BUF_LEN as usize];
    let mut len = BUF_LEN;
    // SAFETY: `buffer` has `len` writable UTF-16 units.
    let ok = unsafe {
        get_user_name_w(buffer.as_mut_ptr(), &raw mut len)
    };
    cvt_bool(ok)?;
    Ok(OsString::from_wide(&buffer[..len as usize - 1]))
}
