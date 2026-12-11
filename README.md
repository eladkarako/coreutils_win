# coreutils_win

A Windows-only fork/merge of the following uutils projects:

- https://github.com/uutils/coreutils
- https://github.com/uutils/findutils
- https://github.com/uutils/diffutils
- https://github.com/uutils/grep
- https://github.com/uutils/tar
- https://github.com/uutils/sed
- https://github.com/uutils/awk

The goal is one source tree that produces a Windows portable suite with a
single Rust build command: one standalone `.exe` per utility, no Unix-only
utilities, no locale files, no Visual C++ redistributable, and a single shared
version number for everything.

## Scope

This tree targets Windows only. The supported targets are:

| Target | Architecture |
| --- | --- |
| `x86_64-pc-windows-msvc` | 64-bit x86 |
| `i686-pc-windows-msvc` | 32-bit x86 |
| `aarch64-pc-windows-msvc` | 64-bit ARM |

Linux, macOS, the BSDs, Android, WASI, PowerPC and the other upstream targets
are not supported here. Code, dependencies, Cargo features and Cargo target
tables that can only apply to those platforms are removed from this tree
rather than merely being left dormant.

A non-Windows build is rejected instead of half-compiling: `.cargo/config.toml`
pins `build.target` to `x86_64-pc-windows-msvc`, and `uucore`, `awk` and
`diffutils` carry `compile_error!` guards under `#[cfg(not(windows))]`.

## Building

From the `coreutils_win` directory:

```
cargo build --release --workspace --bins --target x86_64-pc-windows-msvc
```

The target is also the default in `.cargo/config.toml`, so
`cargo build --release --workspace --bins` selects it without repeating
`--target`.

Repeat with `--target i686-pc-windows-msvc` or
`--target aarch64-pc-windows-msvc` to build the other architectures.
Executables are written to `target/<target>/release/`.

A debug build is the same command without `--release`:

```
cargo build --workspace --bins --target x86_64-pc-windows-msvc
```

If a single project is being worked on, it can be checked in isolation, for
example:

```
cargo check -p findutils --bins
cargo check -p sed --bins
cargo check -p uu_ls --bins
```

Every utility (for example `cat.exe`, `ls.exe`, `grep.exe`, `find.exe`,
`sed.exe`, `awk.exe`, `tar.exe`, `diff.exe`, `cmp.exe`) is a standalone
executable. There is no multi-call dispatcher and no project-level wrapper:
`findutils` produces `find.exe`, `locate.exe`, `updatedb.exe` and `xargs.exe`,
and `diffutils` produces `diff.exe` and `cmp.exe`. No `coreutils.exe` or
`diffutils.exe` binary is built.

## Runtime characteristics

- **Static C runtime.** `.cargo/config.toml` enables `+crt-static` for the
  MSVC targets, so the executables do not require the Visual C++ redistributable.
- **Self-contained interface strings.** US-English Fluent resources are embedded
  into the binaries, so there is no runtime locale-file lookup.
- **Shared Windows resources.** The icon, application manifest and version
  information are embedded into every executable.
- **One version everywhere.** `version.txt` is the only place the release
  version is written. It is `26.12.9`, the workspace package version is the
  same string, every `--version` output reports it, and the Windows resource
  block adds the fourth component (`26.12.9.0`).
- **No Unix helpers.** Utilities that are inherently tied to Unix kernel
  interfaces are not part of the build.

## Repository layout

| Directory | Upstream project |
| --- | --- |
| `coreutils` | https://github.com/uutils/coreutils |
| `awk` | https://github.com/uutils/awk |
| `diffutils` | https://github.com/uutils/diffutils |
| `findutils` | https://github.com/uutils/findutils |
| `grep` | https://github.com/uutils/grep |
| `sed` | https://github.com/uutils/sed |
| `tar` | https://github.com/uutils/tar |

Shared files at the workspace root:

- `Cargo.toml` — the single virtual workspace manifest. It owns the member
  list, profiles, lints, shared dependency versions, the shared package
  metadata (authors, edition, rust-version) and the workspace dependencies that
  point `uucore`, `uucore_procs`, `uutests` and `uutests_procs` at the local
  copies in `coreutils/src/uucore` and `coreutils/tests/uutests`. Every member
  consumes them through `{ workspace = true }`, so the path and version are
  declared once and no crate can fall back to a registry release.
