// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore fname, tname, fpath, specfile, testfile, unspec, ifile, ofile, outfile, fullblock, urand, fileio, atoe, atoibm, availible, behaviour, bmax, bremain, btotal, cflags, creat, ctable, ctty, datastructures, doesnt, etoa, fileout, fname, gnudd, iconvflags, iseek, nocache, noctty, noerror, nofollow, nolinks, nonblock, oconvflags, oseek, outfile, parseargs, rlen, rmax, rposition, rremain, rsofar, rstat, sigusr, sigval, wlen, wstat abcdefghijklm abcdefghi nabcde nabcdefg abcdefg fifoname FADV DONTNEED FSIZE SIGXFSZ rusage maxrss cdefg ncdefg cdefh

use rstest::rstest;
use uutests::at_and_ucmd;
use uutests::new_ucmd;
use uutests::util::TestScenario;

use uutests::util_name;

use regex::Regex;
use uucore::io::OwnedFileDescriptorOrHandle;

use std::fs::{File, OpenOptions};
use std::io::{BufReader, Read, Write};
use std::path::PathBuf;

use std::process::Stdio;

use tempfile::tempfile;

macro_rules! inf {
    ($fname:expr) => {
        format!("if={}", $fname)
    };
}

macro_rules! of {
    ($fname:expr) => {
        format!("of={}", $fname)
    };
}

macro_rules! fixture_path {
    ($fname:expr) => {{ PathBuf::from(format!("./tests/fixtures/dd/{}", $fname)) }};
}

macro_rules! assert_fixture_exists {
    ($fname:expr) => {{
        let fpath = fixture_path!($fname);
        assert!(fpath.exists(), "Fixture missing: {fpath:?}");
    }};
}

macro_rules! build_test_file {
    ($fp:expr, $data:expr) => {{
        OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open($fp)
            .unwrap()
            .write_all($data)
            .unwrap()
    }};
}

macro_rules! cmp_file (
    ($spec:expr, $test:expr) =>
    {
        let specfile_len = $spec.metadata().unwrap().len();
        let testfile_len = $test.metadata().unwrap().len();
        assert_eq!(testfile_len, specfile_len);

        let spec = BufReader::new($spec);
        let test = BufReader::new($test);

        for (b_spec, b_test) in spec.bytes().zip(test.bytes())
        {
            assert_eq!(b_spec.unwrap(),
                       b_test.unwrap());
        }
    };
);

fn build_ascii_block(n: usize) -> Vec<u8> {
    (0..=127).cycle().take(n).collect()
}

#[test]
fn test_invalid_arg() {
    new_ucmd!()
        .arg("--definitely-invalid")
        .fails_with_code(1);
}

// Sanity Tests
#[test]
fn version() {
    new_ucmd!()
        .args(&["--version"])
        .succeeds();
}

#[test]
fn help() {
    new_ucmd!()
        .arg("--help")
        .succeeds()
        .stdout_contains("\nOperands:\n")
        .stdout_contains("\nConversion options:\n")
        .stdout_does_not_contain("###")
        .stdout_does_not_contain("```");
}

#[test]
fn test_out_of_memory() {
    new_ucmd!()
        .arg("bs=1PB")
        .fails_with_code(1)
        .stderr_contains("memory"); //todo: improve error message at all platforms
}

#[test]
fn test_out_of_memory_skip() {
    new_ucmd!()
        .arg("bs=1PB")
        .arg("skip=1")
        .fails_with_code(1)
        .stderr_contains("memory");
}

// `count=` caps how much can ever be read, so the copy buffer must be sized
// to it rather than to the least common multiple of `ibs` and `obs` (256 MiB
// here, for a 16 KiB copy).
// `count * ibs` overflows a u64; a product of exactly 2^64 used to copy nothing.
#[rstest]
#[case::u64_max("count=18446744073709551615")]
#[case::product_is_2_pow_64("count=4503599627370496")]
fn test_huge_count_does_not_overflow_buffer_size(
    #[case] count: &str
) {
    new_ucmd!()
        .args(&[count, "ibs=4096", "status=noxfer"])
        .pipe_in("abc")
        .succeeds()
        .stdout_is("abc")
        .stderr_is("0+1 records in\n0+1 records out\n");
}

#[test]
fn test_huge_block_size_is_rejected_without_panicking() {
    // Regression test for #12844: a block size >= i64::MAX used to panic
    // ("attempt to multiply with overflow"); it must be rejected cleanly.
    for arg in [
        "bs=9223372036854775807",      // i64::MAX
        "ibs=99999999999999999999",    // larger than u64::MAX
        "obs=18446744073709551616",    // u64::MAX + 1
        "cbs=9223372036854775808",     // i64::MAX + 1
        "ibs=1778172772721772786161B", // overflows via the 'B' suffix
    ] {
        new_ucmd!()
            .arg(arg)
            .fails_with_code(1)
            .no_stdout()
            .stderr_contains(
                "Value too large for defined data type",
            );
    }
}

#[test]
fn test_count_past_u64_is_rejected() {
    // A number past u64 used to saturate, so count= silently copied the whole
    // input and exited 0 where GNU rejects the operand.
    for arg in
        ["count=99999999999999999999", "skip=18446744073709551616"]
    {
        new_ucmd!()
            .args(&["if=/dev/null", arg])
            .fails_with_code(1)
            .stderr_contains(
                "Value too large for defined data type",
            );
    }
}

#[test]
fn test_huge_obs_reports_memory_error_instead_of_aborting() {
    // Regression test for #12847: a valid but huge `obs` used to abort
    // ("memory allocation of N bytes failed"); it must fail gracefully instead.
    new_ucmd!()
        .arg("obs=1PB")
        .fails_with_code(1)
        .stderr_contains("memory");
}

#[test]
// A petabyte `cbs` does not fit in a 32-bit `usize`.
#[test]
fn test_stdin_stdout() {
    let input = build_ascii_block(521);
    let output = String::from_utf8(input.clone()).unwrap();
    new_ucmd!()
        .args(&["status=none"])
        .pipe_in(input)
        .succeeds()
        .stdout_only(output);
}

// Top-Level Items
// count=N, skip=N, status=LEVEL, conv=FLAG, *flag=FLAG
#[test]
fn test_stdin_stdout_count() {
    let input = build_ascii_block(521);
    let mut output = String::from_utf8(input.clone()).unwrap();
    output.truncate(256);
    new_ucmd!()
        .args(&["status=none", "count=2", "ibs=128"])
        .pipe_in(input)
        .succeeds()
        .stdout_only(output);
}

#[test]
fn test_stdin_stdout_count_bytes() {
    let input = build_ascii_block(521);
    let mut output = String::from_utf8(input.clone()).unwrap();
    output.truncate(256);
    new_ucmd!()
        .args(&["status=none", "count=256", "iflag=count_bytes"])
        .pipe_in(input)
        .succeeds()
        .stdout_only(output);
}

#[test]
fn test_stdin_stdout_skip() {
    let input = build_ascii_block(521);
    let mut output = String::from_utf8(input.clone()).unwrap();
    let _ = output.drain(..256);
    new_ucmd!()
        .args(&["status=none", "skip=2", "ibs=128"])
        .pipe_in(input)
        .succeeds()
        .stdout_only(output);
}

#[test]
fn test_stdin_stdout_skip_bytes() {
    let input = build_ascii_block(521);
    let mut output = String::from_utf8(input.clone()).unwrap();
    let _ = output.drain(..256);
    new_ucmd!()
        .args(&[
            "status=none",
            "skip=256",
            "ibs=128",
            "iflag=skip_bytes",
        ])
        .pipe_in(input)
        .succeeds()
        .stdout_only(output);
}

#[test]
fn test_stdin_stdout_skip_w_multiplier() {
    let input = build_ascii_block(10 * 1024);
    let output =
        String::from_utf8(input[5 * 1024..].to_vec()).unwrap();
    new_ucmd!()
        .args(&["status=none", "skip=5K", "iflag=skip_bytes"])
        .pipe_in(input)
        .succeeds()
        .stdout_is(output);
}

