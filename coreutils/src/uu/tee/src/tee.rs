// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore BADF nopipe

use std::ffi::OsString;
use std::fs::OpenOptions;
use std::io::{self, Error, ErrorKind, Write};
use std::path::PathBuf;
use uucore::display::Quotable;
use uucore::error::{UResult, strip_errno};
use uucore::{show_error, translate};

mod cli;

pub use crate::cli::uu_app;
use crate::cli::{Options, OutputErrorMode, options};

#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let matches = uucore::clap_localization::handle_clap_result(
        uu_app(),
        args,
    )?;

    let append = matches.get_flag(options::APPEND);
    let ignore_interrupts =
        matches.get_flag(options::IGNORE_INTERRUPTS);
    let ignore_pipe_errors =
        matches.get_flag(options::IGNORE_PIPE_ERRORS);
    let output_error = matches
        .get_one::<String>(options::OUTPUT_ERROR)
        .map(|s| match s.as_str() {
            "warn" => OutputErrorMode::Warn,
            "warn-nopipe" => OutputErrorMode::WarnNoPipe,
            "exit" => OutputErrorMode::Exit,
            "exit-nopipe" => OutputErrorMode::ExitNoPipe,
            _ => unreachable!("clap excluded it"),
        })
        .or_else(|| {
            ignore_pipe_errors.then_some(OutputErrorMode::WarnNoPipe)
        });

    let files = matches
        .get_many::<OsString>(options::FILE)
        .map_or_default(|v| v.cloned().collect());

    let options = Options {
        append,
        ignore_interrupts,
        ignore_pipe_errors,
        files,
        output_error,
    };

    tee(&options).map_err(|()| 1.into())
}

fn tee(options: &Options) -> Result<(), ()> {
    let mut writers: Vec<NamedWriter> = options
        .files
        .iter()
        .filter_map(|file| {
            open(file, options.append, options.output_error.as_ref())
        })
        .collect::<io::Result<Vec<NamedWriter>>>()
        .map_err(|_| ())?;
    let all_open_succeed = writers.len() == options.files.len();

    writers.insert(
        0,
        NamedWriter {
            name: translate!("tee-standard-output").into(),

            inner: Writer::Stdout(io::stdout()),
        },
    );

    let mut output = MultiWriter::new(writers, options.output_error);

    // don't use io::copy since content of 1 read should be immediately written for posix requirement
    output.copy_unbuffered()?;
    if all_open_succeed && output.ignored_errors == 0 {
        return Ok(());
    }
    Err(())
}

/// Tries to open the indicated file and return it. Reports an error if that's not possible.
/// If that error should lead to program termination, this function returns Some(Err()),
/// otherwise it returns None.
fn open(
    name: &OsString,
    append: bool,
    output_error: Option<&OutputErrorMode>,
) -> Option<io::Result<NamedWriter>> {
    let path = PathBuf::from(name);
    let mut options = OpenOptions::new();
    let mode = if append {
        options.append(true)
    } else {
        options.truncate(true)
    };
    match mode
        .write(true)
        .create(true)
        .open(path.as_path())
    {
        Ok(file) => Some(Ok(NamedWriter {
            inner: Writer::File(file),
            name: name.clone(),
        })),
        Err(f) => {
            show_error!(
                "{}: {}",
                name.maybe_quote(),
                strip_errno(&f)
            );
            match output_error {
                Some(
                    OutputErrorMode::Exit
                    | OutputErrorMode::ExitNoPipe,
                ) => Some(Err(f)),
                _ => None,
            }
        }
    }
}

struct MultiWriter {
    writers: Vec<NamedWriter>,
    output_error_mode: Option<OutputErrorMode>,
    ignored_errors: usize,
}

