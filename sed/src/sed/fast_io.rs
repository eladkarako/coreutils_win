// Zero-copy line-based I/O
//
// Abstractions that allow file lines to be processed and output
// in mmapped memory space.  By coalescing output requests an
// efficient write(2) system call can be issued for them, bypassing
// the copy required for output through BufWriter.
// Search for "main" to see a usage example.
//
// SPDX-License-Identifier: MIT
// Copyright (c) 2025 Diomidis Spinellis
//
// This file is part of the uutils sed package.
// It is licensed under the MIT License.
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use std::cell::Cell;
use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};

use std::marker::PhantomData;

use std::str;

use std::path::PathBuf;
use uucore::error::UError;

use uucore::error::USimpleError;

// Define two cursors for iterating over lines:
// - MmapLineCursor based on mmap(2),
// - ReadLineCursor based on BufReader.

/// Buffered line reader from any BufRead input.
pub struct ReadLineCursor {
    reader: Box<dyn BufRead>,
    buffer: Vec<u8>,
}

impl ReadLineCursor {
    /// Construct from anything that implements `Read`.
    fn new<R: Read + 'static>(r: R) -> Self {
        let buf = BufReader::new(r);
        Self {
            reader: Box::new(buf),
            buffer: Vec::new(),
        }
    }

    /// If a line is available, return it and its \n termination.
    fn get_line(&mut self) -> io::Result<Option<(Vec<u8>, bool)>> {
        self.buffer.clear();
        // read_line *includes* the '\n' if present
        let bytes_read = self
            .reader
            .read_until(b'\n', &mut self.buffer)?;
        if bytes_read == 0 {
            return Ok(None);
        }
        // O(1) check whether it ended in '\n'
        let has_newline = self.buffer.ends_with(b"\n");
        // strip it if you don’t want to expose it to the caller
        if has_newline {
            self.buffer.pop();
        }
        let line = std::mem::take(&mut self.buffer);
        Ok(Some((line, has_newline)))
    }

    /// Return true if the previously returned line was the last one.
    fn last_line(&mut self) -> io::Result<bool> {
        // FIXME(rust-lang#86423): Replace with BufRead::has_data_left()
        // when/if method becomes stable.
        Ok(self.reader.fill_buf()?.is_empty())
    }
}

/// A chunk of data that is input and can be output, often very efficiently
#[derive(Debug, PartialEq, Eq)]
pub struct IOChunk<'a> {
    utf8_verified: Cell<bool>, // True if the contents are valid UTF-8
    content: IOChunkContent<'a>,
}

impl<'a> IOChunk<'a> {
    /// Construct an IOChunk from the given content
    fn from_content(content: IOChunkContent<'a>) -> Self {
        Self {
            utf8_verified: Cell::new(false),
            content,
        }
    }

    /// Clear the object's contents, converting it into Owned if needed.
    pub fn clear(&mut self) {
        self.utf8_verified.set(true);
        match &mut self.content {
            IOChunkContent::Owned {
                content,
                has_newline,
                ..
            } => {
                content.clear();
                *has_newline = false;
            }
        }
    }

    /// Return true if the content is empty.
    pub fn is_empty(&self) -> bool {
        self.content.len() == 0
    }

    /// Return true if the content ends with a newline.
    pub fn is_newline_terminated(&self) -> bool {
        match &self.content {
            IOChunkContent::Owned { has_newline, .. } => {
                *has_newline
            }
        }
    }

    #[cfg(test)]
    /// Create an Owned newline-terminated IOChunk from a string.
    pub fn new_from_str(s: &str) -> Self {
        IOChunk {
            content: IOChunkContent::new_owned(
                s.as_bytes().to_vec(),
                true,
            ),
            utf8_verified: Cell::new(false),
        }
    }

    /// Set the object's contents to the specified string.
    /// Convert it into Owned if needed.
    pub fn set_to_string(
        &mut self,
        new_content: String,
        add_newline: bool,
    ) {
        self.set_to_bytes(new_content.into_bytes(), add_newline);
        self.utf8_verified.set(true);
    }

    /// Set the object's contents to the specified bytes.
    /// Convert it into Owned if needed.
    pub fn set_to_bytes(
        &mut self,
        new_content: Vec<u8>,
        add_newline: bool,
    ) {
        self.utf8_verified.set(false);
        match &mut self.content {
            IOChunkContent::Owned {
                content,
                has_newline,
                ..
            } => {
                *content = new_content;
                *has_newline = add_newline;
            }
        }
    }

