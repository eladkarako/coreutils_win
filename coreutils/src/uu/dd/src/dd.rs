// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore fname, ftype, tname, fpath, specfile, testfile, unspec, ifile, ofile, outfile, fullblock, urand, fileio, atoe, atoibm, behaviour, bmax, bremain, cflags, creat, ctable, ctty, datastructures, doesnt, etoa, fileout, fname, gnudd, iconvflags, iseek, nocache, noctty, noerror, nofollow, nolinks, nonblock, oconvflags, oseek, outfile, parseargs, rlen, rmax, rremain, rsofar, rstat, sigusr, virtio, wlen, wstat, zram, oconv canonicalized FADV DONTNEED ESPIPE SPIPE bufferedoutput, SETFL

mod blocks;

mod bufferedoutput;

mod conversion_tables;

mod datastructures;

mod diagnostics;

mod numbers;

mod parseargs;

mod progress;

use crate::bufferedoutput::BufferedOutput;
use blocks::Converter;
use datastructures::{
    options, ConversionMode, IConvFlags, IFlags, OConvFlags, OFlags,
};
use parseargs::Parser;
use progress::ProgUpdateType;
use progress::{
    gen_prog_updater, ProgUpdate, ReadStat, StatusLevel, WriteStat,
};

use uucore::io::OwnedFileDescriptorOrHandle;
use uucore::translate;

use std::cmp;
use std::env;
use std::ffi::OsString;

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};

use std::os::windows::{fs::MetadataExt, io::AsHandle};
use std::path::Path;
use std::sync::atomic::AtomicU8;
use std::sync::{atomic::Ordering::Relaxed, mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use clap::{Arg, Command};
use num_integer::Integer;
use uucore::display::Quotable;

use uucore::error::{set_exit_code, FromIo, UResult};
use uucore::show_if_err;
use uucore::{format_usage, show_error};

/// Final settings after parsing
#[derive(Default)]
struct Settings {
    infile: Option<String>,
    outfile: Option<String>,
    ibs: usize,
    obs: usize,
    skip: u64,
    seek: u64,
    count: Option<Num>,
    iconv: IConvFlags,
    iflags: IFlags,
    oconv: OConvFlags,
    oflags: OFlags,
    status: Option<StatusLevel>,
    /// Whether the output writer should buffer partial blocks until complete.
    buffered: bool,
}

/// A timer which triggers on a given interval
///
/// After being constructed with [`Alarm::with_interval`], [`Alarm::get_trigger`]
/// will return [`ALARM_TRIGGER_TIMER`] once per the given [`Duration`].
/// Alarm can be manually triggered with [`Alarm::manual_trigger`].
/// [`Alarm::get_trigger`] will return [`ALARM_TRIGGER_SIGNAL`] in this case.
///
/// Can be cloned, but the trigger status is shared across all instances so only
/// the first caller each interval will yield true.
///
/// When all instances are dropped the background thread will exit on the next interval.
pub struct Alarm {
    trigger: Arc<AtomicU8>,
}

pub const ALARM_TRIGGER_NONE: u8 = 0;

pub const ALARM_TRIGGER_TIMER: u8 = 1;

pub const ALARM_TRIGGER_SIGNAL: u8 = 2;

impl Alarm {
    /// use to construct alarm timer with duration
    pub fn with_interval(interval: Duration) -> Self {
        let trigger = Arc::new(AtomicU8::default());

        let weak_trigger = Arc::downgrade(&trigger);
        thread::spawn(move || {
            while let Some(trigger) = weak_trigger.upgrade() {
                thread::sleep(interval);
                trigger.store(ALARM_TRIGGER_TIMER, Relaxed);
            }
        });

        Self { trigger }
    }

    /// Manually trigger the alarm as a signal event
    pub fn manual_trigger(&self) {
        self.trigger
            .store(ALARM_TRIGGER_SIGNAL, Relaxed);
    }

    /// Use this function to poll for any pending alarm event
    ///
    /// Returns `ALARM_TRIGGER_NONE` for no pending event.
    /// Returns `ALARM_TRIGGER_TIMER` if the event was triggered by timer
    /// Returns `ALARM_TRIGGER_SIGNAL` if the event was triggered manually
    /// by the closure returned from `manual_trigger_fn`
    pub fn get_trigger(&self) -> u8 {
        self.trigger
            .swap(ALARM_TRIGGER_NONE, Relaxed)
    }
}

/// A number in blocks or bytes
///
/// Some values (seek, skip, iseek, oseek) can have values either in blocks or in bytes.
/// We need to remember this because the size of the blocks (ibs) is only known after parsing
/// all the arguments.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Num {
    Blocks(u64),
    Bytes(u64),
}

impl Default for Num {
    fn default() -> Self {
        Self::Blocks(0)
    }
}

impl Num {
    fn force_bytes_if(
        self,
        force: bool,
    ) -> Self {
        match self {
            Self::Blocks(n) if force => Self::Bytes(n),
            count => count,
        }
    }

    fn to_bytes(
        self,
        block_size: u64,
    ) -> u64 {
        match self {
            Self::Blocks(n) => n.saturating_mul(block_size),
            Self::Bytes(n) => n,
        }
    }
}

/// A 4 KiB-aligned heap buffer used as `dd`'s read scratch.
///
/// `O_DIRECT` fails reads with `EINVAL` when the user buffer does not meet
/// the device's DMA alignment (typically 512 bytes; 4 KiB covers every
/// mainline Linux block driver). Over-allocates the backing storage by one
/// alignment unit and slices at the first aligned byte, keeping the pages
/// zeroed and not faulted in.
struct AlignedBuf {
    storage: Box<[u8]>,
    /// Distance from the start of `storage` to the first aligned byte;
    /// `offset + len <= storage.len()` since `storage` is over-allocated
    /// by `ALIGNMENT`.
    offset: usize,
    /// Logical buffer length in bytes.
    len: usize,
}

