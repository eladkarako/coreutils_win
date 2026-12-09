// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

pub use self::windows::{
    instantiate_current_writer, paths_refer_to_same_file,
};

mod output_file;

mod windows;

fn open_file_error(
    filename: &std::ffi::OsStr,
    e: std::io::Error,
) -> std::io::Error {
    use uucore::display::Quotable;
    let e = uucore::error::strip_errno(&e);
    std::io::Error::other(format!("{}: {e}", filename.quote()))
}

// todo: add .as_fd for std::io::copy's specialization for --bytes
pub enum Writer {
    File(std::fs::File),
}

impl std::io::Write for Writer {
    fn write(
        &mut self,
        buf: &[u8],
    ) -> std::io::Result<usize> {
        match self {
            Self::File(w) => w.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Self::File(w) => w.flush(),
        }
    }
}
