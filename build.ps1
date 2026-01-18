# Check if Cargo is installed
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Error "Error: Rust/Cargo is not found in PATH."
    Write-Host "Please install Rust from https://rustup.rs/"
    exit 1
}

Write-Host "Building gitx (release)..." -ForegroundColor Cyan
cargo build --release

if ($LASTEXITCODE -ne 0) {
    Write-Error "Build failed."
    exit $LASTEXITCODE
}

# Define install paths
$InstallBase = "$HOME\.gitx"
$InstallBin = "$InstallBase\bin"

# Create directories
if (-not (Test-Path $InstallBin)) {
    New-Item -ItemType Directory -Force -Path $InstallBin | Out-Null
}

# Copy binary
$Source = "target\release\gitx.exe"
$Dest = "$InstallBin\gitx.exe"

Write-Host "Installing to $InstallBin..." -ForegroundColor Cyan
Copy-Item -Path $Source -Destination $Dest -Force

# Update PATH
$UserPath = [Environment]::GetEnvironmentVariable("Path", [EnvironmentVariableTarget]::User)
if ($UserPath -notlike "*$InstallBin*") {
    Write-Host "Adding $InstallBin to User PATH..." -ForegroundColor Yellow
    [Environment]::SetEnvironmentVariable("Path", "$UserPath;$InstallBin", [EnvironmentVariableTarget]::User)
    $env:Path += ";$InstallBin"
    Write-Host "Success! PATH updated." -ForegroundColor Green
} else {
    Write-Host "Path already configured." -ForegroundColor Green
}

Write-Host "`ngitx installed successfully!" -ForegroundColor Green
Write-Host "Try running: gitx --help"
