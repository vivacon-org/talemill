@echo off
rem Windows: .\run does the same as ./run.sh. It takes the shell that comes with Git for Windows.
setlocal
set "SH="
for /f "delims=" %%g in ('where git 2^>nul') do if not defined SH if exist "%%~dpg..\bin\sh.exe" set "SH=%%~dpg..\bin\sh.exe"
if not defined SH if exist "%ProgramFiles%\Git\bin\sh.exe" set "SH=%ProgramFiles%\Git\bin\sh.exe"
if not defined SH if exist "%LocalAppData%\Programs\Git\bin\sh.exe" set "SH=%LocalAppData%\Programs\Git\bin\sh.exe"
if not defined SH (
  echo Git for Windows is missing. Get it with: winget install Git.Git
  exit /b 1
)
"%SH%" "%~dp0run.sh" %*
exit /b %errorlevel%
