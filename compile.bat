@echo off
setlocal
cd /d "%~dp0"
title SFSymbols - Release Build
if not exist Cargo.toml goto failed
if exist "%USERPROFILE%\.cargo\bin\cargo.exe" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>&1
if errorlevel 1 (
 echo Install Rust and the Visual Studio C++ Build Tools first.
 goto failed
)
echo Building SFSymbols in release mode...
cargo build --release -p night-catalog
if errorlevel 1 goto failed
if not exist "target\release\sfsymbols.exe" goto failed
if not exist dist mkdir dist
copy /y "target\release\sfsymbols.exe" "dist\SFSymbols.exe" >nul
if errorlevel 1 goto failed
echo Build successful: %CD%\dist\SFSymbols.exe
explorer /select,"%CD%\dist\SFSymbols.exe"
pause
exit /b 0
:failed
echo Build failed. Review the terminal output above.
pause
exit /b 1