impl AlignedBuf {
    const ALIGNMENT: usize = 4096;

    fn new(size: usize) -> io::Result<Self> {
        let total = size
            .checked_add(Self::ALIGNMENT)
            .ok_or_else(|| {
                io::Error::from(io::ErrorKind::OutOfMemory)
            })?;
        let storage =
            uucore::zeroed_alloc::try_new_boxed_slice::<u8>(total)?;
        let misalignment = storage.as_ptr().addr() % Self::ALIGNMENT;
        let offset = if misalignment == 0 {
            0
        } else {
            Self::ALIGNMENT - misalignment
        };
        Ok(Self {
            storage,
            offset,
            len: size,
        })
    }

    fn as_mut_bytes(&mut self) -> &mut [u8] {
        &mut self.storage[self.offset..self.offset + self.len]
    }

    fn as_bytes(&self) -> &[u8] {
        &self.storage[self.offset..self.offset + self.len]
    }
}

/// Data sources.
///
/// Use [`Source::stdin_as_file`] if available to enable more
/// fine-grained access to reading from stdin.
enum Source {
    /// Input from stdin.
    Stdin(io::Stdin),

    /// Input from a file.
    File(File),
}

impl Source {
    fn skip(
        &mut self,
        n: u64,
        ibs: usize,
    ) -> io::Result<u64> {
        match self {
            Self::Stdin(stdin) => {
                let m = uucore::io::read_and_discard(stdin, n, ibs)?;
                if m < n {
                    show_error!(
                        "{}",
                        translate!("dd-error-cannot-skip-offset", "file" => "standard input")
                    );
                }
                Ok(m)
            }

            Self::File(f) => {
                f.seek(SeekFrom::Current(n.try_into().unwrap()))
            }
        }
    }

    // Windows has no cache-discard primitive, so report the operation as
    // unsupported. Kept so that every caller sees one signature.
    fn discard_cache(
        &self,
        _offset: u64,
        _len: u64,
    ) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
}

impl Read for Source {
    fn read(
        &mut self,
        buf: &mut [u8],
    ) -> io::Result<usize> {
        match self {
            Self::Stdin(stdin) => stdin.read(buf),
            Self::File(f) => f.read(buf),
        }
    }
}

/// The source of the data, configured with the given settings.
///
/// Use the [`Input::new_stdin`] or [`Input::new_file`] functions to
/// construct a new instance of this struct. Then pass the instance to
/// the [`dd_copy`] function to execute the main copy operation
/// for `dd`.
struct Input<'a> {
    /// The source from which bytes will be read.
    src: Source,

    /// Configuration settings for how to read the data.
    settings: &'a Settings,
}

impl<'a> Input<'a> {
    /// Instantiate this struct with stdin as a source.
    fn new_stdin(settings: &'a Settings) -> UResult<Self> {
        let mut src = {
            let f = File::from(
                io::stdin()
                    .as_handle()
                    .try_clone_to_owned()?,
            );
            // this hack is needed as there is no other way on windows
            // to differentiate between the case where `seek` works
            // on a file handle or not. i.e. when the handle is no real
            // file but a pipe, `seek` is still successful, but following
            // `read`s are not affected by the seek.
            match f.metadata() {
                Ok(metadata) if metadata.creation_time() != 0 => {
                    Source::File(f)
                }
                _ => Source::Stdin(io::stdin()),
            }
        };

        if settings.skip > 0 {
            src.skip(settings.skip, settings.ibs)?;
        }
        Ok(Self { src, settings })
    }

    /// Instantiate this struct with the named file as a source.
    fn new_file(
        filename: &Path,
        settings: &'a Settings,
    ) -> UResult<Self> {
        let src = {
            let mut opts = OpenOptions::new();
            opts.read(true);

            opts.open(filename).map_err_context(
                || translate!("dd-error-failed-to-open", "path" => filename.quote()),
            )?
        };

        let mut src = Source::File(src);
        if settings.skip > 0 {
            src.skip(settings.skip, settings.ibs)?;
        }
        Ok(Self { src, settings })
    }
}

impl Read for Input<'_> {
    fn read(
        &mut self,
        buf: &mut [u8],
    ) -> io::Result<usize> {
        let mut base_idx = 0;
        let target_len = buf.len();
        loop {
            match self.src.read(&mut buf[base_idx..]) {
                Ok(0) => return Ok(base_idx),
                Ok(rlen) if self.settings.iflags.fullblock => {
                    base_idx += rlen;

                    if base_idx >= target_len {
                        return Ok(target_len);
                    }
                }
                Ok(len) => return Ok(len),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) if self.settings.iconv.noerror => {
                    return Ok(base_idx);
                }
                Err(e) => return Err(e),
            }
        }
    }
}