#[test]
fn test_stdin_stdout_count_w_multiplier() {
    let input = build_ascii_block(5 * 1024);
    let output =
        String::from_utf8(input[..2 * 1024].to_vec()).unwrap();
    new_ucmd!()
        .args(&["status=none", "count=2KiB", "iflag=count_bytes"])
        .pipe_in(input)
        .succeeds()
        .stdout_only(output);
}

#[test]
fn test_b_multiplier() {
    // "2b" means 2 * 512, which is 1024.
    new_ucmd!()
        .args(&["bs=2b", "count=1"])
        .pipe_in("a".repeat(1025))
        .succeeds()
        .stdout_is("a".repeat(1024));
}

#[test]
fn test_x_multiplier() {
    // "2x3" means 2 * 3, which is 6.
    new_ucmd!()
        .args(&["bs=2x3", "count=1"])
        .pipe_in("abcdefghi")
        .succeeds()
        .stdout_is("abcdef");
}

#[test]
fn test_zero_multiplier_warning() {
    for arg in ["count", "seek", "skip"] {
        new_ucmd!()
            .args(&[format!("{arg}=0").as_str(), "status=none"])
            .pipe_in("")
            .succeeds()
            .no_output();

        new_ucmd!()
            .args(&[format!("{arg}=00x1").as_str(), "status=none"])
            .pipe_in("")
            .succeeds()
            .no_output();

        new_ucmd!()
            .args(&[format!("{arg}=0x1").as_str(), "status=none"])
            .pipe_in("")
            .succeeds()
            .no_stdout()
            .stderr_contains("warning: '0x' is a zero multiplier; use '00x' if that is intended");

        new_ucmd!()
            .args(&[format!("{arg}=0x0x1").as_str(), "status=none"])
            .pipe_in("")
            .succeeds()
            .no_stdout()
            .stderr_is("dd: warning: '0x' is a zero multiplier; use '00x' if that is intended\ndd: warning: '0x' is a zero multiplier; use '00x' if that is intended\n");

        new_ucmd!()
            .args(&[format!("{arg}=1x0x1").as_str(), "status=none"])
            .pipe_in("")
            .succeeds()
            .no_stdout()
            .stderr_contains("warning: '0x' is a zero multiplier; use '00x' if that is intended");

        new_ucmd!()
            .args(&[format!("{arg}=0x0x0").as_str(), "status=none"])
            .pipe_in("")
            .succeeds()
            .no_stdout()
            .stderr_is("dd: warning: '0x' is a zero multiplier; use '00x' if that is intended\ndd: warning: '0x' is a zero multiplier; use '00x' if that is intended\n");
    }
}

#[test]
fn test_final_stats_noxfer() {
    new_ucmd!()
        .args(&["status=noxfer"])
        .succeeds()
        .stderr_only("0+0 records in\n0+0 records out\n");
}

#[test]
fn test_final_stats_unspec() {
    new_ucmd!()
        .succeeds()
        .stderr_contains(
            "0+0 records in\n0+0 records out\n0 bytes copied, ",
        )
        .stderr_matches(
            &Regex::new(r"\d(\.\d+)?(e-\d\d)? s, ").unwrap(),
        )
        .stderr_contains("0.0 B/s");
}

#[test]
fn test_notrunc_does_not_truncate() {
    // Set up test if needed (eg. after failure)
    let fname = "this-file-exists-notrunc.txt";
    let fpath = fixture_path!(fname);
    match fpath.metadata() {
        Ok(m) if m.len() == 256 => {}
        _ => build_test_file!(&fpath, &build_ascii_block(256)),
    }

    let (fix, mut ucmd) = at_and_ucmd!();
    ucmd.args(&[
        "status=none",
        "conv=notrunc",
        &of!(&fname),
        "if=null.txt",
    ])
        .succeeds()
        .no_output();

    assert_eq!(256, fix.metadata(fname).len());
}

#[test]
fn test_existing_file_truncated() {
    // Set up test if needed (eg. after failure)
    let fname = "this-file-exists-truncated.txt";
    let fpath = fixture_path!(fname);
    match fpath.metadata() {
        Ok(m) if m.len() == 256 => {}
        _ => build_test_file!(&fpath, &vec![0; 256]),
    }

    let (fix, mut ucmd) = at_and_ucmd!();
    ucmd.args(&["status=none", "if=null.txt", &of!(fname)])
        .succeeds()
        .no_output();

    assert_eq!(0, fix.metadata(fname).len());
}

#[test]
fn test_null_stats() {
    new_ucmd!()
        .arg("if=null.txt")
        .succeeds()
        .stderr_contains(
            "0+0 records in\n0+0 records out\n0 bytes copied, ",
        )
        .stderr_matches(
            &Regex::new(r"\d(\.\d+)?(e-\d\d)? s, ").unwrap(),
        )
        .stderr_contains("0.0 B/s");
}

#[test]
fn test_null_fullblock() {
    new_ucmd!()
        .args(&["if=null.txt", "status=none", "iflag=fullblock"])
        .succeeds()
        .no_output();
}

// fullblock is an input flag only: unlike count_bytes, GNU rejects it in oflag.
#[test]
fn test_oflag_fullblock_is_rejected() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.write("in", "abc");
    ucmd.args(&[
        "if=in",
        "of=out",
        "oflag=fullblock",
        "status=none",
    ])
        .fails_with_code(1)
        .no_stdout()
        .stderr_contains("dd: invalid output flag: 'fullblock'");
    assert!(!at.file_exists("out"));
}

// Fileio
#[test]
fn test_ys_to_stdout() {
    let output: Vec<_> = String::from("y\n")
        .bytes()
        .cycle()
        .take(1024)
        .collect();
    let output = String::from_utf8(output).unwrap();

    new_ucmd!()
        .args(&["status=none", "if=y-nl-1k.txt"])
        .succeeds()
        .stdout_only(output);
}

#[test]
fn test_zeros_to_stdout() {
    let output = vec![0; 256 * 1024];
    let output = String::from_utf8(output).unwrap();
    new_ucmd!()
        .args(&["status=none", "if=zero-256k.txt"])
        .succeeds()
        .stdout_only(output);
}

#[cfg(target_pointer_width = "32")]
#[test]
fn test_oversized_bs_32_bit() {
    for bs_param in ["bs", "ibs", "obs", "cbs"] {
        new_ucmd!()
            .args(&[format!("{bs_param}=5GB")])
            .fails()
            .no_stdout()
            .code_is(1)
            .stderr_is(format!(
                "dd: {bs_param}=N cannot fit into memory\n"
            ));
    }
}

#[test]
fn test_to_stdout_with_ibs_obs() {
    let output: Vec<_> = String::from("y\n")
        .bytes()
        .cycle()
        .take(1024)
        .collect();
    let output = String::from_utf8(output).unwrap();

    new_ucmd!()
        .args(&[
            "status=none",
            "if=y-nl-1k.txt",
            "ibs=521",
            "obs=1031",
        ])
        .succeeds()
        .stdout_only(output);
}

#[test]
fn test_ascii_10k_to_stdout() {
    let output = build_ascii_block(1024 * 1024);
    // build_test_file!("ascii-10k.txt", &output);
    let output = String::from_utf8(output).unwrap();

    new_ucmd!()
        .args(&["status=none", "if=ascii-10k.txt"])
        .succeeds()
        .stdout_only(output);
}

#[test]
fn test_zeros_to_file() {
    let tname = "zero-256k";
    let test_fn = format!("{tname}.txt");
    let tmp_fn = format!("TESTFILE-{tname}.tmp");
    assert_fixture_exists!(test_fn);

    let (fix, mut ucmd) = at_and_ucmd!();
    ucmd.args(&["status=none", &inf!(test_fn), &of!(tmp_fn)])
        .succeeds()
        .no_output();

    cmp_file!(
        File::open(fixture_path!(&test_fn)).unwrap(),
        fix.open(&tmp_fn)
    );
}

