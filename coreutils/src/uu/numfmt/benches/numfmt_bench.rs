// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

//! Benchmarks for `numfmt`, with the numbers as arguments, and on stdin.

use divan::{black_box, Bencher};
use uu_numfmt::uumain;
use uucore::benchmark::get_bench_args;

/// Benchmark SI formatting by passing numbers as command-line arguments
#[divan::bench(args = [10_000])]
fn numfmt_to_si(
    bencher: Bencher,
    count: usize,
) {
    bencher
        .with_inputs(|| {
            let numbers: Vec<String> = (1..=count)
                .map(|n| n.to_string())
                .collect();
            let mut raw_args: Vec<String> =
                vec!["--to=si".to_string()];
            raw_args.extend(numbers);
            get_bench_args(raw_args).into_iter()
        })
        .bench_values(|args| black_box(uumain(args)));
}

/// Benchmark SI formatting with precision format
#[divan::bench(args = [10_000])]
fn numfmt_to_si_precision(
    bencher: Bencher,
    count: usize,
) {
    bencher
        .with_inputs(|| {
            let numbers: Vec<String> = (1..=count)
                .map(|n| n.to_string())
                .collect();
            let mut raw_args: Vec<String> = vec![
                "--to=si".to_string(),
                "--format=%.6f".to_string(),
            ];
            raw_args.extend(numbers);
            get_bench_args(raw_args).into_iter()
        })
        .bench_values(|args| black_box(uumain(args)));
}

/// Benchmark IEC (binary) formatting
#[divan::bench(args = [10_000])]
fn numfmt_to_iec(
    bencher: Bencher,
    count: usize,
) {
    bencher
        .with_inputs(|| {
            let numbers: Vec<String> = (1..=count)
                .map(|n| n.to_string())
                .collect();
            let mut raw_args: Vec<String> =
                vec!["--to=iec".to_string()];
            raw_args.extend(numbers);
            get_bench_args(raw_args).into_iter()
        })
        .bench_values(|args| black_box(uumain(args)));
}

/// Benchmark parsing from SI format back to raw numbers
#[divan::bench(args = [10_000])]
fn numfmt_from_si(
    bencher: Bencher,
    count: usize,
) {
    bencher
        .with_inputs(|| {
            // Generate SI formatted data (e.g., "1K", "2K", etc.)
            let numbers: Vec<String> = (1..=count)
                .map(|n| format!("{n}K"))
                .collect();
            let mut raw_args: Vec<String> =
                vec!["--from=si".to_string()];
            raw_args.extend(numbers);
            get_bench_args(raw_args).into_iter()
        })
        .bench_values(|args| black_box(uumain(args)));
}

/// Benchmark large numbers with SI formatting
#[divan::bench(args = [10_000])]
fn numfmt_large_numbers_si(
    bencher: Bencher,
    count: usize,
) {
    bencher
        .with_inputs(|| {
            // Generate numbers that all produce uniform SI output lengths (all in 1-9M range)
            // This avoids variance from variable output string lengths
            let numbers: Vec<String> = (1..=count)
                .map(|n| ((n % 9) + 1) * 1_000_000)
                .map(|n| n.to_string())
                .collect();
            let mut raw_args: Vec<String> =
                vec!["--to=si".to_string()];
            raw_args.extend(numbers);
            get_bench_args(raw_args).into_iter()
        })
        .bench_values(|args| black_box(uumain(args)));
}

/// Benchmark different padding widths
#[divan::bench(args = [(10_000, 50)])]
fn numfmt_padding(
    bencher: Bencher,
    (count, padding): (usize, usize),
) {
    bencher
        .with_inputs(|| {
            let numbers: Vec<String> = (1..=count)
                .map(|n| n.to_string())
                .collect();
            let mut raw_args: Vec<String> = vec![
                "--to=si".to_string(),
                format!("--padding={padding}"),
            ];
            raw_args.extend(numbers);
            get_bench_args(raw_args).into_iter()
        })
        .bench_values(|args| black_box(uumain(args)));
}

/// Benchmark round modes with SI formatting
#[divan::bench(args = [("up", 10_000), ("down", 10_000), ("towards-zero", 10_000)]
)]
fn numfmt_round_modes(
    bencher: Bencher,
    (round_mode, count): (&str, usize),
) {
    bencher
        .with_inputs(|| {
            let numbers: Vec<String> = (1..=count)
                .map(|n| n.to_string())
                .collect();
            let mut raw_args: Vec<String> = vec![
                "--to=si".to_string(),
                format!("--round={round_mode}"),
            ];
            raw_args.extend(numbers);
            get_bench_args(raw_args).into_iter()
        })
        .bench_values(|args| black_box(uumain(args)));
}

fn main() {
    divan::main();
}