impl Input<'_> {
    /// Discard the system file cache for the given portion of the input.
    ///
    /// `offset` and `len` specify a contiguous portion of the input.
    /// This function informs the kernel that the specified portion of
    /// the input file is no longer needed. If not possible, the error is
    /// returned; the caller decides whether to report it.
    fn discard_cache(
        &self,
        offset: u64,
        len: u64,
    ) -> io::Result<()> {
        self.src.discard_cache(offset, len)
    }

    /// Fills a given buffer.
    /// Reads in increments of 'self.ibs'.
    /// The start of each ibs-sized read follows the previous one; a short
    /// read ends the fill, so the bytes received so far form one partial
    /// record for the copy loop (as in GNU dd).
    fn fill_consecutive(
        &mut self,
        buf: &mut [u8],
    ) -> io::Result<ReadStat> {
        let mut reads_complete = 0;
        let mut reads_partial = 0;
        let mut bytes_total = 0;

        for chunk in buf.chunks_mut(self.settings.ibs) {
            match self.read(chunk)? {
                rlen if rlen == self.settings.ibs => {
                    bytes_total += rlen;
                    reads_complete += 1;
                }
                rlen if rlen > 0 => {
                    bytes_total += rlen;
                    reads_partial += 1;
                    // A short read must end this fill: the next read would
                    // start at the following ibs-aligned chunk, leaving a
                    // gap of stale bytes inside `buf` that the caller's
                    // `bytes_total` slice would keep in the output while
                    // dropping the same number of real trailing bytes
                    // (issue #13458).
                    break;
                }
                _ => break,
            }
        }
        Ok(ReadStat {
            reads_complete,
            reads_partial,
            // Records are not truncated when filling.
            records_truncated: 0,
            bytes_total: bytes_total.try_into().unwrap(),
        })
    }

    /// Fills a given buffer.
    /// Reads in increments of 'self.ibs'.
    /// The start of each ibs-sized read is aligned to multiples of ibs; remaining space is filled with the 'pad' byte.
    /// Returns the read statistics and the total filled length (reads + padding).
    fn fill_blocks(
        &mut self,
        buf: &mut [u8],
        pad: u8,
    ) -> io::Result<(ReadStat, usize)> {
        let mut reads_complete = 0;
        let mut reads_partial = 0;
        let mut base_idx = 0;
        let mut bytes_total = 0;

        while base_idx < buf.len() {
            let next_blk =
                cmp::min(base_idx + self.settings.ibs, buf.len());
            let target_len = next_blk - base_idx;

            match self.read(&mut buf[base_idx..next_blk])? {
                0 => break,
                rlen if rlen < target_len => {
                    bytes_total += rlen;
                    reads_partial += 1;
                    buf[base_idx + rlen..next_blk].fill(pad);
                }
                rlen => {
                    bytes_total += rlen;
                    reads_complete += 1;
                }
            }

            base_idx += self.settings.ibs;
        }

        Ok((
            ReadStat {
                reads_complete,
                reads_partial,
                records_truncated: 0,
                bytes_total: bytes_total.try_into().unwrap(),
            },
            base_idx,
        ))
    }
}

enum Density {
    Sparse,
    Dense,
}

/// Data destinations.
enum Dest {
    /// Output to stdout.
    Stdout(File),

    /// Output to a file.
    ///
    /// The [`Density`] component indicates whether to attempt to
    /// write a sparse file when all-zero blocks are encountered.
    File(File, Density),
}

impl Dest {
    fn fsync(&mut self) -> io::Result<()> {
        match self {
            Self::Stdout(stdout) => stdout.flush(),
            Self::File(f, _) => {
                f.flush()?;
                f.sync_all()
            }
        }
    }

    fn fdatasync(&mut self) -> io::Result<()> {
        match self {
            Self::Stdout(stdout) => stdout.flush(),
            Self::File(f, _) => {
                f.flush()?;
                f.sync_data()
            }
        }
    }

    #[allow(unused_variables)]
    fn seek(
        &mut self,
        n: u64,
        obs: usize,
    ) -> io::Result<u64> {
        match self {
            Self::Stdout(stdout) => {
                io::copy(&mut io::repeat(0).take(n), stdout)
            }
            Self::File(f, _) => {
                f.seek(SeekFrom::Current(n.try_into().unwrap()))
            }
        }
    }

    /// Grow a sparse output file up to the current stream position, since
    /// `conv=sparse` seeks over trailing zero blocks. Never shrinks it.
    fn extend_sparse(&mut self) -> io::Result<()> {
        let Self::File(f, Density::Sparse) = self else {
            return Ok(());
        };
        let meta = f.metadata()?;
        // `set_len()` fails on special outputs such as `/dev/null`.
        if !meta.is_file() {
            return Ok(());
        }
        let pos = f.stream_position()?;
        if meta.len() < pos {
            f.set_len(pos)?;
        }
        Ok(())
    }

    // Windows has no cache-discard primitive, so report the operation as
    // unsupported. Kept so that every caller sees one signature.
    fn discard_cache(
        &self,
        _offset: u64,
        _len: u64,
    ) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
}

/// Decide whether the given buffer is all zeros.
fn is_sparse(buf: &[u8]) -> bool {
    buf.iter().all(|&e| e == 0u8)
}

/// Stub for non-Linux platforms - just return the original error.
fn handle_o_direct_write(
    _f: &mut File,
    _buf: &[u8],
    original_error: io::Error,
) -> io::Result<usize> {
    Err(original_error)
}

impl Write for Dest {
    fn write(
        &mut self,
        buf: &[u8],
    ) -> io::Result<usize> {
        match self {
            Self::File(f, Density::Sparse) if is_sparse(buf) => {
                let seek_amt: i64 = buf
                    .len()
                    .try_into()
                    .expect("Internal dd Error: Seek amount greater than signed 64-bit integer");
                f.seek(SeekFrom::Current(seek_amt))?;
                Ok(buf.len())
            }
            Self::File(f, _) => {
                // Try the write first
                match f.write(buf) {
                    Ok(len) => Ok(len),
                    Err(e)
                    if e.kind()
                        == io::ErrorKind::InvalidInput
                        && e.raw_os_error()
                        == Some(libc::EINVAL) =>
                        {
                            // This might be an O_DIRECT alignment issue.
                            // Try removing O_DIRECT temporarily and retry.
                            handle_o_direct_write(f, buf, e)
                        }
                    Err(e) => Err(e),
                }
            }
            Self::Stdout(stdout) => stdout.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Stdout(stdout) => stdout.flush(),
            Self::File(f, _) => f.flush(),
        }
    }
}