    /// Return the content as a str.
    pub fn as_str(&self) -> Result<&str, Box<dyn UError>> {
        match &self.content {
            IOChunkContent::Owned { content, .. } => {
                str::from_utf8(content)
                    .map_err(|e| USimpleError::new(2, e.to_string()))
            }
        }
    }

    /// Return the raw byte content (always safe).
    pub fn as_bytes(&self) -> &[u8] {
        match &self.content {
            IOChunkContent::Owned { content, .. } => content,
        }
    }

    /// Convert content to the Owned variant if it's not already.
    pub fn ensure_owned(&mut self) -> Result<(), Box<dyn UError>> {
        match &self.content {
            IOChunkContent::Owned { .. } => Ok(()), // already owned
        }
    }

    /// Return mutable access to the content and has_newline fields.
    pub fn fields_mut(
        &mut self
    ) -> Result<(&mut Vec<u8>, &mut bool), Box<dyn UError>> {
        self.ensure_owned()?;

        match &mut self.content {
            IOChunkContent::Owned {
                content,
                has_newline,
                ..
            } => Ok((content, has_newline)),
            #[allow(unreachable_patterns)]
            _ => {
                unreachable!("ensure_owned should convert to Owned")
            }
        }
    }
}

/// Data to be written to a file. It can come from the mmapped
/// memory space, in which case it is tracked to allow coalescing
/// and bypassing BufWriter, or it can be other data from the process's
/// memory space.
#[derive(Debug, PartialEq, Eq)]
enum IOChunkContent<'a> {
    Owned {
        content: Vec<u8>,  // Line content without newline
        has_newline: bool, // True if \n-terminated
        _phantom: PhantomData<&'a ()>, // Silence E0392 warning
    },
}

impl IOChunkContent<'_> {
    /// Construct a new Owned chunk.
    pub fn new_owned(
        content: Vec<u8>,
        has_newline: bool,
    ) -> Self {
        IOChunkContent::Owned {
            content,
            has_newline,
            // Avoid E0063 missing _phantom initialization errors
            _phantom: PhantomData,
        }
    }

    /// Return the content's length (in bytes or characters).
    pub fn len(&self) -> usize {
        match self {
            IOChunkContent::Owned { content, .. } => content.len(),
        }
    }
}

/// Unified reader that uses mmap when possible, falls back to buffered reading.
pub enum LineReader<'a> {
    ReadInput(ReadLineCursor),
    _Phantom(PhantomData<&'a ()>),
}

/// Return a LineReader that uses the ReadInput method fot the specified file.
fn line_reader_read_input(
    file: File
) -> io::Result<LineReader<'static>> {
    let boxed: Box<dyn Read> = Box::new(file);
    let reader = BufReader::new(boxed);
    Ok(LineReader::ReadInput(ReadLineCursor::new(reader)))
}

impl<'a> LineReader<'a> {
    /// Open the specified file for line input.
    // Use "-" to read from the standard input.
    pub fn open(path: &PathBuf) -> io::Result<Self> {
        if path.as_os_str() == "-" {
            let stdin = io::stdin();
            let boxed: Box<dyn Read> = Box::new(stdin.lock());
            let reader = BufReader::new(boxed);
            return Ok(LineReader::ReadInput(ReadLineCursor::new(
                reader,
            )));
        }

        let file = File::open(path)?;

        line_reader_read_input(file)
    }

    /// Open the specified file to read as a stream.
    #[cfg(test)]
    pub fn open_stream(path: &PathBuf) -> io::Result<Self> {
        let file = File::open(path)?;
        line_reader_read_input(file)
    }

    /// Return the next line, if available.
    pub fn get_line(&mut self) -> io::Result<Option<IOChunk<'a>>> {
        match self {
            LineReader::ReadInput(cursor) => {
                if let Some((line, _has_newline)) =
                    cursor.get_line()?
                {
                    let chunk = IOChunk::from_content(
                        IOChunkContent::new_owned(
                            line,
                            _has_newline,
                        ),
                    );
                    Ok(Some(chunk))
                } else {
                    Ok(None)
                }
            }

            LineReader::_Phantom(_) => {
                unreachable!("_Phantom should never be constructed")
            }
        }
    }

    /// Return true if the previously returned line was the last one.
    pub fn last_line(&mut self) -> io::Result<bool> {
        match self {
            LineReader::ReadInput(cursor) => cursor.last_line(),

            LineReader::_Phantom(_) => {
                unreachable!("_Phantom should never be constructed")
            }
        }
    }
}

pub trait OutputWrite: Write {}

