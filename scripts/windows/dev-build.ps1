<#
.SYNOPSIS
Builds this checkout's Ardia for Windows as a runnable folder, keeping Cargo's disk use small.

.DESCRIPTION
Compiles ardia-app-host with the ci-package profile (no debug info, no LTO, no incremental cache), fetches the
pinned prebuilt engine once into target\windows-dev, adds uBlock Origin when Git Bash is found, and assembles the
app into -Out with Ardia.exe as its launcher. Only the pinned engine is kept in the cache.

.PARAMETER Out
Folder to assemble into. It is replaced on every run. Default: target\windows-dev\Ardia.

.PARAMETER Release
Builds with the release profile (ThinLTO) instead of ci-package. Slower, smaller and faster at run time.

.PARAMETER TestBuild
Marks the folder as a test build so a scratch ARDIA_DATA_DIR is honoured.

.PARAMETER Run
Starts the assembled Ardia.exe when done.

.EXAMPLE
scripts\windows\dev-build.ps1 -Run
#>
param(
  [string]$Out = "",
  [switch]$Release,
  [switch]$TestBuild,
  [switch]$Run
)

$ErrorActionPreference = "Stop"
$repository = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$cache = Join-Path $repository "target\windows-dev"
if (-not $Out) { $Out = Join-Path $cache "Ardia" }
$cpu = if ($env:PROCESSOR_ARCHITECTURE -eq "ARM64") { "arm64" } else { "x64" }
$profileName = if ($Release) { "release" } else { "ci-package" }

function Invoke-Native([scriptblock]$command) {
  $previous = $ErrorActionPreference
  $ErrorActionPreference = "Continue"
  try {
    & $command
    return $LASTEXITCODE
  } finally {
    $ErrorActionPreference = $previous
  }
}

function Set-DefaultEnv([string]$name, [string]$value) {
  if (-not [Environment]::GetEnvironmentVariable($name)) { [Environment]::SetEnvironmentVariable($name, $value) }
}

Set-DefaultEnv "CARGO_INCREMENTAL" "0"
Set-DefaultEnv "CARGO_NET_RETRY" "10"
Set-DefaultEnv "CARGO_HTTP_MULTIPLEXING" "false"
Set-DefaultEnv "CARGO_HTTP_TIMEOUT" "180"
Set-DefaultEnv "CARGO_NET_GIT_FETCH_WITH_CLI" "true"
$env:CARGO_PROFILE_CI_PACKAGE_STRIP = "none"
$env:CARGO_PROFILE_RELEASE_STRIP = "none"
New-Item -ItemType Directory -Path $cache -Force | Out-Null

Push-Location $repository
try {
  $code = Invoke-Native { cargo build --locked --profile $profileName -p ardia-app-host 2>&1 | Out-Host }
  if ($code -ne 0) { throw "cargo build failed" }
} finally {
  Pop-Location
}
$targetRoot = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repository "target" }
$appDll = Join-Path $targetRoot "$profileName\ardia_app_host.dll"
if (-not (Test-Path -LiteralPath $appDll -PathType Leaf)) { throw "cargo produced no $appDll" }

$prebuilt = Get-Content -LiteralPath (Join-Path $PSScriptRoot "engine\prebuilt.json") -Raw | ConvertFrom-Json
$entry = $prebuilt.$cpu
$engine = Join-Path $cache "engine-$($prebuilt.release)-$cpu"
if (-not (Test-Path -LiteralPath (Join-Path $engine "chrome.exe") -PathType Leaf)) {
  $archive = Join-Path $cache "$($prebuilt.release)-$($entry.asset)"
  $url = "https://github.com/ardia-browser/ardia/releases/download/$($prebuilt.release)/$($entry.asset)"
  $hash = if (Test-Path -LiteralPath $archive) { (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant() } else { "" }
  if ($hash -ne $entry.sha256.ToLowerInvariant()) {
    $code = Invoke-Native { curl.exe -L --fail -sS --retry 10 --retry-all-errors --retry-delay 5 --connect-timeout 30 -C - -o $archive $url 2>&1 | Out-Host }
    if ($code -ne 0) { throw "could not download $url" }
  }
  if (Test-Path -LiteralPath $engine) { Remove-Item -LiteralPath $engine -Recurse -Force }
  & (Join-Path $PSScriptRoot "fetch-engine.ps1") -Cpu $cpu -Out $engine -Archive $archive
  Remove-Item -LiteralPath $archive -Force
}
Get-ChildItem -LiteralPath $cache -Directory -Filter "engine-*" | Where-Object { $_.FullName -ne $engine } | Remove-Item -Recurse -Force

$uboDir = ""
$gitBash = Get-Command git -ErrorAction SilentlyContinue | ForEach-Object {
  $root = Split-Path -Parent (Split-Path -Parent $_.Source)
  @((Join-Path $root "bin\bash.exe"), (Join-Path $root "apps\git\current\bin\bash.exe"), (Join-Path $root "..\bin\bash.exe"))
} | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
if ($gitBash) {
  $env:UBO_VENDOR_DIR = (Join-Path $cache "ubo-vendor").Replace('\', '/')
  $env:UBO_LOCKED = "1"
  $env:PYTHONUTF8 = "1"
  $code = Invoke-Native { & $gitBash (Join-Path $repository "crates/ardia-app/resources/ubo.sh") 2>&1 | Out-Host }
  $candidate = Join-Path $cache "ubo-vendor\ubo\ext"
  if ($code -eq 0 -and (Test-Path -LiteralPath (Join-Path $candidate "manifest.json"))) { $uboDir = $candidate }
  else { Write-Warning "uBlock Origin could not be prepared; the build runs without it" }
} else {
  Write-Warning "Git Bash not found; the build runs without uBlock Origin"
}

if (Test-Path -LiteralPath $Out) {
  $launcher = Join-Path $Out "Ardia.exe"
  if (Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $launcher }) { throw "Ardia is running from $Out; quit it first" }
  Remove-Item -LiteralPath $Out -Recurse -Force
}
$assemble = @{
  Engine = $engine
  AppDll = $appDll
  Out = $Out
  LauncherName = "Ardia.exe"
  Build = 1
}
if ($uboDir) { $assemble.UboDir = $uboDir }
if ($TestBuild) { $assemble.TestBuild = $true }
& (Join-Path $PSScriptRoot "assemble-gpui.ps1") @assemble

$size = { param($path) "{0:N1} GB" -f ((Get-ChildItem -LiteralPath $path -Recurse -File -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum / 1GB) }
Write-Output "dev-build: $Out ($(& $size $Out)); Cargo target $targetRoot ($(& $size $targetRoot))"
if ($Run) { Start-Process -FilePath (Join-Path $Out "Ardia.exe") }
