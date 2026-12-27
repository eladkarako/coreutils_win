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

set "NO_COLOR=1"

pushd "%~sdp0"
call "C:\Program Files\Microsoft Visual Studio\18\Community\VC\Auxiliary\Build\vcvarsall.bat" amd64

title pre-build - clippy
1>"__03_test__01_clippy.log"       echo.cargo clippy --workspace --target x86_64-pc-windows-msvc -- -D warnings
cargo clippy --workspace --target x86_64-pc-windows-msvc -- -D warnings  2>&1  |  tee --append "__03_test__01_clippy.log"

title pre-build check
1>"__03_test__02_cargo_check.log"  echo.cargo check --workspace --target x86_64-pc-windows-msvc
cargo check --workspace --target x86_64-pc-windows-msvc  2>&1  |  tee --append "__03_test__02_cargo_check.log"

title x86_64-pc-windows-msvc
1>"__03_test__03_cargo_test.log"   echo.cargo test --release --workspace --bins --target x86_64-pc-windows-msvc
cargo test --release --workspace --bins --target x86_64-pc-windows-msvc  2>&1  |  tee --append "__03_test__03_cargo_test.log"

timeout /t 10
popd
endlocal
exit /b 0