impl<T: Write> OutputWrite for T {}

/// Abstraction for outputting data, potentially from the mmapped file.
/// Output is buffered and written through [`BufWriter`].
pub struct OutputBuffer {
    out: BufWriter<Box<dyn OutputWrite + 'static>>, // Where to write
    // True when the last write didn't end with \n; the \n is deferred so
    // that commands like `p` don't emit a spurious newline under -n.
    pending_newline: bool,
    #[cfg(test)]
    low_level_flushes: usize, // Number of system call flushes
}

impl OutputBuffer {
    pub fn new(w: Box<dyn OutputWrite + 'static>) -> Self {
        Self {
            out: BufWriter::new(w),
            pending_newline: false,
            #[cfg(test)]
            low_level_flushes: 0,
        }
    }

    /// Schedule the specified String or &str for eventual output
    pub fn write_str<S: Into<String>>(
        &mut self,
        s: S,
    ) -> io::Result<()> {
        let mut s = s.into();
        let has_newline = s.ends_with('\n');
        if has_newline {
            s.truncate(s.len() - 1);
        }
        self.write_chunk(&IOChunk::from_content(
            IOChunkContent::new_owned(s.into_bytes(), has_newline),
        ))
    }

    /// Schedule the specified bytes for eventual output.
    pub fn write_bytes(
        &mut self,
        bytes: &[u8],
    ) -> io::Result<()> {
        let (content, has_newline) = if bytes.ends_with(b"\n") {
            (&bytes[..bytes.len() - 1], true)
        } else {
            (bytes, false)
        };
        self.write_line(content, has_newline)
    }

    /// Schedule the specified line for eventual output, followed by a
    /// newline if `has_newline` is set
    pub fn write_line(
        &mut self,
        content: &[u8],
        has_newline: bool,
    ) -> io::Result<()> {
        self.write_chunk(&IOChunk::from_content(
            IOChunkContent::new_owned(content.to_vec(), has_newline),
        ))
    }

    /// Schedule the specified text for output unchanged, after any
    /// deferred newline.
    pub fn write_raw(
        &mut self,
        bytes: &[u8],
    ) -> io::Result<()> {
        self.flush_pending_newline()?;

        self.out.write_all(bytes)
    }

    /// Copy the specified file to the output, after any deferred newline.
    pub fn copy_file(
        &mut self,
        path: &PathBuf,
    ) -> io::Result<()> {
        // As in GNU sed, write the deferred newline even when the file is
        // empty or cannot be read.
        self.write_raw(b"")?;

        let Ok(file) = File::open(path) else {
            // Per POSIX, if the file can't be read treat it as empty.
            return Ok(());
        };

        let mut reader = BufReader::new(file);
        io::copy(&mut reader, &mut self.out)?;
        Ok(())
    }
}

/// Implementation of the std::io::Write trait
impl Write for OutputBuffer {
    fn write(
        &mut self,
        buf: &[u8],
    ) -> io::Result<usize> {
        self.write_bytes(buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flush()
    }
}

impl OutputBuffer {
    /// Schedule the specified output chunk for eventual output
    pub fn write_chunk(
        &mut self,
        chunk: &IOChunk,
    ) -> io::Result<()> {
        if chunk.is_empty() && !chunk.is_newline_terminated() {
            return Ok(());
        }

        if self.pending_newline {
            self.out.write_all(b"\n")?;
            self.pending_newline = false;
        }

        match &chunk.content {
            IOChunkContent::Owned {
                content,
                has_newline,
                ..
            } => {
                self.out.write_all(content)?;
                if *has_newline {
                    self.out.write_all(b"\n")?;
                }
                self.pending_newline = !has_newline;
                Ok(())
            }
        }
    }

    /// Write a deferred newline if the last output didn't end with one.
    pub fn flush_pending_newline(&mut self) -> io::Result<()> {
        if self.pending_newline {
            self.out.write_all(b"\n")?;
            self.pending_newline = false;
        }
        Ok(())
    }