/// The destination of the data, configured with the given settings.
///
/// Use the [`Output::new_stdout`] or [`Output::new_file`] functions
/// to construct a new instance of this struct. Then use the
/// [`dd_copy`] function to execute the main copy operation for
/// `dd`.
struct Output<'a> {
    /// The destination to which bytes will be written.
    dst: Dest,

    /// Configuration settings for how to read and write the data.
    settings: &'a Settings,
}

impl<'a> Output<'a> {
    /// Instantiate this struct with stdout as a destination.
    fn new_stdout(settings: &'a Settings) -> UResult<Self> {
        let fx = OwnedFileDescriptorOrHandle::from(io::stdout())?;
        let mut dst = Dest::Stdout(fx.into_file());
        dst.seek(settings.seek, settings.obs)
           .map_err_context(|| {
               translate!("dd-error-write-error")
           })?;
        Ok(Self { dst, settings })
    }

    /// Instantiate this struct with the named file as a destination.
    fn new_file(
        filename: &Path,
        settings: &'a Settings,
    ) -> UResult<Self> {
        fn open_dst(
            path: &Path,
            cflags: &OConvFlags,
            oflags: &OFlags,
        ) -> Result<File, io::Error> {
            let mut opts = OpenOptions::new();
            opts.write(true)
                .create(!cflags.nocreat)
                .create_new(cflags.excl)
                .append(oflags.append);

            opts.open(path)
        }

        let dst = open_dst(filename, &settings.oconv, &settings.oflags).map_err_context(
            || translate!("dd-error-failed-to-open", "path" => filename.quote()),
        )?;

        // Failures on special outputs such as `/dev/null` are ignored, as GNU does.
        if !settings.oconv.notrunc
            && let Err(e) = dst.set_len(settings.seek)
            && dst
            .metadata()
            .is_ok_and(|m| m.is_file())
        {
            show_error!(
                "{}",
                e.map_err_context(|| translate!(
                    "dd-error-failed-to-truncate",
                    "size" => settings.seek,
                    "file" => filename.quote()
                ))
            );
            set_exit_code(1);
        }

        Self::prepare_file(dst, settings)
    }

    fn prepare_file(
        dst: File,
        settings: &'a Settings,
    ) -> UResult<Self> {
        let density = if settings.oconv.sparse {
            Density::Sparse
        } else {
            Density::Dense
        };
        let mut dst = Dest::File(dst, density);
        if settings.seek > 0 {
            dst.seek(settings.seek, settings.obs)
               .map_err_context(|| {
                   translate!("dd-error-failed-to-seek")
               })?;
        }
        Ok(Self { dst, settings })
    }

    /// Instantiate this struct with file descriptor as a destination.
    ///
    /// This is useful e.g. for the case when the file descriptor was
    /// already opened by the system (stdout) and has a state
    /// (current position) that shall be used.
    fn new_file_from_stdout(
        settings: &'a Settings
    ) -> UResult<Self> {
        let fx = OwnedFileDescriptorOrHandle::from(io::stdout())?;

        Self::prepare_file(fx.into_file(), settings)
    }

    /// Discard the system file cache for the given portion of the output.
    ///
    /// `offset` and `len` specify a contiguous portion of the output.
    /// This function informs the kernel that the specified portion of
    /// the output file is no longer needed. If not possible, the error is
    /// returned; the caller decides whether to report it.
    fn discard_cache(
        &self,
        offset: u64,
        len: u64,
    ) -> io::Result<()> {
        self.dst.discard_cache(offset, len)
    }

