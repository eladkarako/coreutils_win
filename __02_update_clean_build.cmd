::@echo off

::------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
:: Windows-only build script for the merged workspace.
:: Supported targets: x86_64-pc-windows-msvc, i686-pc-windows-msvc, aarch64-pc-windows-msvc.
::
:: Stages: toolchain -> lockfile -> clean -> lint/compile gates -> release build -> completeness check.
:: Each stage aborts the script, so a broken tree is never handed to __03_repack_binaries.cmd.
::------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

setlocal EnableExtensions EnableDelayedExpansion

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

set "TARGETS=x86_64-pc-windows-msvc i686-pc-windows-msvc aarch64-pc-windows-msvc"

pushd "%~sdp0"


::------------------ toolchains first: a rustup update invalidates every artifact built below.
title updating toolchains
rustup update                    || goto :fail
rustup target add %TARGETS%      || goto :fail


::------------------ run once, on Windows for all builds.
:: `cargo upgrade` is intentionally not used: it rewrites version requirements,
:: previously replacing the local uucore/uutests path dependencies with registry
:: releases and raising num-bigint past the release that num-prime supports.
:: Update only the lockfile, then review the result.
title updating the lockfile
cargo update                     || goto :fail


::------------------ clean before the release build.
title cleaning
cargo clean                      || goto :fail


::---------------------------------------------------------------- gate the tree before spending time on release codegen.
:: `cargo build --bins` only links executables, so a broken test, bench or library
:: would go unnoticed. The clippy pass now covers every target (libraries, bins,
:: tests and benches) and enforces the shared policy with warnings as errors;
:: `cargo check --all-targets` then confirms everything type-checks.
title clippy - workspace, all targets
cargo clippy --workspace --all-targets -- -D warnings   || goto :fail

title check - workspace, all targets
cargo check --workspace --all-targets            || goto :fail


::---------------------------------------------------------------- release build for every supported Windows target
for %%T in (%TARGETS%) do (
  title %%T
  cargo build --release --workspace --bins --target %%T   || goto :fail
  call :verify "%%T"                                     || goto :fail
)

goto :success


::------------------------------------------------
:verify
:: Confirms that a release tree contains the expected executables, none of the
:: retired aggregators, and the shared version resource.
setlocal
set "TARGET_NAME=%~1"
set "RELEASE_DIR=%CD%\target\%TARGET_NAME%\release"

if not exist "%RELEASE_DIR%\*.exe" (
  echo ERROR: no executables in "%RELEASE_DIR%".
  endlocal
  exit /b 1
)

set "MISSING="
for %%B in (
  cat.exe
  cp.exe
  factor.exe
  ls.exe
  sort.exe
  tar.exe
  wc.exe
  awk.exe
  diff.exe
  find.exe
  grep.exe
  locate.exe
  sed.exe
) do (
  if not exist "%RELEASE_DIR%\%%B" set "MISSING=!MISSING! %%B"
)
if defined MISSING (
  echo ERROR: %TARGET_NAME% is missing:!MISSING!
  endlocal
  exit /b 1
)

for %%B in (coreutils.exe diffutils.exe uudoc.exe) do (
  if exist "%RELEASE_DIR%\%%B" (
    echo ERROR: %TARGET_NAME% still contains the retired %%B.
    endlocal
    exit /b 1
  )
)

set "COUNT=0"
for %%F in ("%RELEASE_DIR%\*.exe") do set /a COUNT+=1

for /f "usebackq delims=" %%V in ("%CD%\version.txt") do set "EXPECTED_VERSION=%%V"
powershell -NoProfile -ExecutionPolicy Bypass -Command ^
  "$v = (Get-Item -LiteralPath '%RELEASE_DIR%\cat.exe').VersionInfo.FileVersion; if ($v -ne '%EXPECTED_VERSION%.0') { Write-Host ('ERROR: FileVersion ' + $v + ', expected %EXPECTED_VERSION%.0'); exit 1 }"
if errorlevel 1 (
  endlocal
  exit /b 1
)

echo   %TARGET_NAME%: !COUNT! executables, FileVersion %EXPECTED_VERSION%.0
endlocal
exit /b 0


:success
title done
echo.
echo Built %TARGETS%
echo Run __03_repack_binaries.cmd to zip every release tree.
pause
popd
exit /b 0


:fail
title failed
echo.
echo Build failed. See the messages above.
pause
popd
exit /b 1
