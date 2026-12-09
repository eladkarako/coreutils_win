::@echo off

::------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
:: Windows-only build script for the merged workspace.
:: Supported targets: x86_64-pc-windows-msvc, i686-pc-windows-msvc, aarch64-pc-windows-msvc.
::------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

chcp 65001 1>nul 2>nul
set "LANG=en_US.UTF-8"
set "LANGUAGE=en_US"
set "LC_CTYPE=en_US.UTF-8"
set "LC_NUMERIC=en_US.UTF-8"
set "LC_TIME=en_US.UTF-8"
set "LC_COLLATE=en_US.UTF-8"
set "LC_MONETARY=en_US.UTF-8"
set "LC_MESSAGES=en_US.UTF-8"
set "LC_PAPER=en_US.UTF-8"
set "LC_NAME=en_US.UTF-8"
set "LC_ADDRESS=en_US.UTF-8"
set "LC_TELEPHONE=en_US.UTF-8"
set "LC_MEASUREMENT=en_US.UTF-8"
set "LC_IDENTIFICATION=en_US.UTF-8"
set "LC_ALL=en_US.UTF-8"
set "TZ=UTC"

pushd "%~sdp0"


::------------------ run once, on Windows for all builds.
:: `cargo upgrade` is intentionally not used: it rewrites version requirements,
:: previously replacing the local uucore/uutests path dependencies with registry
:: releases and raising num-bigint past the release that num-prime supports.
:: Update only the lockfile, then review the result.
cargo update


::------------------ clean before the release build.
cargo clean


::------------------ update toolchains and components (Windows)
rustup update


::---------------------------------------------------------------- build for Windows (on Windows)
title adding targets
rustup target add   x86_64-pc-windows-msvc   i686-pc-windows-msvc  aarch64-pc-windows-msvc

title x86_64-pc-windows-msvc
cargo build  --release  --workspace  --bins  --target   x86_64-pc-windows-msvc

title i686-pc-windows-msvc
cargo build  --release  --workspace  --bins  --target   i686-pc-windows-msvc

title aarch64-pc-windows-msvc
cargo build  --release  --workspace  --bins  --target   aarch64-pc-windows-msvc

pause
exit /b 0