    /// writes a block of data. optionally retries when first try didn't complete
    ///
    /// this is needed by gnu-test: tests/dd/stats.s
    /// the write can be interrupted by a system signal.
    /// e.g. SIGUSR1 which is send to report status
    /// without retry, the data might not be fully written to destination.
    fn write_block(
        &mut self,
        chunk: &[u8],
    ) -> io::Result<usize> {
        let full_len = chunk.len();
        let mut base_idx = 0;
        loop {
            match self.dst.write(&chunk[base_idx..]) {
                Ok(wlen) => {
                    base_idx += wlen;
                    // take iflags.fullblock as oflags shall not have this option
                    if (base_idx >= full_len)
                        || !self.settings.iflags.fullblock
                    {
                        return Ok(base_idx);
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
    }

    /// Write the given bytes one block at a time.
    ///
    /// This may write partial blocks (for example, if the underlying
    /// call to [`Write::write`] writes fewer than `buf.len()`
    /// bytes). The returned [`WriteStat`] object will include the
    /// number of partial and complete blocks written during execution
    /// of this function.
    fn write_blocks(
        &mut self,
        buf: &[u8],
    ) -> io::Result<WriteStat> {
        let mut writes_complete = 0;
        let mut writes_partial = 0;
        let mut bytes_total = 0;

        for chunk in buf.chunks(self.settings.obs) {
            let wlen = self.write_block(chunk)?;
            if wlen < self.settings.obs {
                writes_partial += 1;
            } else {
                writes_complete += 1;
            }
            bytes_total += wlen;
        }

        Ok(WriteStat {
            writes_complete,
            writes_partial,
            bytes_total: bytes_total.try_into().unwrap_or(0u128),
        })
    }

    /// Flush the output to disk, if configured to do so.
    fn sync(&mut self) -> io::Result<()> {
        if self.settings.oconv.fsync {
            self.dst.fsync()
        } else if self.settings.oconv.fdatasync {
            self.dst.fdatasync()
        } else {
            // Intentionally do nothing in this case.
            Ok(())
        }
    }

    /// Grow a sparse output file up to the current stream position.
    fn extend_sparse(&mut self) -> io::Result<()> {
        self.dst.extend_sparse()
    }
}

/// The block writer either with or without partial block buffering.
enum BlockWriter<'a> {
    /// Block writer with partial block buffering.
    ///
    /// Partial blocks are buffered until completed.
    Buffered(BufferedOutput<'a>),

    /// Block writer without partial block buffering.
    ///
    /// Partial blocks are written immediately.
    Unbuffered(Output<'a>),
}

impl BlockWriter<'_> {
    fn discard_cache(
        &self,
        offset: u64,
        len: u64,
    ) -> io::Result<()> {
        match self {
            Self::Unbuffered(o) => o.discard_cache(offset, len),
            Self::Buffered(o) => o.discard_cache(offset, len),
        }
    }

    fn flush(&mut self) -> io::Result<WriteStat> {
        match self {
            Self::Unbuffered(_) => Ok(WriteStat::default()),
            Self::Buffered(o) => o.flush(),
        }
    }

    fn sync(&mut self) -> io::Result<()> {
        match self {
            Self::Unbuffered(o) => o.sync(),
            Self::Buffered(o) => o.sync(),
        }
    }

    /// Grow a sparse output file up to the final cursor location.
    ///
    /// Errors are suppressed for special outputs (e.g. `/dev/null`) but
    /// propagated for regular files. See [`Dest::extend_sparse`].
    fn extend_sparse(&mut self) -> io::Result<()> {
        match self {
            Self::Unbuffered(o) => o.extend_sparse(),
            Self::Buffered(o) => o.extend_sparse(),
        }
    }

    // Also called by the converter's writer, which would otherwise stop it
    // from being inlined in the copy loop.
    #[inline]
    fn write_blocks(
        &mut self,
        buf: &[u8],
    ) -> io::Result<WriteStat> {
        match self {
            Self::Unbuffered(o) => o.write_blocks(buf),
            Self::Buffered(o) => o.write_blocks(buf),
        }
    }
}

/// depending on the command line arguments, this function
/// informs the OS to flush/discard the caches for input and/or output file.
fn flush_caches_full_length(
    i: &Input,
    o: &Output,
) {
    // Using len=0 in posix_fadvise means "to end of file"
    if i.settings.iflags.nocache {
        let file = i
            .settings
            .infile
            .clone()
            .unwrap_or_else(|| translate!("dd-standard-input"));
        show_if_err!(
            i.discard_cache(0, 0)
                .map_err_context(|| translate!("dd-error-failed-discard-cache", "file" => file))
        );
    }
    if i.settings.oflags.nocache {
        let file = o
            .settings
            .outfile
            .clone()
            .unwrap_or_else(|| translate!("dd-standard-output"));
        show_if_err!(
            o.discard_cache(0, 0)
                .map_err_context(|| translate!("dd-error-failed-discard-cache", "file" => file))
        );
    }
}

/// Copy the given input data to this output, consuming both.
///
/// This method contains the main loop for the `dd` program. Bytes
/// are read in blocks from `i` and written in blocks to this
/// output. Read/write statistics are reported to stderr as
/// configured by the `status` command-line argument.
///
/// # Errors
///
/// If there is a problem reading from the input or writing to
/// this output.
fn dd_copy(
    mut i: Input,
    o: Output,
) -> io::Result<()> {
    // The read and write statistics.
    //
    // These objects are counters, initialized to zero. After each
    // iteration of the main loop, each will be incremented by the
    // number of blocks read and written, respectively.
    let mut rstat = ReadStat::default();
    let mut wstat = WriteStat::default();

    // The time at which the main loop starts executing.
    //
    // When `status=progress` is given on the command-line, the
    // `dd` program reports its progress every second or so. Part
    // of its report includes the throughput in bytes per second,
    // which requires knowing how long the process has been
    // running.
    let start = Instant::now();

    // A good buffer size for reading.
    //
    // This is an educated guess about a good buffer size based on
    // the input and output block sizes.
    let bsize = calc_bsize(i.settings.ibs, o.settings.obs);

    // Start a thread that reports transfer progress.
    //
    // The `dd` program reports its progress after every block is written,
    // at most every 1 second, and only if `status=progress` is given on
    // the command-line or a SIGUSR1 signal is received. We
    // perform this reporting in a new thread so as not to take
    // any CPU time away from the actual reading and writing of
    // data. We send a `ProgUpdate` from the transmitter `prog_tx`
    // to the receives `rx`, and the receiver prints the transfer
    // information.
    let (prog_tx, rx) = mpsc::channel();
    let output_thread =
        thread::spawn(gen_prog_updater(rx, i.settings.status));

    let sink = false;
    if sink
        || matches!(
            i.settings.count,
            Some(Num::Blocks(0) | Num::Bytes(0))
        )
    {
        // Even though we are not reading anything from the input
        // file, we still need to honor the `nocache` flag, which
        // requests that we inform the system that we no longer
        // need the contents of the input file in a system cache.
        //
        flush_caches_full_length(&i, &o);
        return finalize(
            BlockWriter::Unbuffered(o),
            rstat,
            wstat,
            start,
            &prog_tx,
            output_thread,
        );
    }

    // Spawn a timer thread to provide a scheduled signal indicating when we
    // should send an update of our progress to the reporting thread.
    //
    // This avoids the need to query the OS monotonic clock for every block.
    let alarm = Alarm::with_interval(Duration::from_secs(1));

    // Index in the input file where we are reading bytes and in
    // the output file where we are writing bytes.
    //
    // These are updated on each iteration of the main loop.
    let mut read_offset = 0;
    let mut write_offset = 0;

    let input_nocache = i.settings.iflags.nocache;
    let output_nocache = o.settings.oflags.nocache;
    let output_direct = o.settings.oflags.direct;

    // Add partial block buffering, if needed.
    let mut o = if o.settings.buffered {
        BlockWriter::Buffered(BufferedOutput::new(o)?)
    } else {
        BlockWriter::Unbuffered(o)
    };

    // Aligned read scratch sized to the block size (the max size needed).
    // 4 KiB alignment satisfies block devices that enforce a strict
    // `dma_alignment` for `iflag=direct` reads — see `AlignedBuf`.
    // `count=` caps how much is ever read, so allocate no more than that.
    let bsize = calc_loop_bsize(
        i.settings.count,
        &rstat,
        i.settings.ibs,
        bsize,
    );
    let mut buf = AlignedBuf::new(bsize)?;
    // Applies the `conv=` flags not handled by `read_helper`.
    let mut converter = i
        .settings
        .iconv
        .mode
        .map(Converter::new);
    // The records truncated by `converter`, copied into `rstat` for progress
    // reports: plain copies are faster when nothing borrows `rstat`.
    let mut conv_rstat = ReadStat::default();
    // What `converter` wrote before a write error, added to `wstat` after the loop.
    let mut conv_wstat = WriteStat::default();

    // The main read/write loop.
    //
    // Each iteration reads blocks from the input and writes
    // blocks to this output. Read/write statistics are updated on
    // each iteration and cumulative statistics are reported to
    // the progress reporting thread.
    // A failure ends the loop, so the statistics gathered so far still get reported.
    let mut copy_error = None;
    while below_count_limit(i.settings.count, &rstat) {
        // Read a block from the input then write the block to the output.
        //
        // As an optimization, make an educated guess about the
        // best buffer size for reading based on the number of
        // blocks already read and the number of blocks remaining.
        let loop_bsize = calc_loop_bsize(
            i.settings.count,
            &rstat,
            i.settings.ibs,
            bsize,
        );
        let Ok((rstat_update, data)) =
            read_helper(&mut i, &mut buf, loop_bsize)
                .map_err(|e| copy_error = Some(e))
        else {
            break;
        };
        if rstat_update.is_empty() {
            // Dropping the cache is best-effort: a failure (a pipe cannot
            // drop its cache at all) must not fail or diagnose a copy that
            // succeeded. Only the `count=0` path reports it.
            if input_nocache {
                let _ = i.discard_cache(read_offset, 0);
            }
            if output_nocache || output_direct {
                let _ = o.discard_cache(
                    write_offset.try_into().unwrap(),
                    0,
                );
            }
            break;
        }
        let written = match &mut converter {
            None => o.write_blocks(data),
            Some(c) => write_converted(
                c,
                data,
                &mut conv_rstat,
                &mut conv_wstat,
                &mut o,
            ),
        };
        let Ok(wstat_update) =
            written.map_err(|e| copy_error = Some(e))
        else {
            break;
        };

        // Discard the system file cache for the read portion of
        // the input file.
        //
        // TODO Better error handling for overflowing `offset` and `len`.
        let read_len = rstat_update.bytes_total;
        if input_nocache {
            let offset = read_offset;
            let len = read_len;
            let _ = i.discard_cache(offset, len);
        }
        read_offset += read_len;

        // Discard the system file cache for the written portion
        // of the output file.
        //
        // TODO Better error handling for overflowing `offset` and `len`.
        let write_len = wstat_update.bytes_total;
        if output_nocache {
            let offset = write_offset.try_into().unwrap();
            let len = write_len.try_into().unwrap();
            let _ = o.discard_cache(offset, len);
        }
        write_offset += write_len;

        // Update the read/write stats and inform the progress thread once per second.
        //
        // If the receiver is disconnected, `send()` returns an
        // error. Since it is just reporting progress and is not
        // crucial to the operation of `dd`, let's just ignore the
        // error.
        rstat += rstat_update;
        wstat += wstat_update;

        let tp = match alarm.get_trigger() {
            ALARM_TRIGGER_TIMER => ProgUpdateType::Periodic,
            ALARM_TRIGGER_SIGNAL => ProgUpdateType::Signal,
            _ => continue,
        };
        rstat.records_truncated = conv_rstat.records_truncated;
        let prog_update =
            ProgUpdate::new(rstat, wstat, start.elapsed(), tp);
        prog_tx.send(prog_update).unwrap_or(());
    }

    wstat += conv_wstat;
    // The input may end in the middle of a `conv=block` record.
    if copy_error.is_none()
        && let Some(c) = &mut converter
        && let Err(e) = c.finish(&mut write_to(&mut o, &mut wstat))
    {
        copy_error = Some(e);
    }

    rstat.records_truncated = conv_rstat.records_truncated;
    if let Some(e) = copy_error {
        // Flushing and syncing are pointless now, but the caller still wants the statistics.
        let prog_update = ProgUpdate::new(
            rstat,
            wstat,
            start.elapsed(),
            ProgUpdateType::Final,
        );
        prog_tx.send(prog_update).unwrap_or(());
        output_thread
            .join()
            .expect("Failed to join with the output thread.");
        return Err(e);
    }

    finalize(o, rstat, wstat, start, &prog_tx, output_thread)
}

/// Write `data` through `converter`, which may count truncated records in `rstat`.
///
/// On error, the pieces already written are counted in `failed_wstat`.
/// Kept out of the copy loop, which is faster for plain copies.
#[inline(never)]
fn write_converted(
    converter: &mut Converter,
    data: &[u8],
    rstat: &mut ReadStat,
    failed_wstat: &mut WriteStat,
    o: &mut BlockWriter,
) -> io::Result<WriteStat> {
    let mut wstat = WriteStat::default();
    let result =
        converter.convert(data, rstat, &mut write_to(o, &mut wstat));
    match result {
        Ok(()) => Ok(wstat),
        Err(e) => {
            *failed_wstat = wstat;
            Err(e)
        }
    }
}

/// The writer given to the converter: write each piece to `o` and count it in `wstat`.
fn write_to<'a>(
    o: &'a mut BlockWriter,
    wstat: &'a mut WriteStat,
) -> impl FnMut(&[u8]) -> io::Result<()> + 'a {
    |buf| {
        *wstat += o.write_blocks(buf)?;
        Ok(())
    }
}

/// Flush output, print final stats, and join with the progress thread.
fn finalize<T>(
    mut output: BlockWriter,
    rstat: ReadStat,
    wstat: WriteStat,
    start: Instant,
    prog_tx: &mpsc::Sender<ProgUpdate>,
    output_thread: thread::JoinHandle<T>,
) -> io::Result<()> {
    // Flush the output in case a partial write has been buffered but
    // not yet written.
    let wstat_update = output.flush()?;

    // With `conv=sparse`, trailing zero blocks were skipped, not written.
    // Set the final length first so that `fsync`/`fdatasync` covers it.
    output.extend_sparse()?;

    // Sync the output, if configured to do so.
    output.sync()?;

    // Print the final read/write statistics.
    let wstat = wstat + wstat_update;
    let prog_update = ProgUpdate::new(
        rstat,
        wstat,
        start.elapsed(),
        ProgUpdateType::Final,
    );
    prog_tx.send(prog_update).unwrap_or(());
    // Wait for the output thread to finish
    output_thread
        .join()
        .expect("Failed to join with the output thread.");

    Ok(())
}

/// Read one block worth of data, applying `conv=sync` and `conv=swab`.
///
/// `read_buf` is the page-aligned scratch read into directly. The other
/// `conv=` transformations are applied by [`Converter`].
fn read_helper<'a>(
    i: &mut Input,
    read_buf: &'a mut AlignedBuf,
    bsize: usize,
) -> io::Result<(ReadStat, &'a [u8])> {
    fn perform_swab(buf: &mut [u8]) {
        for base in (1..buf.len()).step_by(2) {
            buf.swap(base, base - 1);
        }
    }

    let (rstat, data_len) = {
        let scratch = &mut read_buf.as_mut_bytes()[..bsize];
        let (rstat, data_len) =
            if let Some(ch) = i.settings.iconv.sync {
                i.fill_blocks(scratch, ch)?
            } else {
                let s = i.fill_consecutive(scratch)?;
                let n = s.bytes_total as usize;
                (s, n)
            };
        if !rstat.is_empty() && i.settings.iconv.swab {
            perform_swab(&mut scratch[..data_len]);
        }
        (rstat, data_len)
    };

    if rstat.is_empty() {
        return Ok((rstat, &[]));
    }

    Ok((rstat, &read_buf.as_bytes()[..data_len]))
}

// Calculate a 'good' internal buffer size.
// For performance of the read/write functions, the buffer should hold
// both an integral number of reads and an integral number of writes. For
// sane real-world memory use, it should not be too large. I believe
// the least common multiple is a good representation of these interests.
// https://en.wikipedia.org/wiki/Least_common_multiple#Using_the_greatest_common_divisor
fn calc_bsize(
    ibs: usize,
    obs: usize,
) -> usize {
    let gcd = ibs.gcd(&obs);
    // calculate the lcm from gcd; saturate so an oversized product fails at
    // allocation instead of panicking here
    (ibs / gcd).saturating_mul(obs)
}

/// Calculate the buffer size appropriate for this loop iteration, respecting
/// a `count=N` if present.
fn calc_loop_bsize(
    count: Option<Num>,
    rstat: &ReadStat,
    ibs: usize,
    ideal_bsize: usize,
) -> usize {
    match count {
        Some(Num::Blocks(rmax)) => {
            let rsofar = rstat.reads_complete + rstat.reads_partial;
            // `count=` is a user-supplied u64, so `count * ibs` can exceed
            // u64: saturate rather than wrap to a bogus (tiny) buffer size.
            let rremain = rmax.saturating_sub(rsofar);
            cmp::min(
                ideal_bsize as u64,
                rremain.saturating_mul(ibs as u64),
            ) as usize
        }
        Some(Num::Bytes(bmax)) => {
            // `iflag=count_bytes` limits input, so use bytes read.
            let bremain = bmax.saturating_sub(rstat.bytes_total);
            cmp::min(ideal_bsize as u64, bremain) as usize
        }
        None => ideal_bsize,
    }
}

/// Decide if the current progress is below a `count=N` limit or return
/// `true` if no such limit is set.
fn below_count_limit(
    count: Option<Num>,
    rstat: &ReadStat,
) -> bool {
    match count {
        Some(Num::Blocks(n)) => {
            rstat.reads_complete + rstat.reads_partial < n
        }
        Some(Num::Bytes(n)) => rstat.bytes_total < n,
        None => true,
    }
}

/// Canonicalized file name of `/dev/stdout`.
///
/// For example, if this process were invoked from the command line as
/// `dd`, then this function returns the [`OsString`] form of
/// `"/dev/stdout"`. However, if this process were invoked as `dd >
/// outfile`, then this function returns the canonicalized path to
/// `outfile`, something like `"/path/to/outfile"`.
fn stdout_canonicalized() -> OsString {
    match Path::new("/dev/stdout").canonicalize() {
        Ok(p) => p.into_os_string(),
        Err(_) => OsString::from("/dev/stdout"),
    }
}

/// Decide whether stdout is being redirected to a seekable file.
///
/// For example, if this process were invoked from the command line as
///
/// ```sh
/// dd if=/dev/zero bs=1 count=10 seek=5 > /dev/sda1
/// ```
///
/// where `/dev/sda1` is a seekable block device then this function
/// would return true. If invoked as
///
/// ```sh
/// dd if=/dev/zero bs=1 count=10 seek=5
/// ```
///
/// then this function would return false.
fn is_stdout_redirected_to_seekable_file() -> bool {
    let s = stdout_canonicalized();
    let p = Path::new(&s);
    match File::open(p) {
        Ok(mut f) => {
            f.stream_position().is_ok()
                && f.seek(SeekFrom::End(0)).is_ok()
                && f.rewind().is_ok()
        }
        Err(_) => false,
    }
}

#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    // The command line is kept for the caret in operand diagnostics.
    let (matches, diag_args) = uucore::clap_localization::handle_clap_result_with_diagnostics(
        uu_app(),
        args.collect(),
        1,
    )?;