- `Cargo.lock` — one lockfile for the whole suite.
- `version.txt` — the single date-based version (`YYYY.M.D`, no zero padding)
  used by the Windows version resource and by the release tooling.
- `changelog.txt` — release notes for that single version.
- `resources/` — the application icon and the Windows application manifest.
- `winres_build.rs` — the shared resource-embedding implementation. It reads
  `version.txt`, the icon and the manifest from the workspace root and compiles
  one resource per binary with the `embed-resource` build helper.
- `uu_winres_build.rs` — the build script included by every `uu_<utility>`
  package. It reads the package's `[[bin]]` entries and stamps each resource
  block with the executable's own name.
- `.cargo/config.toml` — Windows-only rustflags, static CRT settings, linker
  settings and static-library environment for the three targets.
- `__00_format.cmd`, `__01_update_clean.cmd`, `__02_update_clean_build.cmd`,
  `__03_repack_binaries.cmd` — convenience scripts used while maintaining the
  merged tree.

## How the seven projects were merged

The seven upstream repositories were independent Cargo workspaces, each with
its own `[workspace]` table, profiles, dependency versions, lint configuration
and per-project CI assumptions. Merging them required flattening all of that
into one workspace while keeping every member buildable.

1. **One virtual workspace.** A root `coreutils_win/Cargo.toml` lists every
   member from all seven projects. Nested `[workspace]`, `[workspace.package]`,
   `[workspace.dependencies]`, `[workspace.lints.*]`,
   `[workspace.metadata.*]`, `[profile.*]` and `[lints] workspace = true`
   tables were removed from the member manifests, so the root manifest is the
   only place that defines shared settings.
2. **Local coreutils crates.** The `uucore`, `uucore_procs`, `uutests` and
   `uutests_procs` crates are declared once in `[workspace.dependencies]` as
   path dependencies pinned to the workspace version. Every member uses
   `{ workspace = true }`, so the other six projects build against the code in
   this tree. There is no `[patch.crates-io]` table: a patch is ignored when the
   requested version does not match the local crate, which would silently pull
   the crates.io release instead. The explicit path dependency cannot do that.
3. **Directory names.** The upstream checkouts used `<project>-main` directory
   names. Every directory was renamed to the plain project name (`coreutils`,
   `awk`, `diffutils`, `findutils`, `grep`, `sed`, `tar`), and all workspace
   paths were updated to match.
4. **One edition.** Every member inherits `edition = "2024"` and the shared
   `rust-version` from the root manifest. `diffutils`, `findutils` and the tar
   support crates, which were still on edition 2021, were normalized with the
   rest.
5. **One version.** The workspace has a single date-based version. The member
   manifests inherit it with `version.workspace = true`; they do not carry
   their own release numbers. `version.txt` holds the same string and is used
   by the Windows resource build scripts.
6. **One build engine.** The upstream `rust-version` pins of the individual
   projects were removed in favor of the workspace value. Cargo's resolver v3
   therefore picks dependency versions compatible with the single workspace
   toolchain instead of resolving each project against a different minimum
   Rust version.
7. **Windows-only utility set.** Utilities whose behavior depends on Unix
   kernel interfaces were excluded and their source directories were deleted:
   `chcon`, `chgrp`, `chmod`, `chown`, `chroot`, `groups`, `id`, `install`,
   `logname`, `mkfifo`, `mknod`, `pinky`, `runcon`, `stat`, `stty`, `users` and
   `who`.
8. **Standalone binaries.** Every utility crate declares its own `[[bin]]`, so
   the build produces one executable per utility. The `tarapp` wrapper binary
   was renamed to `tar`, the duplicate `[[bin]] tar` entry in `uu_tar` was
   removed, and `uu_tar` uses `autobins = false` so the intended binary is the
   only one built. `findutils` keeps its four utilities as separate binaries,
   and `diffutils` now builds `diff` and `cmp` directly instead of a
   `diffutils` dispatcher. The `coreutils` multi-call binary was deleted and the
   whole aggregator package was removed, so no busybox/toybox-style wrapper and
   no feature-set package remain; the workspace members are the utility crates
   themselves.
