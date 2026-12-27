::@echo off
setlocal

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
::set "TZ=UTC"

pushd "%~sdp0"

title pre-build - clippy
cargo clippy --workspace --all-targets -- -D warnings

title pre-build check
cargo check --workspace --all-targets

title x86_64-pc-windows-msvc
call "C:\Program Files\Microsoft Visual Studio\18\Community\VC\Auxiliary\Build\vcvarsall.bat" amd64
cargo build --release --workspace --bins --target x86_64-pc-windows-msvc

title i686-pc-windows-msvc
call "C:\Program Files\Microsoft Visual Studio\18\Community\VC\Auxiliary\Build\vcvarsall.bat" amd64_x86
cargo build --release --workspace --bins --target i686-pc-windows-msvc

title aarch64-pc-windows-msvc
call "C:\Program Files\Microsoft Visual Studio\18\Community\VC\Auxiliary\Build\vcvarsall.bat" amd64_arm64
cargo build --release --workspace --bins --target aarch64-pc-windows-msvc

timeout /t 10
popd
endlocal
exit /b 0