    let settings: Settings = Parser::new().parse_with_diagnostics(
        matches
            .get_many::<String>(options::OPERANDS)
            .unwrap_or_default(),
        diag_args.as_deref(),
    )?;

    let i = match settings.infile {
        Some(ref infile) => {
            Input::new_file(Path::new(&infile), &settings)?
        }
        None => Input::new_stdin(&settings)?,
    };
    let o = match settings.outfile {
        Some(ref outfile) => {
            Output::new_file(Path::new(&outfile), &settings)?
        }
        None if is_stdout_redirected_to_seekable_file() => {
            Output::new_file_from_stdout(&settings)?
        }
        None => Output::new_stdout(&settings)?,
    };
    dd_copy(i, o).map_err_context(|| translate!("dd-error-io-error"))
}

pub fn uu_app() -> Command {
    Command::new("dd")
        .version(uucore::crate_version!())
        .help_template(uucore::localized_help_template(
            uucore::util_name(),
        ))
        .about(translate!("dd-about"))
        .override_usage(format_usage(&translate!("dd-usage")))
        .after_help(translate!("dd-after-help"))
        .infer_long_args(true)
        .arg(Arg::new(options::OPERANDS).num_args(1..))
}

#[cfg(test)]
mod tests {
    use crate::{calc_bsize, Output, Parser};

