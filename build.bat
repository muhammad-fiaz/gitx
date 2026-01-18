@echo off
setlocal

REM Check for Cargo
where cargo >nul 2>nul
if %errorlevel% neq 0 (
    echo Error: Cargo not found. Please install Rust from https://rustup.rs/
    exit /b 1
)

echo Building gitx (release)...
cargo build --release
if %errorlevel% neq 0 (
    echo Build failed.
    exit /b 1
)

REM Define install paths
set "INSTALL_BASE=%USERPROFILE%\.gitx"
set "INSTALL_BIN=%INSTALL_BASE%\bin"

if not exist "%INSTALL_BIN%" mkdir "%INSTALL_BIN%"

REM Copy binary
copy /Y "target\release\gitx.exe" "%INSTALL_BIN%\gitx.exe"
if %errorlevel% neq 0 (
    echo Installation failed.
    exit /b 1
)

echo Installed to %INSTALL_BIN%

REM Update PATH safely using PowerShell to prevent truncation
powershell -NoProfile -ExecutionPolicy Bypass -Command ^
    "$path = [Environment]::GetEnvironmentVariable('Path', 'User');" ^
    "$bin = '%INSTALL_BIN%'; " ^
    "if ($path -notlike \"*$bin*\") {" ^
    "   [Environment]::SetEnvironmentVariable('Path', \"$path;$bin\", 'User');" ^
    "   Write-Host 'Added to User PATH. Please restart your terminal/cmd to apply changes.'" ^
    "} else {" ^
    "   Write-Host 'Already in PATH.'" ^
    "}"

echo.
echo gitx installed successfully!
endlocal
