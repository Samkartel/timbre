@echo off
rem Verification rapide de la compilation (lib, bin, tests).
cd /d "%~dp0.."
set PATH=%USERPROFILE%\.cargo\bin;%USERPROFILE%\.local\mingw64\mingw64\bin;%PATH%
if exist check-done.txt del check-done.txt
cargo +stable-x86_64-pc-windows-gnu check --all-targets > check.log 2>&1
echo %ERRORLEVEL% > check-done.txt