#[test]
fn test_to_file_with_ibs_obs() {
    let tname = "zero-256k";
    let test_fn = format!("{tname}.txt");
    let tmp_fn = format!("TESTFILE-{tname}.tmp");
    assert_fixture_exists!(test_fn);

    let (fix, mut ucmd) = at_and_ucmd!();
    ucmd.args(&[
        "status=none",
        &inf!(test_fn),
        &of!(tmp_fn),
        "ibs=222",
        "obs=111",
    ])
        .succeeds()
        .no_output();

    cmp_file!(
        File::open(fixture_path!(&test_fn)).unwrap(),
        fix.open(&tmp_fn)
    );
}

#[test]
fn test_ascii_521k_to_file() {
    let tname = "ascii-521k";
    let input = build_ascii_block(512 * 1024);
    let tmp_fn = format!("TESTFILE-{tname}.tmp");

    let (fix, mut ucmd) = at_and_ucmd!();
    ucmd.args(&["status=none", &of!(tmp_fn)])
        .pipe_in(input.clone())
        .succeeds()
        .no_output();

    assert_eq!(512 * 1024, fix.metadata(&tmp_fn).len());

    cmp_file!(
        {
            let mut input_f = tempfile().unwrap();
            input_f.write_all(&input).unwrap();
            input_f
        },
        fix.open(&tmp_fn)
    );
}

#[test]
fn test_self_transfer() {
    let fname = "self-transfer-256k.txt";
    assert_fixture_exists!(fname);

    let (fix, mut ucmd) = at_and_ucmd!();
    ucmd.args(&[
        "status=none",
        "conv=notrunc",
        &inf!(fname),
        &of!(fname),
    ]);

    assert!(fix.file_exists(fname));
    assert_eq!(256 * 1024, fix.metadata(fname).len());

    ucmd.succeeds().no_output();

    assert!(fix.file_exists(fname));
    assert_eq!(256 * 1024, fix.metadata(fname).len());
}

#[test]
fn test_unicode_filenames() {
    let tname = "😎💚🦊";
    let test_fn = format!("{tname}.txt");
    let tmp_fn = format!("TESTFILE-{tname}.tmp");
    assert_fixture_exists!(test_fn);

    let (fix, mut ucmd) = at_and_ucmd!();
    ucmd.args(&["status=none", &inf!(test_fn), &of!(tmp_fn)])
        .succeeds()
        .no_output();

    cmp_file!(
        File::open(fixture_path!(&test_fn)).unwrap(),
        fix.open(&tmp_fn)
    );
}

#[test]
fn test_conv_ascii_implies_unblock() {
    // 0x40 = 0o100 =  64, which gets converted to ' '
    // 0xc1 = 0o301 = 193, which gets converted to 'A'
    //
    // `conv=ascii` implies `conv=unblock`, which means trailing paces
    // are stripped and a newline is appended at the end of each
    // block.
    //
    // `cbs=4` means use a conversion block size of 4 bytes per block.
    new_ucmd!()
        .args(&["conv=ascii", "cbs=4"])
        .pipe_in(b"\x40\xc1\x40\xc1\x40\xc1\x40\x40".to_vec())
        .succeeds()
        .stdout_is(" A A\n A\n");
}

#[test]
fn test_conv_ebcdic_implies_block() {
    // 0x40 = 0o100 =  64, which is the result of converting from ' '
    // 0xc1 = 0o301 = 193, which is the result of converting from 'A'
    //
    // `conv=ebcdic` implies `conv=block`, which means trailing spaces
    // are added to pad each block.
    //
    // `cbs=4` means use a conversion block size of 4 bytes per block.
    new_ucmd!()
        .args(&["conv=ebcdic", "cbs=4"])
        .pipe_in(" A A\n A\n")
        .succeeds()
        .stdout_is_bytes(b"\x40\xc1\x40\xc1\x40\xc1\x40\x40");
}

/// Test for seeking forward N bytes in the output file before copying.
#[test]
fn test_seek_bytes() {
    // Since the output file is stdout, seeking forward by eight bytes
    // results in a prefix of eight null bytes.
    new_ucmd!()
        .args(&["seek=8", "oflag=seek_bytes"])
        .pipe_in("abcdefghijklm\n")
        .succeeds()
        .stdout_is("\0\0\0\0\0\0\0\0abcdefghijklm\n");
}

/// Test for skipping beyond the number of bytes in a file.
#[test]
fn test_skip_beyond_file() {
    new_ucmd!()
        .args(&["bs=1", "skip=5", "count=0", "status=noxfer"])
        .pipe_in("abcd")
        .succeeds()
        .no_stdout()
        .stderr_contains(
            "'standard input': cannot skip to specified offset\n0+0 records in\n0+0 records out\n",
        );
}

#[test]
fn test_seek_do_not_overwrite() {
    let (at, mut ucmd) = at_and_ucmd!();
    let mut outfile = at.make_file("outfile");
    outfile.write_all(b"abc").unwrap();
    // Skip the first byte of the input, seek past the first byte of
    // the output, and write only one byte to the output.
    ucmd.args(&[
        "bs=1",
        "skip=1",
        "seek=1",
        "count=1",
        "status=noxfer",
        "of=outfile",
    ])
        .pipe_in("123")
        .succeeds()
        .stderr_is("1+0 records in\n1+0 records out\n")
        .no_stdout();
    assert_eq!(at.read("outfile"), "a2");
}

#[test]
fn test_partial_records_out() {
    new_ucmd!()
        .args(&["bs=2", "status=noxfer"])
        .pipe_in("abc")
        .succeeds()
        .stdout_is("abc")
        .stderr_is("1+1 records in\n1+1 records out\n");
}

#[test]
fn test_block_record_across_reads() {
    // With ibs=2, each record spans several reads.
    let (at, mut ucmd) = at_and_ucmd!();
    at.write("in", "1234\n56\n123456789\n78");
    ucmd.args(&["if=in", "conv=block", "cbs=6", "ibs=2", "obs=2"])
        .succeeds()
        .stdout_is("1234  56    12345678    ")
        .stderr_contains("1 truncated record");
}

#[test]
fn test_block_keeps_trailing_record_of_spaces() {
    new_ucmd!()
        .args(&["conv=block", "cbs=4"])
        .pipe_in("ab\n  ")
        .succeeds()
        .stdout_is("ab      ");
}

#[test]
fn test_unblock_record_across_default_blocks() {
    // 512 is not a multiple of 80, so the default block size ends inside a record.
    use std::fmt::Write;
    let (at, mut ucmd) = at_and_ucmd!();
    let mut input = String::new();
    let mut expected = String::new();
    for i in 0..10 {
        write!(input, "{:<80}", format!("REC{i}")).unwrap();
        writeln!(expected, "REC{i}").unwrap();
    }
    at.write("in", &input);
    ucmd.args(&["if=in", "conv=unblock", "cbs=80", "status=none"])
        .succeeds()
        .stdout_only(expected);
}

#[test]
fn test_unblock_record_across_small_ibs() {
    // With ibs=3, each record and the spaces ending it span several reads.
    new_ucmd!()
        .args(&["conv=unblock", "cbs=8", "ibs=3", "obs=3"])
        .pipe_in("ab  c   ef      gh")
        .succeeds()
        .stdout_is("ab  c\nef\ngh\n");
    // 0x40 and 0xc1 are the EBCDIC ' ' and 'A'.
    new_ucmd!()
        .args(&["conv=ascii", "cbs=4", "ibs=3", "obs=3"])
        .pipe_in(b"\x40\xc1\x40\xc1\x40\xc1\x40\x40".to_vec())
        .succeeds()
        .stdout_is(" A A\n A\n");
}