9. **Shared Windows resources.** `winres_build.rs` resolves
   `resources/logos/app.ico`, `resources/app.manifest` and `version.txt` at the
   workspace root and embeds them into the executable. Every `uu_<utility>`
   package sets `build = "../../../../uu_winres_build.rs"`; project-level
   packages call `embed_windows_resources_for(...)` from their own build
   scripts. Each resource is linked with `cargo:rustc-link-arg-bin`, so it is
   attached only to the named binary of that package. Link-library directives
   propagate to dependents, and the previous setup therefore put both
   `uu_dir`'s and `uu_ls`'s VERSION block into `dir.exe`, which the linker
   rejected with `CVT1100: duplicate resource`. The resource version is derived
   from `version.txt`: `26.12.9` becomes `FileVersion` and `ProductVersion`
   `26.12.9.0`.
10. **English-only interface.** `uucore` previously embedded translations for
    many languages. All non-English Fluent files (including every `fr-FR.ftl`)
    were deleted, the embedding script now includes only the US-English
    resources, and runtime locale detection was removed from the message
    loader. This changes only the language of the program interface; Unicode
    handling, text encodings, character classes, collation and language-aware
    sorting/formatting remain available.
11. **Static CRT and Windows-only Cargo settings.** `.cargo/config.toml`
    contains the target rustflags, the static CRT selection and the
    static-library environment used by the Windows link. The Unix build-script
    branches and Unix linker assumptions were removed.
12. **One command.** `cargo build --release --workspace --bins --target ...`
    builds the complete suite for one target. There is no need to enter each
    project directory or to run seven separate builds.

## Dependency upgrade

Before the platform purge, the whole tree was brought to the newest versions
the workspace toolchain supports. The upgrade was run in this exact order:

```
cargo update
cargo clean
cargo install cargo-edit
cargo upgrade --incompatible allow
cargo update
```

Notes on the upgrade:

- The root `rust-version` was raised to the installed toolchain (`1.100`) and
  the per-project pins (`1.88`, `1.89`, `1.94`) were removed so resolver v3
  could select the newest compatible crates from one shared baseline.
- `cargo upgrade --incompatible allow` updated direct dependencies, including
  Clap 4.6, `regex` 1.13, `jiff` 1.1, `tempfile` 3.27, `memchr` 2.8,
  `thiserror` 2.0, `zip` 9, the ICU 2.4 family, and `notify` 8.2.2.
- `cargo update` was run afterwards to refresh the transitive graph. Stale
  locked releases were removed and the lockfile was reduced to versions that
  are compatible with the single toolchain.
- `cargo upgrade` repeatedly tried to move the local `uucore`/`uutests`
  dependencies of `grep` and `sed` back to `0.12.0`; those entries are kept at
  `0.13.0` to match the patched local crates.
- Two API migrations were needed after the upgrade:
  - **walkdir 3.0** removed the crate's `Result` alias and gave its
    `Metadata`/`FileType` their own types. `findutils` (and `grep`) were
    adapted to the new API, using the cached `std::fs::Metadata` for the
    find entry wrapper.
  - **num-prime 0.7** still requires `num-bigint` 0.4. The workspace therefore
    pins `num-bigint` 0.4.8 rather than 0.5.x, which would otherwise be chosen
    by the resolver.
- `cargo check --workspace --bins` was used as the gate after the upgrade and
  again after each stage of the platform purge.

## Windows-only purge

The purge happens at three levels: Cargo manifests, build scripts and Rust
source. The rule is simple: something is removed only when it is dead on all
three supported Windows targets. Anything that could still matter on one of
them is kept.

### 1. Manifest target tables

`[target.'cfg(...)'.dependencies]` and `[target.'cfg(...)'.dev-dependencies]`
sections that can never match a Windows MSVC target were removed, including
the Linux/Android/BSD/Apple/WASI/Unix variants. The sections that remain are
the ones reachable on Windows (`cfg(windows)`, `cfg(target_env = "msvc")`,
`cfg(not(target_os = "linux"))`, etc.). Redundant tables such as
`cfg(any(unix, windows, target_os = "wasi"))` were collapsed to their Windows
behavior.

Unused workspace dependencies that only existed for Unix code were removed
from the root manifest as the purge progressed (`dns-lookup`, `jiff-tzdb`,
`procfs`, `rlimit`, `selinux`, `utmp-classic`, `xattr`).