    use std::path::Path;

    #[test]
    fn bsize_test_primes() {
        let (n, m) = (7901, 7919);
        let res = calc_bsize(n, m);
        assert_eq!(res % n, 0);
        assert_eq!(res % m, 0);

        assert_eq!(res, n * m);
    }

    #[test]
    fn bsize_test_rel_prime_obs_greater() {
        let (n, m) = (7 * 5119, 13 * 5119);
        let res = calc_bsize(n, m);
        assert_eq!(res % n, 0);
        assert_eq!(res % m, 0);

        assert_eq!(res, 7 * 13 * 5119);
    }

    #[test]
    fn bsize_test_rel_prime_ibs_greater() {
        let (n, m) = (13 * 5119, 7 * 5119);
        let res = calc_bsize(n, m);
        assert_eq!(res % n, 0);
        assert_eq!(res % m, 0);

        assert_eq!(res, 7 * 13 * 5119);
    }

    #[test]
    fn bsize_test_3fac_rel_prime() {
        let (n, m) = (11 * 13 * 5119, 7 * 11 * 5119);
        let res = calc_bsize(n, m);
        assert_eq!(res % n, 0);
        assert_eq!(res % m, 0);

        assert_eq!(res, 7 * 11 * 13 * 5119);
    }

    #[test]
    fn bsize_test_ibs_greater() {
        let (n, m) = (512 * 1024, 256 * 1024);
        let res = calc_bsize(n, m);
        assert_eq!(res % n, 0);
        assert_eq!(res % m, 0);

        assert_eq!(res, n);
    }