    /// Flush everything: pending mmap and buffered data.
    pub fn flush(&mut self) -> io::Result<()> {
        self.out.flush() // then flush buffered data
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;
    use std::fs;

    use std::io::{Seek, SeekFrom};

    use tempfile::tempfile;
    use tempfile::NamedTempFile;

    #[test]
    fn test_owned_line_output() -> io::Result<()> {
        let tmp = NamedTempFile::new()?;
        {
            let file = tmp.reopen()?;
            let mut out = OutputBuffer::new(Box::new(file));
            out.write_str("foo\n")?;
            out.write_str("bar\n")?;
            out.flush()?;
            assert_eq!(out.low_level_flushes, 0);
        } // File closes here as it leaves the scope

        let contents = fs::read(tmp.path())?;
        assert_eq!(contents.as_slice(), b"foo\nbar\n");
        Ok(())
    }

    #[rstest]
    #[case::test_small_file_unterminated(LineReader::open)]
    #[case::test_small_file_unterminated_stream(
        LineReader::open_stream
    )]
    fn test_small_file_unterminated(
        #[case] open_reader: fn(&PathBuf) -> io::Result<LineReader>
    ) -> io::Result<()> {
        // Create and fill the input temp file:
        let mut input = NamedTempFile::new()?;
        write!(
            input,
            "first line\nsecond line\nlast line (unterminated)"
        )?;
        input.flush()?;
        let input_path = input.path().to_path_buf();

        // Open reader on input file:
        let mut reader = open_reader(&input_path)?;

        // Create the output temp file (empty):
        let output = NamedTempFile::new()?;
        let output_path = output.path().to_path_buf();
        let out_file = File::create(&output_path)?;

        // Wrap it in your OutputBuffer and run the loop:
        let mut out = OutputBuffer::new(Box::new(out_file));
        let mut nline = 0;
        while let Some(chunk) = reader.get_line()? {
            out.write_chunk(&chunk)?;
            nline += 1;
        }
        assert_eq!(nline, 3);

        out.flush()?;
        assert_eq!(out.low_level_flushes, 0);

        // Verify that files match:
        let expected = fs::read(&input_path)?;
        let actual = fs::read(&output_path)?;
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn test_stream_read() -> std::io::Result<()> {
        // Create temporary file with known contents
        let mut tmp = NamedTempFile::new()?;
        write!(tmp, "first line\nsecond line\nlast line\n")?;
        tmp.flush()?;

        let path = tmp.path().to_path_buf();
        let mut reader = LineReader::open_stream(&path)?;

        // Verify the reader's operation
        if let Some(IOChunk {
                        content:
                        IOChunkContent::Owned {
                            content,
                            has_newline,
                            ..
                        },
                        utf8_verified,
                        ..
                    }) = reader.get_line()?
        {
            assert_eq!(content, b"first line");
            assert_eq!(content.len(), 10);
            assert!(has_newline);
            assert!(!utf8_verified.get());
            assert!(!reader.last_line().unwrap());
        } else {
            panic!("Expected IOChunkContent::Owned");
        }

        if let Some(IOChunk {
                        content:
                        IOChunkContent::Owned {
                            content,
                            has_newline,
                            ..
                        },
                        ..
                    }) = reader.get_line()?
        {
            assert_eq!(content, b"second line");
            assert!(has_newline);
            assert!(!reader.last_line().unwrap());
        } else {
            panic!("Expected IOChunkContent::Owned");
        }

        if let Some(content) = reader.get_line()? {
            assert_eq!(content.as_str().unwrap(), "last line");
            assert!(reader.last_line().unwrap());
        } else {
            panic!("Expected IOChunk");
        }

        assert_eq!(reader.get_line()?, None);

        Ok(())
    }

    // is_newline_terminated, is_empty
    #[rstest]
    #[case::test_owned_newline_terminated_non_empty(
        b"line", true, false
    )]
    #[case::test_owned_newline_terminated_empty(b"", true, true)]
    #[case::test_owned_not_newline_terminated(b"line", false, false)]
    fn test_owned_newline_terminated(
        #[case] content: &[u8],
        #[case] has_newline: bool,
        #[case] expected_empty: bool,
    ) {
        let chunk = IOChunk::from_content(
            IOChunkContent::new_owned(content.to_vec(), has_newline),
        );
        assert_eq!(chunk.is_newline_terminated(), has_newline);
        assert_eq!(chunk.is_empty(), expected_empty);
    }

    // ensure_owned()
    #[test]
    fn test_ensure_owned_on_owned() {
        let mut chunk =
            IOChunk::from_content(IOChunkContent::new_owned(
                b"already owned".to_vec(),
                true,
            ));

        let result = chunk.ensure_owned();
        assert!(result.is_ok());

        // Content must be unchanged
        match &chunk.content {
            IOChunkContent::Owned {
                content,
                has_newline,
                ..
            } => {
                assert_eq!(content, b"already owned");
                assert!(*has_newline);
            }
        }
    }

    // fields_mut
    #[test]
    fn test_fields_mut_on_owned() {
        let mut chunk = IOChunk::from_content(
            IOChunkContent::new_owned(b"hello".to_vec(), false),
        );

        let (s, _) = chunk.fields_mut().unwrap();
        s.extend_from_slice(b" world");

        assert_eq!(chunk.as_str().unwrap(), "hello world");
    }

    #[rstest]
    #[case::test_fields_mut_on_mmap_input_valid_utf8(
        "foo", "foo\n", "bar", "foobar"
    )]
    #[case::test_fields_mut_on_utf8_multibyte(
        "Ζωντανά!",
        "Ζωντανά!\n",
        " Δεδομένα",
        "Ζωντανά! Δεδομένα"
    )]
    #[rstest]
    #[case::subrange(
        b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ",
        b"",
        10,
        16,
        b"ABCDEFGHIJKLMNOP"
    )]
    #[case::appends_after_existing_data(
        b"abcdefghijklmnopqrstuvwxyz",
        b"PRE:",
        5,
        10,
        b"PRE:fghijklmno"
    )]

    ///////////////////////////////
    // Unit tests for write_chunk()
    ///////////////////////////////

    fn new_for_test() -> (OutputBuffer, std::fs::File) {
        let file = tempfile().unwrap();
        let buf = OutputBuffer {
            out: BufWriter::new(Box::new(file.try_clone().unwrap())),

            pending_newline: false,
            low_level_flushes: 0,
        };
        (buf, file)
    }

    fn make_owned_chunk(
        s: &str,
        has_nl: bool,
    ) -> IOChunk<'_> {
        IOChunk {
            utf8_verified: Cell::new(true),
            content: IOChunkContent::Owned {
                content: s.as_bytes().to_vec(),
                has_newline: has_nl,
                _phantom: PhantomData,
            },
        }
    }

    #[rstest]
    #[case::owned_without_newline("hello", false, "hello")]
    #[case::owned_with_newline("world", true, "world\n")]
    fn owned_chunk_output(
        #[case] text: &str,
        #[case] has_nl: bool,
        #[case] expected: &str,
    ) {
        let (mut buf, mut file) = new_for_test();
        let chunk = make_owned_chunk(text, has_nl);
        buf.write_chunk(&chunk).unwrap();

        buf.out.flush().unwrap();
        file.seek(SeekFrom::Start(0)).unwrap();
        let mut out = String::new();
        file.read_to_string(&mut out).unwrap();

        assert_eq!(out, expected);
    }

    // pending_newline is injected between two no-newline chunks
    #[test]
    fn pending_newline_injected_between_chunks() {
        let (mut buf, mut file) = new_for_test();
        buf.write_chunk(&make_owned_chunk("first", false))
           .unwrap();
        buf.write_chunk(&make_owned_chunk("second", true))
           .unwrap();
        buf.out.flush().unwrap();
        file.seek(SeekFrom::Start(0)).unwrap();
        let mut out = String::new();
        file.read_to_string(&mut out).unwrap();
        assert_eq!(out, "first\nsecond\n");
    }

    // flush_pending_newline emits the deferred newline
    #[test]
    fn flush_pending_newline_emits_newline() {
        let (mut buf, mut file) = new_for_test();
        buf.write_chunk(&make_owned_chunk("foo", false))
           .unwrap();
        assert!(buf.pending_newline);
        buf.flush_pending_newline().unwrap();
        assert!(!buf.pending_newline);
        buf.out.flush().unwrap();
        file.seek(SeekFrom::Start(0)).unwrap();
        let mut out = String::new();
        file.read_to_string(&mut out).unwrap();
        assert_eq!(out, "foo\n");
    }

    // write_str strips trailing newline and sets pending_newline correctly
    #[test]
    fn write_str_with_trailing_newline() {
        let (mut buf, mut file) = new_for_test();
        buf.write_str("bar\n").unwrap();
        assert!(!buf.pending_newline);
        buf.out.flush().unwrap();
        file.seek(SeekFrom::Start(0)).unwrap();
        let mut out = String::new();
        file.read_to_string(&mut out).unwrap();
        assert_eq!(out, "bar\n");
    }

    #[test]
    fn write_str_without_trailing_newline() {
        let (mut buf, mut file) = new_for_test();
        buf.write_str("baz").unwrap();
        assert!(buf.pending_newline);
        buf.flush_pending_newline().unwrap();
        buf.out.flush().unwrap();
        file.seek(SeekFrom::Start(0)).unwrap();
        let mut out = String::new();
        file.read_to_string(&mut out).unwrap();
        assert_eq!(out, "baz\n");
    }
}
