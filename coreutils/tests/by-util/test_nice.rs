// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore getpriority setpriority

// Because WASI lacks subprocess support, `nice` fails with exit code 126.
// This tests that Wasmtime exits cleanly via `proc_exit` rather than trapping.
//uu: "-2+4" is not a valid number: invalid digit found in string
//gnu: invalid adjustment `-2+4'
//Both message is fine