### 2. Cargo features and build scripts

Features that only selected Unix implementations were removed or reduced to
their Windows behavior. Examples include the SELinux feature chains in `cp`,
`ls`, `mkdir` and `mv`, the `nix`/`xattr`/`procfs` references in `uucore`
features, and the Unix branches in package build scripts. The remaining
feature names describe functionality that is actually compiled on Windows
(`feat_common_core`, encoding, formatting, i18n, checksum, and so on).

### 3. Source `cfg(...)` items

Source-level Unix code was removed with a cfg-aware purge rather than a raw
text search:

- Each `#[cfg(...)]` expression is evaluated against the three Windows targets.
  The evaluator understands `all`, `any`, `not`, `unix`, `windows`,
  `target_os`, `target_family`, `target_env`, `target_vendor`, `target_arch`
  and `target_pointer_width`.
- If the expression is **false** for all three targets, the annotated item is
  deleted (including any directly attached attributes and doc comments).
- If the expression is **true** for all three targets, only the attribute is
  removed and the item becomes unconditional.
- If the expression is **unknown** (for example `feature = "..."`, `test`,
  `target_feature = "..."`, or an architecture that is one of the supported
  ones), the item is left untouched. This makes the purge conservative: it
  cannot delete code that might be needed on one of the three targets.
- The scanner is token-aware for strings, raw strings, character literals,
  line comments and nested block comments, so attributes inside doc examples
  are not mistaken for real attributes.

Roughly 1,800 attribute-guarded items across about 180 source files were
removed or simplified in this pass. The work was done project by project and
compiled after each project: `awk`, `tar`, `diffutils`, `grep`, `sed`,
`findutils`, then `coreutils`.

Platform split modules that existed only for Unix (for example
`*/platform/unix.rs`, `*/platform/linux.rs` and `uptime/unix.rs`) are no longer
referenced by the Windows build. Their remaining Windows counterparts
(`platform/windows.rs`, `platform/other.rs`, and so on) are the only ones
compiled.

## Win32 bindings

The tree no longer depends on the `windows-sys` crate. Every Win32 call is
declared in a `bindings.rs` file next to the code that uses it:

- `coreutils/src/uucore/src/lib/bindings.rs` holds the shared primitives used by
  `uucore` and most utilities: `BOOL`, `HANDLE`, `LPCWSTR`, the file, volume,
  console and process constants, the `BY_HANDLE_FILE_INFORMATION`,
  `FILE_ID_INFO`, `FILE_STANDARD_INFO`, `SYSTEMTIME` and `WTS_SESSION_INFOW`
  structures, and the raw `extern "system"` declarations
  (`#[link(name = "...")]` + `#[link_name = "..."]`).
- `coreutils/src/uucore/src/lib/features/process/windows/bindings.rs` holds the
  job-object, console-control, waitable-timer and token-privilege calls used by
  the Windows signal emulation.
- `coreutils/src/uu/test/src/platform/bindings.rs` holds the access-control
  calls used by `test -r`, `-w`, `-x`, `-O` and `-G`.
- `coreutils/src/uu/**/Cargo.toml` no longer has a `windows-sys` target table;
  the remaining Windows constants and helpers come from `uucore::bindings`.

Bindings stay with their project on purpose. `tar`, `awk`, `grep`, `sed` and
`findutils` would get their own `bindings.rs` if they ever need one, instead of
importing `coreutils` internals.

The declarations keep the Windows SDK shape while Rust names them in snake
case. They are all `unsafe` and carry the SDK preconditions; a small set of safe
helpers is the only place that turns Win32 failure codes into Rust results:

- `cvt_bool(BOOL) -> io::Result<()>` and
  `cvt_handle(HANDLE) -> io::Result<HANDLE>` read `GetLastError` on failure.
- `cvt_bool_ctx("GetUserNameW", ok)` and `cvt_handle_ctx(..)` attach the failing
  operation through `anyhow` and return `Win32Error`, which implements
  `uucore::error::UError`.
- `last_error()` and `io_context("operation", result)` bridge plain
  `std::io::Error`s into the same contextual form.

