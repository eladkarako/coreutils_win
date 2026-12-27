# coreutils_win

A Windows-only merged Rust workspace built from the `uutils` projects:
- [coreutils](https://github.com/uutils/coreutils)
- [awk](https://github.com/uutils/awk)
- [diffutils](https://github.com/uutils/diffutils)
- [findutils](https://github.com/uutils/findutils)
- [grep](https://github.com/uutils/grep)
- [sed](https://github.com/uutils/sed)
- [tar](https://github.com/uutils/tar)

One build produces one standalone `.exe` per utility, with a static C runtime,
no runtime locale files and a single shared version number.

<details>
<summary><b>Supported targets</b></summary>

| Target | Architecture |
| --- | --- |
| `x86_64-pc-windows-msvc` | 64-bit x86 |
| `i686-pc-windows-msvc` | 32-bit x86 |
| `aarch64-pc-windows-msvc` | 64-bit ARM |

`.cargo/config.toml` pins `x86_64-pc-windows-msvc` as the default `build.target`,
so a plain `cargo build` never attempts a Unix build. `uucore`, `awk` and
`diffutils` also carry `#[cfg(not(windows))] compile_error!` guards, so an
explicit non-Windows target fails with a clear message instead of compiling a
partial tree.

</details>

<details>
<summary><b>Building</b></summary>

```sh
cargo build --release --workspace --bins --target x86_64-pc-windows-msvc
```

The target is the default, so `--target` is optional. Replace it with
`i686-pc-windows-msvc` or `aarch64-pc-windows-msvc` for the other architectures.
Output goes to `target/<target>/release/`.

For a single project or utility:

```sh
cargo check -p findutils --bins
cargo check -p sed --bins
cargo check -p uu_ls --bins
```

The shortcut scripts are small, self-contained batch files: `__01_clean.cmd`
removes build output, `__02_update_upgrade.cmd` refreshes the toolchain and
dependencies, `__03_test.cmd` runs the clippy/check gate and release tests,
`__04_build.cmd` builds the x86_64 release binaries, and
`__05_repack_binaries.cmd` packs the resulting executables. `__03_test.cmd`
sets the US-English locale and enforces
`cargo clippy --workspace --target x86_64-pc-windows-msvc -- -D warnings` and
`cargo check --workspace --target x86_64-pc-windows-msvc`, then runs
`cargo test --release --workspace --bins`. `__04_build.cmd` selects the amd64
MSVC environment with `vcvarsall` and builds `x86_64-pc-windows-msvc`; the
`i686` and `aarch64` build lines remain present but commented out.

</details>

<details>
<summary><b>Projects</b></summary>

<details>
<summary>coreutils &mdash; 91 utilities</summary>

Archivers, checksums, text filters, file and directory tools, process and
environment utilities: `cat`, `cp`, `ls`, `mv`, `rm`, `sort`, `tail`, `wc`,
`date`, `dd`, the checksum family, `test`, `timeout`, `stdbuf` and the rest.
The multi-call `coreutils.exe` dispatcher was removed; each utility is its own
binary.

</details>

<details>
<summary>awk &mdash; pattern scanning language</summary>

The `awk` interpreter, split into `lexer`, `parser` and `interpreter` crates,
with the `awk` executable as the workspace entry point.

</details>

<details>
<summary>diffutils &mdash; diff and cmp</summary>

Two standalone executables, `diff.exe` and `cmp.exe`. The upstream
`diffutils.exe` dispatcher is not built.

</details>

<details>
<summary>findutils &mdash; find, locate, updatedb, xargs</summary>

Four standalone executables with the Windows-safe matcher set; Unix-only
predicates such as `-user`, `-group`, `-inum` and `-perm` were removed.

</details>

<details>
<summary>grep &mdash; pattern search</summary>

The `grep` executable with its matcher, line-buffer and regex engines.
Oniguruma compilation is serialized with a `parking_lot` mutex because the
underlying library call is not thread-safe.

</details>

<details>
<summary>sed &mdash; stream editor</summary>

The `sed` executable, including the fast I/O and regex paths. Unix-only helper
benchmarks and the unused `memmap2` dependency were removed.

</details>

<details>
<summary>tar &mdash; archiver</summary>

The `tar` executable is the workspace package `tar` (formerly `tarapp`). The
crates.io archiver library is aliased as `tar_crate` so the two names do not
collide. Compression support covers gzip, zstd and the formats enabled in the
manifest.

</details>

</details>

<details>
<summary><b>Repository layout</b></summary>

| Path | Purpose |
| --- | --- |
| `Cargo.toml` | The single virtual workspace manifest: globbed members, profiles, lints, shared dependency versions and package metadata |
| `Cargo.lock` | One lockfile for the whole suite |
| `version.txt` | The single `YYYY.M.D` version used by the workspace and the Windows resources |
| `changelog.txt` | Release notes for that version |
| `LICENSE` | MIT license for the merged tree |
| `THIRD-PARTY-NOTICES.txt` | Attribution for vendored or third-party code |
| `resources/` | Application icon and Windows manifest |
| `winres_build.rs`, `uu_winres_build.rs` | Shared Windows resource embedding |
| `.cargo/config.toml` | Windows target, static CRT, linker and static-library settings |
| `__01_clean.cmd`, `__02_update_upgrade.cmd`, `__03_test.cmd`, `__04_build.cmd`, `__05_repack_binaries.cmd` | Simplified local shortcut scripts: clean, toolchain/dependency update, clippy/check and release tests, gated x86_64 release build, and zip packing |

Non-code clutter was removed: every per-project `README`, `LICENSE`,
`.gitignore`, pre-commit, codecov, markdownlint, codespell, editorconfig,
renovate, deny, clippy, rustfmt and dist configuration file, plus the
`.vscode` directory. The root files above are authoritative.

</details>

<details>
<summary><b>Workspace design</b></summary>

- **One virtual workspace.** All seven projects are members of the root
  manifest. Nested `[workspace]`, `[profile.*]` and shared-metadata tables were
  removed from the member manifests.
- **Globbed members.** `coreutils/src/uu/*` expands to every utility crate;
  `uucore`, `uucore_procs` and `uutests` are listed explicitly because they
  live outside that directory.
- **Local path dependencies.** `uucore`, `uucore_procs`, `uutests`,
  `uu_ls`, `uu_base32`, `uu_checksum_common` and `uu_tar` are
  declared once as workspace path dependencies without stale per-entry version
  pins. Members consume them with `{ workspace = true }`, so no crate can
  silently fall back to a crates.io release, and every local crate inherits the
  single workspace version.
- **No compatibility pins or git dependencies.** `awk` uses crates.io
  `indexmap` instead of the git `indexmap-allocator-api` fork. `factor` carries
  an in-tree factorization module on `num-bigint` 0.5 instead of `num-prime`,
  removing `num-prime` and `num-modular` from the lockfile. (`bigdecimal` 0.4
  still depends on `num-bigint` 0.4 upstream for decimal arithmetic; `seq` uses
  the type re-exported by `bigdecimal` so the two views are not mixed.)
- **One edition and version.** Every member inherits `edition = "2024"`,
  `rust-version` and `version` from the workspace.
- **One lockfile.** The per-project lockfiles were removed in favour of the
  root `Cargo.lock`.
- **Standalone binaries.** Every utility declares its own `[[bin]]`. There is
  no multi-call wrapper and no project-level dispatcher.

</details>

<details>
<summary><b>Runtime characteristics</b></summary>

- **Static C runtime.** `+crt-static` for the MSVC targets; no Visual C++
  redistributable is required.
- **Allocator.** `mimalloc` 3.7.3 (mimalloc v3, compiled statically into every
  executable through `libmimalloc-sys` 3.7.3) is the global allocator. `uucore`
  installs `MiMalloc` once for coreutils, findutils, grep, sed and tar; `awk`,
  `diff` and `cmp` install the same global allocator in their binary entry
  points.
- **Self-contained interface strings.** US-English Fluent resources are
  embedded; there is no runtime locale-file lookup, no environment-driven
  language switch and no non-English resource. A name without its own embedded
  resource, such as a renamed executable's, cannot replace the loaded messages,
  so the utility keeps its strings instead of printing message identifiers.
- **Shared Windows resources.** Icon, application manifest and version
  information are embedded into every executable.
- **One version everywhere.** `version.txt` is the only source of the release
  version (currently `26.12.27`), and the Windows resource block adds the
  fourth component (`26.12.27.0`).
- **No Unix-only utilities.** Utilities tied to Unix kernel interfaces were
  deleted at the source level.

</details>

<details>
<summary><b>Windows-only purge</b></summary>

The purge removed code only when it is dead on all three supported targets:

1. **Manifests.** `[target.'cfg(...)']` tables that can never match a Windows
   MSVC target were removed, and redundant combinations were collapsed to their
   Windows behaviour.
2. **Features and build scripts.** Unix-selecting features (SELinux, `nix`,
   `xattr`, `procfs`, `utmp`, `rlimit` and similar) and Unix build-script
   branches were removed. `stdbuf` keeps only its external-library path; the
   Unix `libstdbuf` cdylib was deleted.
3. **Source.** Roughly 1,800 attribute-guarded items across about 180 files were
   removed or simplified with a cfg evaluator that only deletes items proven
   dead on every supported target. Linux-only locale code (`nl_langinfo`) was
   replaced by the Windows fallbacks, and Unix-only benchmarks were deleted.
4. **Tests.** The same evaluator pruned the test trees: about 48,000 lines of
   Unix-only tests across 96 files were deleted, including the modules for
   partitions, quoting, links, mount points and process limits. The WASI test
   machinery went with them: the `uutests_procs` proc-macro crate, its 205
   `wasi_ignore`/`wasip2_ignore` attributes and the `UUTESTS_WASM_RUNNER`
   wasmtime branch in the harness. Feature, `target_arch` and pointer-width
   gates are kept, because they still select Windows code.

</details>

<details>
<summary><b>Win32 bindings</b></summary>

`windows-sys` is not a direct dependency. Win32 calls are declared with
`#[link(name = "...")]` and `#[link_name = "..."]` in per-project `bindings.rs`
files:

- `coreutils/src/uucore/src/lib/bindings.rs` — shared file, volume, console,
  process and system types, constants and raw declarations.
- `coreutils/src/uucore/src/lib/features/process/windows/bindings.rs` — job
  objects, console control, waitable timers and token privileges.
- `coreutils/src/uu/test/src/platform/bindings.rs` — access-control checks.

Safe helpers keep the unsafe surface small:

- `cvt_bool` / `cvt_handle` return `io::Result` and read `GetLastError` on
  failure.
- `cvt_bool_ctx` / `cvt_handle_ctx` attach the failing operation through
  `anyhow` and return `Win32Error`, which implements `uucore::error::UError`.
- `last_error` and `io_context` bridge plain `std::io::Error`s into the same
  contextual form.

`windows-sys` remains in `Cargo.lock` only as a transitive dependency of
`clap`/`anstream`.

</details>

<details>
<summary><b>Concurrency and parallelism</b></summary>

- **Locking.** `parking_lot` replaces `std::sync::Mutex` wherever the tree keeps
  shared mutable state: the `sort` temporary-directory counter, the `grep`
  Oniguruma compile lock and the `tar` test-directory lock. The `tar` lock is
  now a plain `static Mutex<()>` because `parking_lot::Mutex::new` is `const`,
  which removes the previous `OnceLock` layer. Tests that only need a counter
  use `Rc<Cell<_>>` instead of a shared mutex.
- **Checksum parallelism.** `md5sum`, `sha1sum`, `sha224sum`, `sha256sum`,
  `sha384sum`, `sha512sum`, `b2sum` and `cksum` hash independent file operands
  on the `rayon` pool, then print results in argument order.
- **`wc` parallelism.** Independent file operands are counted on the `rayon`
  pool and summed for the `total` line, preserving sequential output.
- **`factor` parallelism.** Independent command-line numbers are factored on the
  `rayon` pool; each number is formatted into its own buffer and the ready lines
  are written in argument order, so stdout is byte-identical to the serial run.
  Standard input stays sequential because it is read incrementally. The
  factorizer itself is in-tree on `num-bigint` 0.5: deterministic Miller-Rabin
  for `u64`, Miller-Rabin over `BigUint`, perfect-power detection and Pollard's
  rho with Montgomery arithmetic for wider values.
- **Pipelined `cat`.** For regular files the unbuffered copy loop reads the next
  64 KiB block on a scoped reader thread while the main thread writes and flushes
  the previous one, with two recycled buffers. Standard input keeps the serial
  loop, so a broken-pipe write error cannot leave a blocked reader thread behind.
- **`ls` sort keys.** With a locale collator, `ls` computes one ICU collation
  key per entry name on the `rayon` pool and sorts the cached keys instead of
  running ICU on every comparison, then breaks ties by the reversed raw bytes
  just like `locale_cmp`. Both the default name sort and `--sort=extension` take
  this path; a 20 000-entry listing drops from about 3.4 s to 0.6 s.
- **`comm` prefetch.** Each regular file operand is read ahead on its own
  thread through a 32-line bounded queue, so the merge loop compares and writes
  without waiting on the other operand's reads; standard input stays serial
  because `comm - -` shares it.
- **`paste` prefetch.** Regular file operands are read line by line on scoped
  worker threads (up to twice the available parallelism) while the main thread
  merges and writes them in operand order. A two-line bounded channel per worker
  keeps memory flat, and standard input stays on the main thread because several
  operands may share it.
- **`tee` fan-out.** Every file operand gets its own writer thread and a
  two-block bounded queue, while standard output stays on the calling thread.
  The reader hands out shared blocks, so a slow or blocked file no longer holds
  up the remaining sinks, and `--output-error` still decides whether a failure
  is fatal or merely counted.
- **`split --bytes` read-ahead.** A scoped reader thread fills the next block
  while the main thread splits and writes the current one, using two recycled
  buffers.
- **Streaming `pr` and `tac`.** `pr` reads one page per operand on demand in
  both the single-file and `-m` merged modes instead of building every page of
  every input in memory; on a 480 MB input its peak working set falls from
  about 2.2 GB to 7 MB. `tac` reads seekable files backwards in 256 KiB blocks,
  holding only the line that crosses a block boundary, and peaks at about 5 MB
  instead of 460 MB; regular expressions and multibyte separators still take
  the whole-input path because a match may span any amount of it.
- **Base-N codec.** Base32, base64, base16, base2, base58 and z85 share one
  in-tree codec in `uucore`, so `data-encoding`, `data-encoding-macro`, `z85`
  and `base64-simd` are gone. Each base is described by its alphabet, symbol
  width, bit order and padding character; decoding uses a 256-entry reverse
  table built at compile time, and full blocks take a specialised path that
  skips the padding scan for every block but the last.
- **Parallel base encoders.** `base32`, `base64` and `basenc` encode and decode
  whole blocks on the `rayon` pool in order-preserving batches (about 256 KiB
  per encode chunk, 128 KiB per decode batch), while the main thread keeps the
  single line-wrapping and write state.
- **Producer/consumer paths.** `du`, `dd`, `sort` external sorting and `tail`
  follow mode keep their dedicated threads and channels; these are long-lived
  pipelines rather than independent work that `rayon` can schedule safely.
- **Atomic state.** Cancellation flags and counters use
  `std::sync::atomic`; one-shot initialization uses `OnceLock`/`LazyLock`.

</details>

<details>
<summary><b>Code quality</b></summary>

The lint policy lives once in the root manifest and every member opts in with
`[lints] workspace = true`:

- `[workspace.lints.rust]`: `unsafe_op_in_unsafe_fn` and
  `unused_qualifications` are warnings.
- `[workspace.lints.clippy]`: the default group is denied, and the `pedantic`
  and `nursery` groups are enabled as warnings. `cargo clippy -- -D warnings`
  therefore gates correctness, style, complexity, performance and the extra
  groups.
- A small documented allow-list opts out of documentation-shape lints
  (`missing_errors_doc`, `missing_panics_doc`, `must_use_candidate`,
  `missing_const_for_fn`, `doc_markdown`), inherited style choices
  (`format_push_string`, `use_self`, `option_if_let_else`, …) and the numeric
  cast family, which would otherwise force a large behavioural rewrite of
  inherited code.

No workspace-wide `rustfmt.toml` or `clippy.toml` remains: formatting uses
Rust's default configuration, and lint policy is expressed only in
`Cargo.toml`. Per-project `deny.toml`, `codebook.toml`, `nextest.toml`,
`dist-workspace.toml`, `rust-toolchain.toml`, `.editorconfig`, `.codespell.rc`,
pre-commit, codecov and markdownlint files were removed.

</details>

<details>
<summary><b>Verification</b></summary>

- `cargo check --workspace --all-targets` compiles binaries, tests and
  benchmarks.
- `cargo clippy --workspace --all-targets -- -D warnings` is the quality gate;
  it covers libraries, binaries, tests and benchmarks.
- `cargo build --release --workspace --bins --target <target>` is the release
  gate. The three supported targets are expected to build, producing the
  utility executables plus the `uutests` `testing-commandline` fixture.
- The `tar` package builds as `tar`, with the registry crate aliased as
  `tar_crate`.
- No `coreutils.exe`, `diffutils.exe` or `uudoc.exe` is produced.
- Smoke tests run the produced executables directly (`cat.exe --version`,
  `find.exe --version`, `diff.exe --version`, `cmp.exe --version`,
  `tar.exe --version`); each reports the shared workspace version and the same
  `.0`-suffixed resource version.
- Unit and integration tests are run selectively while the Windows-only tree is
  finalized (for example
  `cargo test -p tar --test tests`).

</details>

<details>
<summary><b>Windows-specific build details</b></summary>

The shared `.cargo/config.toml` enables:

- `/LARGEADDRESSAWARE` for 32-bit builds.
- `/OPT:REF` and `/OPT:ICF` for dead-code and identical-COMDAT folding.
- `/DEBUG:NONE` to skip PDB generation.
- `/DYNAMICBASE` and `/NXCOMPAT` for ASLR and DEP.
- `+crt-static` to embed the MSVC C runtime.

The release profile is optimized for small, self-contained binaries:

```toml
[profile.release]
codegen-units = 1
debug = false
incremental = false
lto = true
opt-level = 3
panic = "abort"
rpath = false
strip = true
```

`codegen-units = 1` and `lto = true` trade compile time for cross-crate
optimization; `strip = true` removes symbol tables; `panic = "abort"` and
`rpath = false` are explicit but already the defaults on Windows. A
`release-small` profile (`opt-level = "z"`) and a `profiling` profile
(`panic = "unwind"`, debug info) are also defined.

</details>

<details>
<summary><b>History policy and limitations</b></summary>

- The merge is a source-level integration, not a fork of every upstream file.
  Obsolete upstream history is periodically collapsed into a single commit; the
  root `changelog.txt` and this README describe the state.
- Documentation is rustdoc only. The `uudoc` binary, mdbook trees, oranda site
  configuration and generated manpage/completion assets were removed.
- Third-party attribution is kept once in `THIRD-PARTY-NOTICES.txt` rather than
  repeated in every project directory.
- `version.txt` and `changelog.txt` in project directories are ignored; the
  root files are authoritative.
- The Unix-only utilities were deleted at the source level, not merely excluded,
  so they cannot be built accidentally.

</details>