    #[test]
    fn bsize_test_obs_greater() {
        let (n, m) = (256 * 1024, 512 * 1024);
        let res = calc_bsize(n, m);
        assert_eq!(res % n, 0);
        assert_eq!(res % m, 0);

        assert_eq!(res, m);
    }

    #[test]
    fn bsize_test_bs_eq() {
        let (n, m) = (1024, 1024);
        let res = calc_bsize(n, m);
        assert_eq!(res % n, 0);
        assert_eq!(res % m, 0);

        assert_eq!(res, m);
    }

    #[test]
    fn test_nocreat_causes_failure_when_ofile_doesnt_exist() {
        let args = &["conv=nocreat", "of=not-a-real.file"];
        let settings = Parser::new().parse(args).unwrap();
        assert!(
            Output::new_file(
                Path::new(settings.outfile.as_ref().unwrap()),
                &settings
            )
                .is_err()
        );
    }

    #[test]
    fn test_calc_loop_bsize_count_bytes() {
        use crate::progress::ReadStat;
        use crate::{calc_loop_bsize, Num};

        for (bytes_read, expected) in
            [(512, 488), (1000, 0), (1001, 0)]
        {
            let rstat = ReadStat {
                bytes_total: bytes_read,
                ..ReadStat::default()
            };
            assert_eq!(
                calc_loop_bsize(
                    Some(Num::Bytes(1000)),
                    &rstat,
                    512,
                    512
                ),
                expected
            );
        }
    }

    #[test]
    fn test_aligned_buf_is_aligned_and_sized() {
        use crate::AlignedBuf;

        // Sizes around and away from the 4096 chunk boundary.
        for size in [1, 511, 4096, 4097, 65536, (1 << 20) + 13] {
            let mut buf = AlignedBuf::new(size).unwrap();
            assert_eq!(buf.as_bytes().len(), size);
            assert_eq!(buf.as_mut_bytes().len(), size);
            // The alignment `O_DIRECT` reads rely on.
            assert_eq!(buf.as_bytes().as_ptr().addr() % 4096, 0);
        }
    }

    #[test]
    fn test_aligned_buf_zero_size() {
        use crate::AlignedBuf;

        let buf = AlignedBuf::new(0).unwrap();
        assert!(buf.as_bytes().is_empty());
    }
}