impl MultiWriter {
    /// Copies all bytes from the input buffer to the output buffer
    /// without buffering which is POSIX requirement.
    ///
    /// Standard output is written on the calling thread; every file gets its
    /// own writer thread and a two-block queue, so a slow disk or pipe does
    /// not hold up the others while the read loop keeps moving.
    pub fn copy_unbuffered(&mut self) -> Result<(), ()> {
        use io::Read as _;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::mpsc::{self, SyncSender};

        const BUF_SIZE: usize = 32 * 1024;
        const QUEUE_DEPTH: usize = 2;

        let mut writers = std::mem::take(&mut self.writers);
        let mut stdout = writers
            .iter()
            .position(|writer| {
                matches!(&writer.inner, Writer::Stdout(_))
            })
            .map(|index| writers.remove(index));

        let (error_tx, error_rx) =
            mpsc::channel::<(OsString, Error)>();
        let aborted = AtomicBool::new(false);
        let mode = self.output_error_mode;
        let mut input = io::stdin();
        let mut buf = [0u8; BUF_SIZE];

        let copied = std::thread::scope(|scope| -> Result<(), ()> {
            let mut senders: Vec<SyncSender<Arc<[u8]>>> = Vec::new();

            for mut writer in writers {
                let (tx, rx) =
                    mpsc::sync_channel::<Arc<[u8]>>(QUEUE_DEPTH);
                let error_tx = error_tx.clone();
                let aborted = &aborted;

                scope.spawn(move || {
                    while let Ok(block) = rx.recv() {
                        if aborted.load(Ordering::Relaxed) {
                            break;
                        }
                        if let Err(err) =
                            writer.inner.write_all(&block)
                        {
                            let _ =
                                error_tx.send((writer.name, err));
                            break;
                        }
                    }
                });

                senders.push(tx);
            }

            // Only the worker threads hold senders from here on.
            drop(error_tx);

            loop {
                if self.collect_errors(&error_rx) {
                    aborted.store(true, Ordering::Relaxed);
                    return Err(());
                }

                let len = match input.read(&mut buf) {
                    Ok(0) => return Ok(()),
                    Ok(len) => len,
                    Err(err)
                    if err.kind() == ErrorKind::Interrupted =>
                        {
                            continue;
                        }
                    Err(err) => {
                        show_error!(
                            "{}",
                            translate!(
                                "tee-error-stdin",
                                "error" => strip_errno(&err)
                            )
                        );
                        aborted.store(true, Ordering::Relaxed);
                        return Err(());
                    }
                };

                if let Some(writer) = &mut stdout
                    && let Err(err) =
                    writer.inner.write_all(&buf[..len])
                {
                    let name = writer.name.clone();
                    if process_error(
                        mode,
                        &err,
                        &name,
                        &mut self.ignored_errors,
                    )
                        .is_ok()
                    {
                        stdout = None;
                    } else {
                        aborted.store(true, Ordering::Relaxed);
                        return Err(());
                    }
                }

                if senders.is_empty() && stdout.is_none() {
                    // Every output is gone; nothing left to copy.
                    return Ok(());
                }

                let block: Arc<[u8]> = Arc::from(&buf[..len]);
                let mut index = 0;
                while index < senders.len() {
                    if senders[index]
                        .send(Arc::clone(&block))
                        .is_err()
                    {
                        // The worker reported its error and exited.
                        senders.remove(index);
                    } else {
                        index += 1;
                    }
                }
            }
        });

        // Collect what the workers reported while the scope joined them.
        if self.collect_errors(&error_rx) {
            return Err(());
        }

        copied
    }

    fn new(
        writers: Vec<NamedWriter>,
        output_error_mode: Option<OutputErrorMode>,
    ) -> Self {
        Self {
            writers,
            output_error_mode,
            ignored_errors: 0,
        }
    }

    /// Report every queued worker error; true when one of them must abort.
    fn collect_errors(
        &mut self,
        errors: &std::sync::mpsc::Receiver<(OsString, Error)>,
    ) -> bool {
        let mut abort = false;
        while let Ok((name, err)) = errors.try_recv() {
            if process_error(
                self.output_error_mode,
                &err,
                &name,
                &mut self.ignored_errors,
            )
                .is_err()
            {
                abort = true;
            }
        }

        abort
    }
}

fn process_error(
    mode: Option<OutputErrorMode>,
    e: &Error,
    name: &OsString,
    ignored_errors: &mut usize,
) -> Result<(), ()> {
    let ignore_pipe = matches!(
        mode,
        None | Some(
            OutputErrorMode::WarnNoPipe
                | OutputErrorMode::ExitNoPipe
        )
    );

    if ignore_pipe && e.kind() == ErrorKind::BrokenPipe {
        return Ok(());
    }
    show_error!("{}: {}", name.maybe_quote(), strip_errno(e));
    if let Some(
        OutputErrorMode::Exit | OutputErrorMode::ExitNoPipe,
    ) = mode
    {
        Err(())
    } else {
        *ignored_errors += 1;
        Ok(())
    }
}

enum Writer {
    File(std::fs::File),

    Stdout(io::Stdout),
}

impl Writer {
    pub fn write_all(
        &mut self,
        buf: &[u8],
    ) -> io::Result<()> {
        match self {
            // File does not have line buffering
            Self::File(f) => f.write_all(buf),

            Self::Stdout(s) => {
                s.write_all(buf)?;
                // needs unsafe to remove buffering... flush after write_all to keep overhead minimal
                s.flush()
            }
        }
    }
}

struct NamedWriter {
    inner: Writer,
    pub name: OsString,
}