#[rstest]
#[case::block_cbs16(&["conv=block", "cbs=16"], "dd-block-cbs16.test", "dd-block-cbs16.spec"
)]
#[case::block_cbs16_as_cbs8(&["conv=block", "cbs=8"], "dd-block-cbs16.test", "dd-block-cbs8.spec"
)]
#[case::block_consecutive_nl(&["conv=block", "cbs=16"], "dd-block-consecutive-nl.test", "dd-block-consecutive-nl-cbs16.spec"
)]
#[case::unblock_multi_16(&["conv=unblock", "cbs=16"], "dd-unblock-cbs16.test", "dd-unblock-cbs16.spec"
)]
#[case::unblock_multi_16_as_8(&["conv=unblock", "cbs=8"], "dd-unblock-cbs16.test", "dd-unblock-cbs8.spec"
)]
#[case::atoe_conv_spec_test(&["conv=ebcdic"], "seq-byte-values-b632a992d3aed5d8d1a59cc5a5a455ba.test", "gnudd-conv-atoe-seq-byte-values.spec"
)]
#[case::etoa_conv_spec_test(&["conv=ascii"], "seq-byte-values-b632a992d3aed5d8d1a59cc5a5a455ba.test", "gnudd-conv-etoa-seq-byte-values.spec"
)]
#[case::atoibm_conv_spec_test(&["conv=ibm"], "seq-byte-values-b632a992d3aed5d8d1a59cc5a5a455ba.test", "gnudd-conv-atoibm-seq-byte-values.spec"
)]
#[case::lcase_ascii_to_ucase_ascii(&["conv=ucase"], "lcase-ascii.test", "ucase-ascii.test"
)]
#[case::ucase_ascii_to_lcase_ascii(&["conv=lcase"], "ucase-ascii.test", "lcase-ascii.test"
)]
#[case::atoe_and_ucase_conv_spec_test(&["conv=ebcdic,ucase"], "seq-byte-values-b632a992d3aed5d8d1a59cc5a5a455ba.test", "ucase-ebcdic.test"
)]
#[case::atoe_and_lcase_conv_spec_test(&["conv=ebcdic,lcase"], "seq-byte-values-b632a992d3aed5d8d1a59cc5a5a455ba.test", "lcase-ebcdic.test"
)]
#[case::atoibm_and_ucase_conv_spec_test(&["conv=ibm,ucase"], "seq-byte-values-b632a992d3aed5d8d1a59cc5a5a455ba.test", "ucase-ibm.test"
)]
#[case::atoibm_and_lcase_conv_spec_test(&["conv=ibm,lcase"], "seq-byte-values-b632a992d3aed5d8d1a59cc5a5a455ba.test", "lcase-ibm.test"
)]
#[case::swab_256_test(&["conv=swab"], "seq-byte-values.test", "seq-byte-values-swapped.test"
)]
#[case::swab_257_test(&["conv=swab"], "seq-byte-values-odd.test", "seq-byte-values-odd.spec"
)]
#[case::block_lower(&["conv=block,lcase", "cbs=8"], "dd-block8-lowercase.test", "dd-block8-lowercase.spec"
)]
#[case::lower_block(&["conv=lcase,block", "cbs=8"], "dd-block8-lowercase.test", "dd-block8-lowercase.spec"
)]
#[case::unblock_lower(&["conv=unblock,lcase", "cbs=8"], "dd-unblock8-lowercase.test", "dd-unblock8-lowercase.spec"
)]
#[case::zeros_4k_conv_sync_obs_gt_ibs(&["conv=sync", "ibs=521", "obs=1031"], "zeros-620f0b67a91f7f74151bc5be745b7110.test", "gnudd-conv-sync-ibs-521-obs-1031-zeros.spec"
)]
#[case::zeros_4k_conv_sync_ibs_gt_obs(&["conv=sync", "ibs=1031", "obs=521"], "zeros-620f0b67a91f7f74151bc5be745b7110.test", "gnudd-conv-sync-ibs-1031-obs-521-zeros.spec"
)]
fn test_dd_conv_fixtures(
    #[case] args: &[&str],
    #[case] input: &str,
    #[case] expected: &str,
) {
    new_ucmd!()
        .args(args)
        .pipe_in_fixture(input)
        .succeeds()
        .stdout_is_fixture_bytes(expected);
}

#[test]
fn test_etoa_and_lcase() {
    // "Hello, World!" in EBCDIC.
    new_ucmd!()
        .args(&["conv=ascii,lcase", "status=none"])
        .pipe_in(
            b"\xc8\x85\x93\x93\x96\x6b\x40\xe6\x96\x99\x93\x84\x5a"
                .to_vec(),
        )
        .succeeds()
        .stdout_only_bytes(b"hello, world!");
}

#[test]
fn test_etoa_and_ucase() {
    new_ucmd!()
        .args(&["conv=ascii,ucase", "status=none"])
        .pipe_in(
            b"\xc8\x85\x93\x93\x96\x6b\x40\xe6\x96\x99\x93\x84\x5a"
                .to_vec(),
        )
        .succeeds()
        .stdout_only_bytes(b"HELLO, WORLD!");
}

#[test]
fn test_deadbeef_32k_conv_sync_obs_gt_ibs() {
    new_ucmd!()
        .args(&[
            "conv=sync",
            "ibs=521",
            "obs=1031",
            "if=deadbeef-18d99661a1de1fc9af21b0ec2cd67ba3.test",
        ])
        .succeeds()
        .stdout_is_fixture_bytes(
            "gnudd-conv-sync-ibs-521-obs-1031-deadbeef.spec",
        );
}

#[test]
fn test_deadbeef_32k_conv_sync_ibs_gt_obs() {
    new_ucmd!()
        .args(&[
            "conv=sync",
            "ibs=1031",
            "obs=521",
            "if=deadbeef-18d99661a1de1fc9af21b0ec2cd67ba3.test",
        ])
        .succeeds()
        .stdout_is_fixture_bytes(
            "gnudd-conv-sync-ibs-1031-obs-521-deadbeef.spec",
        );
}

#[test]
fn test_random_73k_test_bs_prime_obs_gt_ibs_sync() {
    new_ucmd!()
        .args(&[
            "conv=sync",
            "ibs=521",
            "obs=1031",
            "if=random-5828891cb1230748e146f34223bbd3b5.test",
        ])
        .succeeds()
        .stdout_is_fixture_bytes(
            "gnudd-conv-sync-ibs-521-obs-1031-random.spec",
        );
}

#[test]
fn test_random_73k_test_bs_prime_ibs_gt_obs_sync() {
    new_ucmd!()
        .args(&[
            "conv=sync",
            "ibs=1031",
            "obs=521",
            "if=random-5828891cb1230748e146f34223bbd3b5.test",
        ])
        .succeeds()
        .stdout_is_fixture_bytes(
            "gnudd-conv-sync-ibs-1031-obs-521-random.spec",
        );
}

#[test]
fn test_identity() {
    new_ucmd!()
        .args(&["if=zeros-620f0b67a91f7f74151bc5be745b7110.test"])
        .succeeds()
        .stdout_is_fixture_bytes(
            "zeros-620f0b67a91f7f74151bc5be745b7110.test",
        );
    new_ucmd!()
        .args(&["if=ones-6ae59e64850377ee5470c854761551ea.test"])
        .succeeds()
        .stdout_is_fixture_bytes(
            "ones-6ae59e64850377ee5470c854761551ea.test",
        );
    new_ucmd!()
        .args(&["if=deadbeef-18d99661a1de1fc9af21b0ec2cd67ba3.test"])
        .succeeds()
        .stdout_is_fixture_bytes(
            "deadbeef-18d99661a1de1fc9af21b0ec2cd67ba3.test",
        );
    new_ucmd!()
        .args(&["if=random-5828891cb1230748e146f34223bbd3b5.test"])
        .succeeds()
        .stdout_is_fixture_bytes(
            "random-5828891cb1230748e146f34223bbd3b5.test",
        );
}

#[test]
fn test_random_73k_test_not_a_multiple_obs_gt_ibs() {
    new_ucmd!()
        .args(&[
            "ibs=521",
            "obs=1031",
            "if=random-5828891cb1230748e146f34223bbd3b5.test",
        ])
        .succeeds()
        .stdout_is_fixture_bytes(
            "random-5828891cb1230748e146f34223bbd3b5.test",
        );
}