`anyhow` is therefore a real dependency: it carries the operation/context chain
inside the bindings layer, while utilities keep returning `UResult` and keep
their localized messages. `windows-sys` remains in `Cargo.lock` only as a
transitive dependency of `clap`/`anstream`; no workspace member lists it.

## Progress log

The merged tree was brought to its final state in small, reviewable steps. The
order below is also a practical commit order:

1. **Documentation pipelines.** The `uudoc` binary in both coreutils and tar,
   the mdbook trees in coreutils, findutils and sed, the oranda site
   configuration, `__04_doc.cmd` and the upstream Makefiles were deleted. The
   workspace eventually kept rustdoc only.
2. **Aggregator and Unix utilities.** The `coreutils` multicall package, its
   `build.rs`, `src/lib.rs` and `src/common` helpers were removed, together with
   the tests for the Unix-only utilities whose sources had already been deleted:
   `chcon`, `chgrp`, `chmod`, `chown`, `chroot`, `groups`, `id`, `install`,
   `logname`, `mkfifo`, `mknod`, `pinky`, `runcon`, `stat`, `stty`, `users` and
   `who`.
3. **Workspace manifests.** One root manifest now owns the members, the shared
   `26.12.9` version, the dependency versions, the lint policy and the release
   profile. Local crates are declared once with an explicit path, every member
   consumes them with `{ workspace = true }`, and the per-project `Cargo.lock`
   files were replaced by one workspace lockfile.
4. **Per-project source purge.** The Unix-only `cfg` branches and Linux-only
   dependencies were removed project by project: awk, sed, diffutils, findutils,
   grep and tar first, then the remaining coreutils utilities and `uucore`.
