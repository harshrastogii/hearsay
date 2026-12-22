# Installs the latest Saymoth on Windows.
#
#   irm https://raw.githubusercontent.com/harshrastogii/saymoth/main/install.ps1 | iex
#
# Saymoth installs for your user only (no admin needed) and keeps itself up
# to date after that.
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"  # Invoke-WebRequest is far faster without the progress bar

if (-not [Environment]::Is64BitOperatingSystem) { throw "Saymoth needs 64-bit Windows." }

$url = "https://github.com/harshrastogii/saymoth/releases/latest/download/Saymoth_windows_x64-setup.exe"
$setup = Join-Path $env:TEMP "Saymoth-setup.exe"

Write-Host "Downloading Saymoth..." -ForegroundColor Cyan
Invoke-WebRequest -Uri $url -OutFile $setup -UseBasicParsing

Write-Host "Installing..." -ForegroundColor Cyan
Get-Process Saymoth -ErrorAction SilentlyContinue | Stop-Process -Force
$p = Start-Process -FilePath $setup -ArgumentList "/S" -Wait -PassThru
Remove-Item $setup -Force -ErrorAction SilentlyContinue
if ($p.ExitCode -ne 0) { throw "The installer stopped with code $($p.ExitCode)." }

Write-Host "Saymoth is installed. Find it in the Start menu." -ForegroundColor Green
if (-not (Get-Command ffmpeg -ErrorAction SilentlyContinue)) {
  Write-Host "Optional: 'winget install Gyan.FFmpeg' lets Groq, Azure and Google take large files."
}