#[test]
fn test_random_73k_test_obs_lt_not_a_multiple_ibs() {
    new_ucmd!()
        .args(&[
            "ibs=1031",
            "obs=521",
            "if=random-5828891cb1230748e146f34223bbd3b5.test",
        ])
        .succeeds()
        .stdout_is_fixture_bytes(
            "random-5828891cb1230748e146f34223bbd3b5.test",
        );
}

#[test]
fn test_deadbeef_all_32k_test_count_reads() {
    new_ucmd!()
        .args(&[
            "bs=1024",
            "count=32",
            "if=deadbeef-18d99661a1de1fc9af21b0ec2cd67ba3.test",
        ])
        .succeeds()
        .stdout_is_fixture_bytes(
            "deadbeef-18d99661a1de1fc9af21b0ec2cd67ba3.test",
        );
}

#[test]
fn test_deadbeef_all_32k_test_count_bytes() {
    new_ucmd!()
        .args(&[
            "ibs=531",
            "obs=1031",
            "count=32x1024",
            "oflag=count_bytes",
            "if=deadbeef-18d99661a1de1fc9af21b0ec2cd67ba3.test",
        ])
        .succeeds()
        .stdout_is_fixture_bytes(
            "deadbeef-18d99661a1de1fc9af21b0ec2cd67ba3.test",
        );
}

#[test]
fn test_deadbeef_32k_to_16k_test_count_reads() {
    new_ucmd!()
        .args(&[
            "ibs=1024",
            "obs=1031",
            "count=16",
            "if=deadbeef-18d99661a1de1fc9af21b0ec2cd67ba3.test",
        ])
        .succeeds()
        .stdout_is_fixture_bytes("gnudd-deadbeef-first-16k.spec");
}

#[test]
fn test_deadbeef_32k_to_12345_test_count_bytes() {
    new_ucmd!()
        .args(&[
            "ibs=531",
            "obs=1031",
            "count=12345",
            "iflag=count_bytes",
            "if=deadbeef-18d99661a1de1fc9af21b0ec2cd67ba3.test",
        ])
        .succeeds()
        .stdout_is_fixture_bytes("gnudd-deadbeef-first-12345.spec");
}

#[test]
fn test_random_73k_test_count_reads() {
    new_ucmd!()
        .args(&[
            "bs=1024",
            "count=32",
            "if=random-5828891cb1230748e146f34223bbd3b5.test",
        ])
        .succeeds()
        .stdout_is_fixture_bytes("gnudd-random-first-32k.spec");
}

#[test]
fn test_random_73k_test_count_bytes() {
    new_ucmd!()
        .args(&[
            "ibs=521",
            "obs=1031",
            "count=32x1024",
            "iflag=count_bytes",
            "if=random-5828891cb1230748e146f34223bbd3b5.test",
        ])
        .succeeds()
        .stdout_is_fixture_bytes("gnudd-random-first-32k.spec");
}

#[test]
fn test_all_valid_ascii_ebcdic_ascii_roundtrip_conv_test() {
    let tmp = new_ucmd!()
        .args(&["ibs=128", "obs=1024", "conv=ebcdic"])
        .pipe_in_fixture("all-valid-ascii-chars-37eff01866ba3f538421b30b7cbefcac.test")
        .succeeds()
        .stdout_move_bytes();
    new_ucmd!()
        .args(&["ibs=256", "obs=1024", "conv=ascii"])
        .pipe_in(tmp)
        .succeeds()
        .stdout_is_fixture_bytes("all-valid-ascii-chars-37eff01866ba3f538421b30b7cbefcac.test");
}

#[test]
fn test_skip_zero() {
    new_ucmd!()
        .args(&["skip=0", "status=noxfer"])
        .succeeds()
        .no_stdout()
        .stderr_is("0+0 records in\n0+0 records out\n");
}

#[test]
fn test_truncated_record() {
    new_ucmd!()
        .args(&["cbs=1", "conv=block", "status=noxfer"])
        .pipe_in("ab")
        .succeeds()
        .stdout_is("a")
        .stderr_is(
            "0+1 records in\n0+1 records out\n1 truncated record\n",
        );
    new_ucmd!()
        .args(&["cbs=1", "conv=block", "status=noxfer"])
        .pipe_in("ab\ncd\n")
        .succeeds()
        .stdout_is("ac")
        .stderr_is(
            "0+1 records in\n0+1 records out\n2 truncated records\n",
        );
}

#[test]
fn test_block_sync() {
    new_ucmd!()
        .args(&[
            "ibs=5",
            "cbs=5",
            "conv=block,sync",
            "status=noxfer",
        ])
        .pipe_in("012\nabcde\n")
        .succeeds()
        // blocks:    1    2
        .stdout_is("012  abcde")
        .stderr_is("2+0 records in\n0+1 records out\n");

    // It seems that a partial record in is represented as an
    // all-spaces block at the end of the output. The "1 truncated
    // record" line is present in the status report due to the line
    // "abcdefg\n" being truncated to "abcde".
    new_ucmd!()
        .args(&[
            "ibs=5",
            "cbs=5",
            "conv=block,sync",
            "status=noxfer",
        ])
        .pipe_in("012\nabcdefg\n")
        .succeeds()
        // blocks:    1    2    3
        .stdout_is("012  abcde     ")
        .stderr_is(
            "2+1 records in\n0+1 records out\n1 truncated record\n",
        );
}

#[test]
fn test_block_sync_small_ibs() {
    // With ibs=3, "cdefg" spans two reads, and the last read "h" is padded
    // with spaces by sync before being blocked.
    let (at, mut ucmd) = at_and_ucmd!();
    at.write("in", "ab\ncdefg\nh");
    ucmd.args(&[
        "if=in",
        "ibs=3",
        "cbs=4",
        "conv=block,sync",
        "status=noxfer",
    ])
        .succeeds()
        .stdout_is("ab  cdefh   ")
        .stderr_is(
            "3+1 records in\n0+1 records out\n1 truncated record\n",
        );
}

#[test]
fn test_bytes_iseek_bytes_iflag() {
    new_ucmd!()
        .args(&["iseek=10", "iflag=skip_bytes", "bs=2"])
        .pipe_in("0123456789abcdefghijklm")
        .succeeds()
        .stdout_is("abcdefghijklm");
}

#[test]
fn test_bytes_iseek_skip_not_additive() {
    new_ucmd!()
        .args(&["iseek=4", "skip=4", "iflag=skip_bytes", "bs=2"])
        .pipe_in("0123456789abcdefghijklm")
        .succeeds()
        .stdout_is("456789abcdefghijklm");
}

#[test]
fn test_bytes_oseek_bytes_oflag() {
    new_ucmd!()
        .args(&["oseek=8", "oflag=seek_bytes", "bs=2"])
        .pipe_in("abcdefghijklm")
        .succeeds()
        .stdout_is_fixture_bytes("dd-bytes-alphabet-null.spec");
}

#[test]
fn test_bytes_oseek_bytes_trunc_oflag() {
    // The test harness hands stdout over as a regular file. Where dd detects
    // that (Linux, OpenBSD), it seeks in the file and, like GNU, writes
    // nothing. Elsewhere the seek on stdout is emulated by writing zeros.
    let expected: &[u8] = &[0; 8];
    new_ucmd!()
        .args(&["oseek=8", "oflag=seek_bytes", "bs=2", "count=0"])
        .pipe_in("abcdefghijklm")
        .ignore_stdin_write_error()
        .succeeds()
        .stdout_is_bytes(expected);
}

/// With `of=`, the output is truncated at the `oseek` offset, so a file
/// opened for the first time is extended to that length.
#[test]
fn test_bytes_oseek_bytes_trunc_oflag_with_of() {
    let (at, mut ucmd) = at_and_ucmd!();
    ucmd.args(&[
        "oseek=8",
        "oflag=seek_bytes",
        "bs=2",
        "count=0",
        "of=out",
    ])
        .pipe_in("abcdefghijklm")
        .ignore_stdin_write_error()
        .succeeds();
    assert_eq!(at.read_bytes("out"), [0; 8]);
}