5. **Linting.** `clippy::all` is denied for every member, `unsafe_op_in_unsafe_fn`
   and `unused_qualifications` are warned, and every finding was fixed. See
   [Code quality](#code-quality).
6. **Locking.** `parking_lot` replaces the remaining `std` mutexes, so the
   `.lock().unwrap()` calls disappear.
7. **Parallelism.** `rayon` hashes independent checksum operands in parallel and
   counts independent `wc` operands in parallel, while preserving argument order.
8. **Utility names.** The derived utility name drops a trailing `.exe`, so the
   localized strings, help template and diagnostics resolve correctly on
   Windows.
9. **`tar` naming.** The tar executable package is now `tar` (it was `tarapp`),
   its binary is `src/bin/tar.rs`, and the crates.io `tar` crate is aliased as
   `tar_crate` so the workspace name and the registry name no longer collide.
10. **Win32 bindings.** The `windows-sys` dependency was replaced by hand-written
    `#[link]` declarations in per-project `bindings.rs` files. See
    [Win32 bindings](#win32-bindings).
11. **Error context and locking.** `anyhow` carries the failing Win32 operation
    in the bindings layer, and `parking_lot` replaces the remaining `std`
    mutexes, including the `tar` test-directory lock.
12. **Release.** The shared version moved from the intermediate `26.12.8` build to
    `26.12.9`.

## Code quality

The merged tree is held to a single lint policy that every member opts into with
`[lints]` + `workspace = true`. The tables live once in the root manifest:

- `[workspace.lints.rust]` sets `unsafe_op_in_unsafe_fn = "warn"` and
  `unused_qualifications = "warn"`.
- `[workspace.lints.clippy]` sets `all = { level = "deny", priority = -1 }`, so
  the correctness, suspicious, style, complexity and performance groups are
  errors rather than suggestions.

`clippy::pedantic` is deliberately not enabled: it reports about eighty
findings in `uucore` alone, most of which fight the existing upstream style
(explicit `as` casts, `must_use_candidate`, numeric-literal separators) without
catching defects. Enabling it would have required a large, noisy rewrite that
the platform purge did not otherwise need.

The first full clippy run over the merged workspace produced about 430 warning
lines. Roughly 300 of them were the same three `collapsible_if` findings in the
shared `winres_build.rs` file, repeated once per crate because that file is
`include!`d by every build script; fixing it there removed all of those copies.
The remaining findings were real and were fixed one by one:

- `collapsible_if` in `findutils` matchers, `locate`, `find` and `xargs`, and in
  `diffutils` (`bre`, `cmp`, `diff`, `params`). The `find` cases were rewritten
  as `if ... && let ...` let-chains, which edition 2024 supports.
- `needless_return` and `let_and_return` in `ls`, `dd`, `pwd`, `kill`, `sort`,
  `sed/fast_io` and `uucore/features/fs`.
- `single_match`-style duplication and unneeded unit expressions in the same
  files.
- `redundant_closure` and `unnecessary_qualification`: `std::cmp::min`,
  `std::mem::take`, `std::io::Result`, `std::convert::AsRef`,
  `std::borrow::ToOwned`, `std::clone::Clone`, `std::marker::PhantomData` and
  similar fully qualified paths were replaced by the imports already in scope.
  The one deliberate exception is `winres_build.rs`, where
  `#[allow(unused_qualifications)]` keeps `std::path::Path` qualified because
  that file is `include!`d into build scripts that may or may not import
  `Path` themselves.
- `empty_line_after_doc_comments` in `uucore/features/update_control`.
- A duplicated `#[regex]` attribute in the `awk` lexer, merged into a single
  alternation.

`todo!` and `unimplemented!` remain in `awk` on purpose, so no `todo` lint is
enabled.

### Locking

`parking_lot` 0.12 replaces `std::sync::Mutex` where the tree keeps shared
mutable state. It was already in the dependency graph through `rayon`, so this
adds no new transitive crates. `parking_lot::Mutex` has no poisoning, so the
`.lock().unwrap()` calls that `std::sync::Mutex` forced disappear:

- `sort` uses it for the temporary-directory name counter.
- `grep` uses it to serialize Oniguruma pattern compilation, because the
  underlying `onig_new_deluxe` call is not thread-safe.
- `tar` uses it to serialize the tests that change the process-wide current
  directory, so a failed test can no longer poison the lock for the rest of the
  run.

### Parallelism

`rayon` 1.12 drives independent per-file work. Both users collect results and
then print or sum them in argument order, so output is byte-for-byte identical
to the sequential implementation:

- **Checksum utilities** (`md5sum`, `sha1sum`, `sha224sum`, `sha256sum`,
  `sha384sum`, `sha512sum`, `b2sum`, `cksum`) hash independent files in
  parallel. The work is split out into a `FileChecksum` result type plus
  `checksum_path`/`checksum_stdin`/`checksum_reader` helpers in
  `uucore/features/checksum/compute.rs`. Single operands, standard input and
  raw (`--raw`) output stay sequential. Errors keep their argument order too:
  a missing first file is still reported before a later success.
- **`wc`** counts ordinary file operands in parallel when at least two are
  given, then adds the per-file counts for the `total` line. The counting logic
  moved into a `report_count` helper so the sequential and parallel paths share
  exactly the same arithmetic.

## Verification

- `cargo check --workspace --bins --message-format short` is the fast gate used
  throughout the merge, the dependency upgrade and the platform purge.
- `cargo clippy --workspace --bins -- -D warnings` passes with no findings.
- `cargo check --workspace --all-targets` also compiles the test and bench
  targets, so a broken test module cannot hide behind the binary-only gate.
- Formatting is not enforced workspace-wide. Under the current toolchain a
  `cargo fmt --all` rewrites hundreds of unrelated inherited files, so each
  change keeps the surrounding style instead of reformatting the tree.
- `cargo build --release --workspace --bins --target <target>` is the final
  gate for each supported architecture. All three targets build, and each
  release directory contains 102 executables.
- No workspace member lists `windows-sys`; every Win32 call goes through a
  `bindings.rs` module, which is also compiled and linted as part of the gate.
- The `tar` package builds under the name `tar`, with `tar_crate` as the aliased
  registry dependency, so `cargo check -p tar@26.12.9 --bins` succeeds despite
  the registry crate of the same name.
- No `coreutils.exe`, `diffutils.exe` or `uudoc.exe` is produced.
- The produced executables were smoke-tested directly, for example
  `echo.exe --version`, `find.exe --version`, `diff.exe --version`,
  `cmp.exe --version` and `tar.exe --version`. They report the shared workspace
  version, and the embedded version resource is that same version with a fourth
  `.0` component, in every executable of every target.
- The tree currently declares `26.12.9`. The bump changes only that shared
  string, so it was validated with `cargo check` and
  `cargo clippy -- -D warnings`; the release command above restamps the
  resources.
- The parallel checksum and `wc` paths were checked against the sequential
  behaviour: `md5sum.exe a b c` and `md5sum.exe c b a` produce the same two
  hashes in the requested order, a missing file still reports first, and
  `wc -l` prints one line per operand followed by the correct `total`.
- Utility names are normalized by dropping a trailing `.exe`, so `wc.exe` looks
  up the same `wc` strings, help template and diagnostics as `wc` does. Without
  this, running an executable by its full Windows name printed untranslated
  message ids such as `wc-about` instead of the English text.
- Unit and integration tests were intentionally not run during this merge
  phase. They will be brought back after the Windows-only tree is finalized.

## Windows OS specifics

- manifest (generic), compatibility and long-file paths support sections (no segmented heap).
- VersionInfo (specific) but same version (points to original repo).
- icon (same).
- linking - `/LARGEADDRESSAWARE` (just for x86) - Lets a 32-bit process address more than 2 GB of memory (removes a guard flag).
- linking - `/OPT:REF` - Removes functions and data that nothing references (Smaller binary. This is already the default for release builds).
- linking - `/OPT:ICF` - Merges identical functions, identical `COMDAT` folding (Smaller binary. Also default for release builds).
- linking - `/DEBUG:NONE` - Produces no debug information or PDB (Smaller output and faster links, but no symbols for debugging or useful crash stack traces).
- linking - `/DYNAMICBASE` - Enables ASLR, so the executable loads at a randomized address (Security hardening. Normally on already).
- linking - `/NXCOMPAT` - Marks the executable as compatible with DEP, no-execute memory (Security hardening. Normally on already).
- linking - `/LTCG` - Enables link-time code generation (Probably does little here, since Rust's own LTO works differently).
- linking - `-C target-feature=+crt-static` - Statically links the MSVC C runtime into the executable (The binary runs without needing `vcruntime140.dll` installed).

this together with normal release profile (most, optimized for speed)

```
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

- `codegen-units = 1` - Compiles the crate as one unit, so LLVM can optimize across the whole crate (Much slower compiles, and less parallelism. Usually worth it for shipping binaries).
- `debug = false` - Produces no debug info (Smaller output, but no line numbers in debuggers or backtraces).
- `incremental = false` - Disables incremental compilation for release (Release is already non-incremental by default, so this just makes it explicit).
- `lto = true` - Enables "fat" link-time optimization across all crates, including dependencies (Slowest link step, but allows inlining and dead-code removal across crate boundaries).
- `opt-level = 3` - Maximum speed optimizations (Larger code than "s" or "z". Use "s" or "z" if binary size matters more than speed).
- `panic = "abort"` - Doesn't embed runtime library search paths (This is a Unix/ELF concept, so it has no effect on Windows. It's already the default).
- `rpath = false` - Doesn't embed runtime library search paths (This is a Unix/ELF concept, so it has no effect on Windows. It's already the default).
- `strip = true` - Removes symbol tables from the final binary (Smaller file, but stack traces show addresses instead of function names).


## git history purge

- the changes are too deep and vast, it would create a huge diff and slow down the repository.
- I relay on generic description in changelog and readme and pretty much every version I will purge the repo history.

```txt
git checkout --orphan tmp-rewrite
git add -A
git commit -m "26.12.9"
git push --force origin tmp-rewrite:master
git checkout master
git branch -D tmp-rewrite
```

## Notes and limitations

- This is a source-level merge, not a fork of every upstream file. Remaining
  upstream CI files that are not used by the Cargo build may still be present in
  the project directories.
- Documentation is generated by rustdoc only. The `uudoc` binary, the mdbook
  trees and the oranda site configuration were removed together with their
  manpage, completion, tldr and HTML generation dependencies.
- Local crates are referenced by explicit workspace path dependencies pinned to
  the project version. Registry resolution is only used for third-party crates.
- The `version.txt` and `changelog.txt` files inside individual project
  directories are left over from upstream and are ignored by the merged build;
  the root files are authoritative.
- Release builds use `lto = true`, `codegen-units = 1`, `panic = "abort"` and
  `strip = true`, so a full three-target release build is relatively slow but
  produces small, self-contained executables.
- The Unix-only utilities were deleted at the source level, not merely
  excluded, so they cannot be built accidentally. The workspace `exclude` list
  now only keeps the upstream test directories out of the build.
