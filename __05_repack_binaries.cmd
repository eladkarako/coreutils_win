::@echo off
chcp 65001 1>nul 2>nul
pushd "%~dp0"

set "BINARY="
for %%I in ("%CD%") do (
  set "BINARY=%%~nxI"
  goto EXIT_LOOP_BINARY
)
:EXIT_LOOP_BINARY

pushd "%CD%\target"

goto MAIN


::------------------------------------------------
:METHOD
  setlocal
  set "TARGET_NAME=%~1"
  set "RELEASE_DIR=%CD%\%TARGET_NAME%\release"

  if not exist "%RELEASE_DIR%" (
    echo Missing %RELEASE_DIR%, skipping.
    endlocal
    goto :eof
  )

  title %TARGET_NAME%
  start "" /MIN /ABOVENORMAL "7z.exe" a -tzip -y -ssp -sse -ssw -mmt4 -mx9 -mm=Deflate -mem=ZipCrypto -w"%CD%" -x!"%TARGET_NAME%.zip" "%TARGET_NAME%.zip" "%RELEASE_DIR%\*.exe" "%RELEASE_DIR%\*.dll"
  endlocal
  goto :eof
::------------------------------------------------




:MAIN
for %%x in (
i686-pc-windows-msvc
x86_64-pc-windows-msvc
aarch64-pc-windows-msvc
) do (
  call :METHOD "%%x"
)

::-------------------------------------------------------------------------------------
:: zip packing every built executable (and DLL) of each Windows target.
:: - zip files, named by the target's name, under '/target/'
:: - multi-process (parallel run). 4 threads, max compression. compatible zip.
:: - assumes '7z.exe' folder is in system's PATH.
::-------------------------------------------------------------------------------------