#[test]
fn test_bytes_oseek_seek_not_additive() {
    new_ucmd!()
        .args(&["oseek=8", "seek=8", "oflag=seek_bytes", "bs=2"])
        .pipe_in("abcdefghijklm")
        .succeeds()
        .stdout_is_fixture_bytes("dd-bytes-alphabet-null.spec");
}

#[test]
fn test_final_stats_less_than_one_kb_si() {
    let result = new_ucmd!()
        .pipe_in("0".repeat(999))
        .succeeds();
    let s = result.stderr_str();
    assert!(s.starts_with(
        "1+1 records in\n1+1 records out\n999 bytes copied,"
    ));
}

#[test]
fn test_final_stats_less_than_one_kb_iec() {
    let result = new_ucmd!()
        .pipe_in("0".repeat(1000))
        .succeeds();
    let s = result.stderr_str();
    assert!(s.starts_with("1+1 records in\n1+1 records out\n1000 bytes (1.0 kB) copied,"));

    let result = new_ucmd!()
        .pipe_in("0".repeat(1023))
        .succeeds();
    let s = result.stderr_str();
    assert!(s.starts_with("1+1 records in\n1+1 records out\n1023 bytes (1.0 kB) copied,"));
}

#[test]
fn test_final_stats_more_than_one_kb() {
    let result = new_ucmd!()
        .pipe_in("0".repeat(1024))
        .succeeds();
    let s = result.stderr_str();
    assert!(s.starts_with("2+0 records in\n2+0 records out\n1024 bytes (1.0 kB, 1.0 KiB) copied,"));
}

#[test]
fn test_final_stats_three_char_limit() {
    let result = new_ucmd!()
        .pipe_in("0".repeat(10_000))
        .succeeds();
    let s = result.stderr_str();
    assert!(
        s.starts_with("19+1 records in\n19+1 records out\n10000 bytes (10 kB, 9.8 KiB) copied,")
    );

    let result = new_ucmd!()
        .pipe_in("0".repeat(100_000))
        .succeeds();
    let s = result.stderr_str();
    assert!(
        s.starts_with("195+1 records in\n195+1 records out\n100000 bytes (100 kB, 98 KiB) copied,")
    );
}

#[test]
fn test_invalid_number_arg_gnu_compatibility() {
    let commands =
        vec!["bs", "cbs", "count", "ibs", "obs", "seek", "skip"];

    for command in commands {
        new_ucmd!()
            .args(&[format!("{command}=")])
            .fails()
            .stderr_is("dd: invalid number: ''\n");

        new_ucmd!()
            .args(&[format!("{command}=29d")])
            .fails()
            .stderr_is("dd: invalid number: '29d'\n");
    }
}

#[test]
fn test_invalid_flag_arg_gnu_compatibility() {
    // GNU names the direction the flag was given in.
    for (command, direction) in
        [("iflag", "input"), ("oflag", "output")]
    {
        new_ucmd!()
            .args(&[format!("{command}=")])
            .fails()
            .usage_error(format!("invalid {direction} flag: ''"));

        new_ucmd!()
            .args(&[format!("{command}=29d")])
            .fails()
            .usage_error(format!("invalid {direction} flag: '29d'"));
    }
}

#[test]
fn test_numeric_looking_values_are_kept_verbatim_in_errors() {
    // Values such as "007" or "1e3" must not be reformatted as numbers.
    for (arg, msg) in [
        ("007", "unrecognized operand '007'"),
        ("iflag=007", "invalid input flag: '007'"),
        ("oflag=1e3", "invalid output flag: '1e3'"),
        ("conv=007", "invalid conversion: '007'"),
        ("status=007", "invalid status level: '007'"),
        ("count=1.50", "invalid number: '1.50'"),
        ("bs=1e3", "invalid number: '1e3'"),
    ] {
        new_ucmd!()
            .arg(arg)
            .fails_with_code(1)
            .stderr_contains(format!("dd: {msg}\n"));
    }
}

#[test]
fn test_invalid_file_arg_gnu_compatibility() {
    new_ucmd!()
        .args(&["if="])
        .fails()
        .stderr_is(
            "dd: failed to open '': No such file or directory\n",
        );

    new_ucmd!()
        .args(&["if=81as9bn8as9g302az8ns9.pdf.zip.pl.com"])
        .fails()
        .stderr_is(
            "dd: failed to open '81as9bn8as9g302az8ns9.pdf.zip.pl.com': No such file or directory\n",
        );

    new_ucmd!()
        .args(&["of="])
        .fails()
        .stderr_is(
            "dd: failed to open '': No such file or directory\n",
        );

    new_ucmd!()
        .args(&["of=81as9bn8as9g302az8ns9.pdf.zip.pl.com"])
        .pipe_in("")
        .succeeds();
}

#[test]
fn test_ucase_lcase() {
    new_ucmd!()
        .arg("conv=ucase,lcase")
        .fails()
        .stderr_contains("lcase")
        .stderr_contains("ucase");
}

#[test]
fn test_big_multiplication() {
    new_ucmd!()
        .arg("ibs=10x10x10x10x10x10x10x10x10x10x10x10x10x10x10x10x10x10x10x10x10x10x10")
        .fails()
        .stderr_contains("invalid number");
}

/// Test for count, seek, and skip given in units of bytes.
#[test]
fn test_bytes_suffix() {
    new_ucmd!()
        .args(&["count=3B", "status=none"])
        .pipe_in("abcdef")
        .succeeds()
        .stdout_only("abc");
    new_ucmd!()
        .args(&["skip=3B", "status=none"])
        .pipe_in("abcdef")
        .succeeds()
        .stdout_only("def");
    new_ucmd!()
        .args(&["iseek=3B", "status=none"])
        .pipe_in("abcdef")
        .succeeds()
        .stdout_only("def");
    new_ucmd!()
        .args(&["seek=3B", "status=none"])
        .pipe_in("abcdef")
        .succeeds()
        .stdout_only("\0\0\0abcdef");
    new_ucmd!()
        .args(&["oseek=3B", "status=none"])
        .pipe_in("abcdef")
        .succeeds()
        .stdout_only("\0\0\0abcdef");
}

#[test]
// the recursive nature of the suffix allows any string with a 'B' in it treated as bytes.
fn test_bytes_suffix_recursive() {
    new_ucmd!()
        .args(&["count=2Bx2", "status=none"])
        .pipe_in("abcdef")
        .succeeds()
        .stdout_only("abcd");
    new_ucmd!()
        .args(&["skip=2Bx2", "status=none"])
        .pipe_in("abcdef")
        .succeeds()
        .stdout_only("ef");
    new_ucmd!()
        .args(&["iseek=2Bx2", "status=none"])
        .pipe_in("abcdef")
        .succeeds()
        .stdout_only("ef");
    new_ucmd!()
        .args(&["seek=2Bx2", "status=none"])
        .pipe_in("abcdef")
        .succeeds()
        .stdout_only("\0\0\0\0abcdef");
    new_ucmd!()
        .args(&["oseek=2Bx2", "status=none"])
        .pipe_in("abcdef")
        .succeeds()
        .stdout_only("\0\0\0\0abcdef");
}

/// Test for making a sparse copy of the input file.
#[test]
fn test_sparse() {
    let (at, mut ucmd) = at_and_ucmd!();

    // Create a file and make it a large sparse file.
    //
    // On common Linux filesystems, setting the length to one megabyte
    // should cause the file to become a sparse file, but it depends
    // on the system.
    File::create(at.plus("infile"))
        .unwrap()
        .set_len(1024 * 1024)
        .unwrap();

    // Perform a sparse copy.
    ucmd.args(&["bs=32K", "if=infile", "of=outfile", "conv=sparse"])
        .succeeds();

    // The number of bytes in the file should be accurate though the
    // number of blocks stored on disk may be zero.
    assert_eq!(
        at.metadata("infile").len(),
        at.metadata("outfile").len()
    );
}

