# Build HAMZA from source and install it for the current user (Windows 10/11, x64).
#
#   scripts\install.ps1          check, ask before every change, build, install
#   scripts\install.ps1 -Check   only report what is there and what is missing
#
# Missing tools are installed with winget. This script asks for no administrator rights itself;
# the Visual Studio build tools show their own Windows prompt. See docs/INSTALL.md.
param([switch]$Check)
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

function Ok($text) { Write-Host "  ok       $text" }
function Miss($text) { Write-Host "  missing  $text" }
function Ask($text) { (Read-Host "$text [y/N]") -match "^[yY]" }
function Has($name) { [bool](Get-Command $name -ErrorAction SilentlyContinue) }
function Run($command, [string[]]$arguments) {
  & $command @arguments
  if ($LASTEXITCODE -ne 0) { throw "$command ended with $LASTEXITCODE" }
}
# "rustc 1.92.0 (...)" or "v24.1.0" -> version; nothing when the tool is absent
function VersionOf($name) {
  if ((Has $name) -and ((& $name --version | Out-String) -match "(\d+\.\d+(\.\d+)?)")) { [version]$Matches[1] }
}

Write-Host "HAMZA: checking this computer"
if (-not [Environment]::Is64BitOperatingSystem) { throw "HAMZA needs 64-bit Windows" }
Ok "Windows $([Environment]::OSVersion.Version)"
$ram = [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB)
$model = if ($ram -ge 16) { "qwen3:8b" } else { "qwen3:4b" }
Ok "$ram GB memory (suggested local model: $model)"
$free = [math]::Floor((Get-Item .).PSDrive.Free / 1GB)
if ($free -ge 15) { Ok "$free GB free disk space" } else { Miss "15 GB of free disk space for the build ($free GB free)" }

$need = @()
$vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
$tools = if (Test-Path $vswhere) {
  & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
}
if ($tools) { Ok "Visual Studio C++ build tools" } else {
  Miss "Visual Studio C++ build tools (several GB)"
  $need += , @("Microsoft.VisualStudio.2022.BuildTools", "--override", "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended")
}
$rust = VersionOf "rustc"
if ($rust -ge [version]"1.92") { Ok "Rust $rust" } else { Miss "Rust 1.92 or newer"; $need += , @("Rustlang.Rustup") }
$node = VersionOf "node"
if ($node -ge [version]"22.0") { Ok "Node.js $node" } else { Miss "Node.js 22 or newer"; $need += , @("OpenJS.NodeJS.LTS") }
if (Has "pnpm") { Ok "pnpm" } else { Miss "pnpm"; $need += , @("pnpm.pnpm") }
if (Has "ollama") { Ok "Ollama" } else { Write-Host "  optional Ollama for local models: https://ollama.com/download" }
foreach ($tool in @(@("ffmpeg", "GIF, audio and video studio"), @("pdftotext", "PDF reading (Poppler)"))) {
  if (Has $tool[0]) { Ok $tool[0] } else { Write-Host "  optional $($tool[0]): $($tool[1])" }
}

if ($Check) { exit [int]($need.Count -gt 0 -or $free -lt 15) }
if ($free -lt 15) { throw "free some disk space first" }
if ($need.Count -gt 0) {
  if (-not (Has "winget")) { throw "install the missing tools yourself, or 'App Installer' from the Microsoft Store" }
  foreach ($package in $need) {
    if (-not (Ask "Install $($package[0]) with winget?")) { throw "stopped: $($package[0]) is missing" }
    $extra = if ($package.Count -gt 1) { $package[1..($package.Count - 1)] } else { @() }
    Run "winget" (@("install", "--exact", "--id", $package[0]) + $extra)
  }
  $env:Path = [Environment]::GetEnvironmentVariable("Path", "Machine") + ";" + [Environment]::GetEnvironmentVariable("Path", "User")
  if (Has "rustup") { Run "rustup" @("default", "stable") }
}

Write-Host "HAMZA: building (10-20 minutes the first time)"
Run "pnpm" @("install", "--frozen-lockfile")
Run "pnpm" @("tauri", "build", "--bundles", "nsis")
$setup = Get-ChildItem target\release\bundle\nsis\*-setup.exe | Sort-Object LastWriteTime | Select-Object -Last 1
$installer = Start-Process $setup.FullName -Wait -PassThru
if ($installer.ExitCode -ne 0) { throw "HAMZA was not installed: the installer was closed or failed ($($installer.ExitCode))" }

if (Has "ollama") { Write-Host "For a local model run: ollama pull $model" }
else { Write-Host "For a local model install Ollama (https://ollama.com/download), then run: ollama pull $model" }
Write-Host "Done. Press Alt+Space in any app to call HAMZA."
Write-Host "The build files (target) can be removed with: cargo clean"
