# Installs the latest Hearsay on Windows.
#
#   irm https://raw.githubusercontent.com/harshrastogii/hearsay/main/install.ps1 | iex
#
# Hearsay installs for your user only (no admin needed) and keeps itself up
# to date after that.
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"  # Invoke-WebRequest is far faster without the progress bar

if (-not [Environment]::Is64BitOperatingSystem) { throw "Hearsay needs 64-bit Windows." }

$url = "https://github.com/harshrastogii/hearsay/releases/latest/download/Hearsay_windows_x64-setup.exe"
$setup = Join-Path $env:TEMP "Hearsay-setup.exe"

Write-Host "Downloading Hearsay..." -ForegroundColor Cyan
Invoke-WebRequest -Uri $url -OutFile $setup -UseBasicParsing

Write-Host "Installing..." -ForegroundColor Cyan
Get-Process Hearsay -ErrorAction SilentlyContinue | Stop-Process -Force
$p = Start-Process -FilePath $setup -ArgumentList "/S" -Wait -PassThru
Remove-Item $setup -Force -ErrorAction SilentlyContinue
if ($p.ExitCode -ne 0) { throw "The installer stopped with code $($p.ExitCode)." }

Write-Host "Hearsay is installed. Find it in the Start menu." -ForegroundColor Green
if (-not (Get-Command ffmpeg -ErrorAction SilentlyContinue)) {
  Write-Host "Optional: 'winget install Gyan.FFmpeg' lets Groq, Azure and Google take large files."
}