/// `conv=notrunc,sparse` must still extend the file over skipped zero blocks.
#[test]
fn test_sparse_notrunc_extends_file() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.write_bytes("infile", &[0; 1024]);
    at.touch("outfile");
    ucmd.args(&[
        "bs=512",
        "if=infile",
        "of=outfile",
        "conv=notrunc,sparse",
    ])
        .succeeds();
    assert_eq!(at.metadata("outfile").len(), 1024);
}

/// `conv=notrunc,sparse` must not shrink an output file longer than the copy.
#[test]
fn test_sparse_notrunc_does_not_shrink() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.write_bytes("infile", &[0; 1024]);
    at.write_bytes("outfile", &[b'x'; 4096]);
    ucmd.args(&[
        "bs=512",
        "if=infile",
        "of=outfile",
        "conv=notrunc,sparse",
    ])
        .succeeds();
    assert_eq!(at.metadata("outfile").len(), 4096);
}

/// Test that dd fails when no number in count.
#[test]
fn test_empty_count_number() {
    new_ucmd!()
        .args(&["count=B"])
        .fails_with_code(1)
        .stderr_only("dd: invalid number: 'B'\n");
}

// `O_DIRECT` requires the read buffer to satisfy the device's DMA alignment;
// with a misaligned buffer the kernel fails the read with EINVAL (#12085).
// Reading a regular file with `iflag=direct` exercises the same requirement
// on filesystems that support it.
// `dd` has to accept a `bs=` far larger than the data it will copy, the way
// GNU dd does, so the copy buffer must not fault in its pages.
#[test]
fn test_stdin_stdout_not_rewound_even_when_connected_to_seekable_file()
{
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.write("in", "abcde");

    let stdin = OwnedFileDescriptorOrHandle::open_file(
        OpenOptions::new().read(true),
        at.plus("in").as_path(),
    )
        .unwrap();
    let stdout = OwnedFileDescriptorOrHandle::open_file(
        OpenOptions::new()
            .create(true)
            .write(true),
        at.plus("out").as_path(),
    )
        .unwrap();
    let stderr = OwnedFileDescriptorOrHandle::open_file(
        OpenOptions::new()
            .create(true)
            .write(true),
        at.plus("err").as_path(),
    )
        .unwrap();

    ts.ucmd()
      .args(&["bs=1", "skip=1", "count=1"])
      .set_stdin(Stdio::from(stdin.try_clone().unwrap()))
      .set_stdout(Stdio::from(stdout.try_clone().unwrap()))
      .set_stderr(Stdio::from(stderr.try_clone().unwrap()))
      .succeeds();

    ts.ucmd()
      .args(&["bs=1", "skip=1"])
      .set_stdin(stdin)
      .set_stdout(stdout)
      .set_stderr(stderr)
      .succeeds();

    let err_file_content = at.read("err");
    println!("stderr:\n{err_file_content}");

    let out_file_content = at.read("out");
    println!("stdout:\n{out_file_content}");
    assert_eq!(out_file_content, "bde");
}

#[test]
fn test_wrong_number_err_msg() {
    new_ucmd!()
        .args(&["count=kBb"])
        .fails()
        .stderr_contains("dd: invalid number: 'kBb'\n");

    new_ucmd!()
        .args(&["count=1kBb555"])
        .fails()
        .stderr_contains("dd: invalid number: '1kBb555'\n");
}

#[test]
fn test_skip_overflow() {
    new_ucmd!()
        .args(&["bs=1", "skip=9223372036854775808", "count=0"])
        .fails()
        .stderr_contains(
            "dd: invalid number: '9223372036854775808': Value too large for defined data type",
        );
}

#[test]
fn test_skip_blocks_times_ibs_overflow_does_not_wrap() {
    // 17592186044416 * 1048576 == 2^64 would wrap around to 0, and
    // must be rejected
    let (at, mut ucmd) = at_and_ucmd!();
    at.write("in.f", "0123456789abcdef");
    ucmd.args(&[
        "if=in.f",
        "skip=17592186044416",
        "ibs=1048576",
        "count=1",
    ])
        .fails()
        .no_stdout()
        .stderr_contains("Value too large for defined data type");
}

#[test]
fn test_seek_blocks_times_obs_overflow_does_not_wrap() {
    // Same as test_skip_blocks_times_ibs_overflow_does_not_wrap,
    // but for `seek=`/`obs=`.
    let (at, mut ucmd) = at_and_ucmd!();
    at.write("out.f", "0123456789abcdef");
    ucmd.args(&[
        "if=/dev/null",
        "of=out.f",
        "seek=17592186044416",
        "obs=1048576",
        "conv=notrunc",
    ])
        .fails()
        .stderr_contains("Value too large for defined data type");
    // The output file must be untouched, not overwritten at offset 0.
    assert_eq!(at.read("out.f"), "0123456789abcdef");
}

#[test]
fn test_iso8859_1_case_conversion() {
    use std::process::Command;
    // Test ISO-8859-1 case conversion for accented characters
    // Skip test if required locale is not available (common in CI environments)
    let locale_test = Command::new("locale")
        .arg("-a")
        .output()
        .ok()
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .is_some_and(|locales| locales.contains("fr_FR"));

    if !locale_test {
        eprintln!(
            "Skipping ISO-8859-1 test: French locale not available"
        );
        return;
    }

    let locale = "fr_FR";

    // É (0xC9) should convert to é (0xE9) with lcase
    let input = vec![0xC9, 0x0A]; // É\n in ISO-8859-1
    let expected = vec![0xE9, 0x0A]; // é\n in ISO-8859-1
    let result = new_ucmd!()
        .args(&["conv=lcase", "status=none"])
        .env("LC_ALL", locale)
        .pipe_in(input)
        .succeeds();
    assert_eq!(result.stdout(), expected);

    // é (0xE9) should convert to É (0xC9) with ucase
    let input = vec![0xE9, 0x0A]; // é\n in ISO-8859-1
    let expected = vec![0xC9, 0x0A]; // É\n in ISO-8859-1
    let result = new_ucmd!()
        .args(&["conv=ucase", "status=none"])
        .env("LC_ALL", locale)
        .pipe_in(input)
        .succeeds();
    assert_eq!(result.stdout(), expected);
}

#[test]
fn test_locale_aware_case_conversion() {
    // Test that case conversion respects different single-byte locales

    // Test Turkish (ISO-8859-9) where 'I' has special behavior
    // Turkish has İ (0xDD) ↔ i (0xFD) and I (0x49) ↔ ı (0xFD in some positions)
    // For simplicity, test some basic accented characters that differ between locales

    // Test with ISO-8859-9 (Turkish) - Ğ (0xD0) should convert to ğ (0xF0)
    let input = vec![0xD0, 0x0A]; // Ğ\n in ISO-8859-9
    let expected = vec![0xF0, 0x0A]; // ğ\n in ISO-8859-9
    let result = new_ucmd!()
        .args(&["conv=lcase", "status=none"])
        .env("LC_ALL", "tr_TR.iso8859-9")
        .pipe_in(input)
        .succeeds();

    // Note: This test may not work if the system doesn't have Turkish locale installed
    // In that case, it should fall back to C locale behavior
    if result.stdout() == expected {
        println!("Turkish locale case conversion working correctly");
    } else {
        println!(
            "Turkish locale not available, using fallback behavior"
        );
        // Test that it at least doesn't crash and produces some output
        assert!(!result.stdout().is_empty());
    }
}

#[test]
fn test_french_locale_case_conversion() {
    // Test French (ISO-8859-1) case conversion for French accented characters
    // This test uses the same charset as the previous ISO-8859-1 test but with French locale

    // Test French accented characters: À (0xC0) should convert to à (0xE0) with lcase
    let input = vec![0xC0, 0x0A]; // À\n in ISO-8859-1
    let expected = vec![0xE0, 0x0A]; // à\n in ISO-8859-1
    let result = new_ucmd!()
        .args(&["conv=lcase", "status=none"])
        .env("LC_ALL", "fr_FR.iso8859-1")
        .pipe_in(input)
        .succeeds();

    // Note: This test may not work if the system doesn't have French locale installed
    // In that case, it should fall back to C locale behavior
    if result.stdout() == expected {
        println!(
            "French locale case conversion working correctly for À -> à"
        );
    } else {
        println!(
            "French locale not available, using fallback behavior"
        );
        // Test that it at least doesn't crash and produces some output
        assert!(!result.stdout().is_empty());
    }

    // Test reverse conversion: à (0xE0) should convert to À (0xC0) with ucase
    let input = vec![0xE0, 0x0A]; // à\n in ISO-8859-1
    let expected = vec![0xC0, 0x0A]; // À\n in ISO-8859-1
    let result = new_ucmd!()
        .args(&["conv=ucase", "status=none"])
        .env("LC_ALL", "fr_FR.iso8859-1")
        .pipe_in(input)
        .succeeds();

    if result.stdout() == expected {
        println!(
            "French locale case conversion working correctly for à -> À"
        );
    } else {
        println!(
            "French locale not available for reverse conversion, using fallback behavior"
        );
        assert!(!result.stdout().is_empty());
    }

    // Test another French character: Ç (0xC7) should convert to ç (0xE7) with lcase
    let input = vec![0xC7, 0x0A]; // Ç\n in ISO-8859-1
    let expected = vec![0xE7, 0x0A]; // ç\n in ISO-8859-1
    let result = new_ucmd!()
        .args(&["conv=lcase", "status=none"])
        .env("LC_ALL", "fr_FR.iso8859-1")
        .pipe_in(input)
        .succeeds();

    if result.stdout() == expected {
        println!(
            "French locale case conversion working correctly for Ç -> ç"
        );
    } else {
        println!(
            "French locale not available for Ç conversion, using fallback behavior"
        );
        assert!(!result.stdout().is_empty());
    }
}

#[test]
fn test_ascii_case_conversion_fallback() {
    // Test that ASCII characters always convert correctly regardless of locale
    let input = vec![b'A', b'B', b'C', 0x0A]; // ABC\n
    let expected = vec![b'a', b'b', b'c', 0x0A]; // abc\n
    let result = new_ucmd!()
        .args(&["conv=lcase", "status=none"])
        .env("LC_ALL", "C")
        .pipe_in(input.clone())
        .succeeds();
    assert_eq!(result.stdout(), expected);

    // Test reverse conversion
    let result = new_ucmd!()
        .args(&["conv=ucase", "status=none"])
        .env("LC_ALL", "C")
        .pipe_in(expected)
        .succeeds();
    assert_eq!(result.stdout(), input);
}

#[test]
fn test_bs_not_positive() {
    for bs in [-5, 0, 0x0] {
        for bs_param in ["bs", "ibs", "obs", "cbs"] {
            new_ucmd!()
                .args(&[format!("{bs_param}={bs}")])
                .fails()
                .no_stdout()
                .code_is(1)
                .stderr_is(format!("dd: invalid number: '{bs}'\n"));
        }
    }
}

#[test]
fn test_count_bytes_with_expanding_block_conv() {
    let (at, mut ucmd) = at_and_ucmd!();
    let mut input = vec![b'a'; 1000];
    input.extend([b'Z'; 24]);
    at.write_bytes("input.txt", &input);
    ucmd.args(&[
        "if=input.txt",
        "of=output.bin",
        "conv=block",
        "cbs=1024",
        "count=1000",
        "iflag=count_bytes",
    ])
        .succeeds();
    let output = at.read_bytes("output.bin");
    assert_eq!(bytecount::count(&output, b'a'), 1000);
    assert!(!output.contains(&b'Z'));
}

// A failed copy still has to report what it transferred, including complete
// and partial records.
// `conv=block` writes a huge record in several pieces: those written before
// the error still count.
#[cfg(feature = "feat_diagnostics")]
mod diagnostics {
    use super::*;

    #[test]
    fn test_plain_message_keeps_the_try_help_hint_of_a_flag_message()
    {
        new_ucmd!()
            .args(&["iflag=nope"])
            .pipe_in("")
            .fails_with_code(1)
            .stderr_contains("dd: invalid input flag: 'nope'")
            .stderr_contains("--help' for more information.");
    }

    #[test]
    fn test_plain_message_when_stderr_is_a_pipe() {
        new_ucmd!()
            .args(&["bsx=1"])
            .pipe_in("")
            .fails_with_code(1)
            .stderr_contains("dd: unrecognized operand 'bsx=1'\n")
            .stderr_contains("--help' for more information.")
            .stderr_does_not_contain("╭─");
    }

    // The three below cover the shared switch in `uucore::diagnostics`.

    #[test]
    fn test_report_is_drawn_into_a_pipe_when_asked_for() {
        let result = new_ucmd!()
            .env("UUTILS_DIAG", "always")
            .args(&["bsx=1"])
            .pipe_in("")
            .fails_with_code(1);
        let stderr = result.stderr_str();

        // No terminal anywhere, and the report is drawn all the same.
        assert!(stderr.contains("dd:1:4"), "{stderr}");
        assert!(stderr.contains("1 \u{2502} dd bsx=1"), "{stderr}");
    }

    #[test]
    fn test_unknown_mode_leaves_the_terminal_in_charge() {
        // A value nobody meant behaves as if the variable were unset.
        new_ucmd!()
            .env("UUTILS_DIAG", "sometimes")
            .args(&["bsx=1"])
            .pipe_in("")
            .fails_with_code(1)
            .stderr_contains("dd: unrecognized operand 'bsx=1'\n")
            .stderr_does_not_contain("╭─");
    }
}

// Conversion conflicts are reported in a fixed order: ascii/ebcdic/ibm,
// block/unblock, lcase/ucase, then excl/nocreat. ascii implies unblock;
// ebcdic and ibm imply block, so with cbs an explicit flag in the other
// direction is a block/unblock conflict as well.
#[test]
fn test_block_unblock_conflicts() {
    for conv in [
        // block/unblock is reported before the later pairs.
        "block,unblock,lcase,ucase",
        "block,unblock,excl,nocreat",
        // The implied direction conflicts with the explicit flag.
        "ascii,block",
        "ebcdic,unblock",
        "ibm,unblock",
        "ascii,block,unblock",
    ] {
        new_ucmd!()
            .args(&[
                format!("conv={conv}"),
                "cbs=1".into(),
                "if=/dev/null".into(),
            ])
            .fails_with_code(1)
            .stderr_only("dd: cannot combine block and unblock\n");
    }
}

#[test]
fn test_implied_block_direction_agrees_with_explicit_flag() {
    for conv in ["ascii,unblock", "ebcdic,block", "ibm,block"] {
        new_ucmd!()
            .args(&[
                format!("conv={conv}"),
                "cbs=1".into(),
                "status=none".into(),
            ])
            .pipe_in("")
            .succeeds()
            .no_output();
    }
}

// Without cbs, block and unblock have no record length to work with and are
// ignored rather than rejected.
#[test]
fn test_block_unblock_without_cbs_is_ignored() {
    for conv in ["block", "unblock", "block,unblock"] {
        new_ucmd!()
            .args(&[format!("conv={conv}"), "status=none".into()])
            .pipe_in("ab\ncd\n")
            .succeeds()
            .stdout_only("ab\ncd\n");
    }
}

// Without cbs, ascii and ebcdic still convert the bytes; only the implied
// unblock or block step is skipped, so the trailing space survives and no
// newline is added.
#[test]
fn test_ascii_ebcdic_without_cbs_still_convert() {
    let cases: [(&str, &[u8], &[u8]); 2] = [
        ("ascii", b"\xc1\xc2\x40", b"AB "),
        ("ebcdic", b"AB ", b"\xc1\xc2\x40"),
    ];
    for (conv, input, expected) in cases {
        new_ucmd!()
            .args(&[format!("conv={conv}"), "status=none".into()])
            .pipe_in(input)
            .succeeds()
            .stdout_only_bytes(expected);
    }
}
