<#
.SYNOPSIS
Builds Ardios for Windows x64 and, with -Publish, ships it so installed Ardios updates itself.

.DESCRIPTION
The Windows half of scripts/ardios-release.sh. It builds the release app with the fork's update feed,
installer prefix, update key and the Ardios name compiled in, assembles it with the pinned engine and
uBlock Origin, makes the Inno Setup installer, and signs the Windows update feed with the Ed25519 key
whose public half is ARDIOS_WINDOWS_PUBLIC_KEY in ardios.env (and ardios/windows-update.pem).

Without -Lane it ships the version ardios.env records, the latest Ardios release, so every Ardios
release gets its Windows installer. -Lane main or -Lane nightly picks the next version the way
ardios-release.sh does and records it in ardios.env when published.

Nothing leaves this PC without -Publish. With it, the installer goes to the GitHub release
ardios-v<version> on ARDIOS_REPO (made if the Mac half didn't make it), and windows-update-stable.feed
(or -nightly) replaces the one on the ARDIOS_FEED_TAG release that installed Ardios reads.

.PARAMETER Lane
main or nightly to release a new version; leave it out to add Windows to the current release.

.PARAMETER Version
The new version to release with -Lane, when it isn't the next one: x.y.z, or x.y.z-nightly.n.

.PARAMETER Key
The PKCS#8 Ed25519 private key PEM. Default: %APPDATA%\Ardios\windows-update-key.pem.

.PARAMETER Engine
An unpacked pinned engine folder to reuse. Default: fetched into target\ardios-windows.

.PARAMETER UboDir
An unpacked uBlock Origin extension folder to bundle. Default: vendored with Git Bash and ubo.sh.

.PARAMETER Publish
Upload the installer and the update feed.

.PARAMETER AllowDirty
Build uncommitted changes (never with -Publish).
#>
param(
  [ValidateSet("", "main", "nightly")][string]$Lane = "",
  [string]$Version = "",
  [string]$Key = (Join-Path $env:APPDATA "Ardios\windows-update-key.pem"),
  [string]$Engine = "",
  [string]$UboDir = "",
  [switch]$Publish,
  [switch]$AllowDirty
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$windows = Join-Path $root "scripts\windows"

function Invoke-Native([scriptblock]$Command) {
  $previous = $ErrorActionPreference
  $ErrorActionPreference = "Continue"
  try { & $Command | Out-Host; return $LASTEXITCODE } finally { $ErrorActionPreference = $previous }
}

function Get-NativeLines([scriptblock]$Command) {
  $previous = $ErrorActionPreference
  $ErrorActionPreference = "Continue"
  try { @(& $Command 2>$null) } finally { $ErrorActionPreference = $previous }
}

function Say([string]$Message) { Write-Host "==> $Message" }

function Send-ReleaseFiles([string]$Tag, [string]$Repo, [string[]]$Files, [int]$Attempts = 4) {
  for ($attempt = 1; $attempt -le $Attempts; $attempt++) {
    if ((Invoke-Native { & gh release upload $Tag -R $Repo @Files --clobber }) -eq 0) { return $true }
    if ($attempt -lt $Attempts) {
      Write-Host "upload to $Tag failed (try $attempt of $Attempts), trying again in $(15 * $attempt)s"
      Start-Sleep -Seconds (15 * $attempt)
    }
  }
  $false
}

function Read-ArdiosEnv([string]$Path) {
  $values = @{}
  foreach ($line in Get-Content -LiteralPath $Path) {
    if ($line -match '^([A-Z0-9_]+)=(.*)$') { $values[$Matches[1]] = $Matches[2].Trim() }
  }
  $values
}

function Get-NextVersion([string]$Last, [string]$Lane) {
  if ($Last -notmatch '^(\d+)\.(\d+)\.(\d+)(?:-nightly\.(\d+))?$') { throw "ARDIOS_VERSION '$Last' isn't x.y.z or x.y.z-nightly.n" }
  $major = [int]$Matches[1]; $minor = [int]$Matches[2]; $patch = [int]$Matches[3]; $nightly = $Matches[4]
  if ($Lane -eq "main") { if ($nightly) { return "$major.$minor.$patch" } return "$major.$minor.$($patch + 1)" }
  if ($nightly) { return "$major.$minor.$patch-nightly.$([int]$nightly + 1)" }
  "$major.$minor.$($patch + 1)-nightly.1"
}

function Get-FeedBuild([string]$Url) {
  $scratch = [System.IO.Path]::GetTempFileName()
  try {
    $code = Invoke-Native { & curl.exe -fsSL --retry 3 -o $scratch $Url 2>$null }
    if ($code -ne 0) { return 0 }
    $bytes = [System.IO.File]::ReadAllBytes($scratch)
    $skip = "ardia-windows-update 1`n".Length + 64
    if ($bytes.Length -le $skip) { return 0 }
    $manifest = [System.Text.Encoding]::UTF8.GetString($bytes, $skip, $bytes.Length - $skip) | ConvertFrom-Json
    [long]$manifest.build
  } finally { Remove-Item -LiteralPath $scratch -Force -ErrorAction SilentlyContinue }
}

$envFile = Join-Path $root "ardios.env"
$ardios = Read-ArdiosEnv $envFile
foreach ($name in "ARDIOS_VERSION", "ARDIOS_BUILD", "ARDIOS_REPO", "ARDIOS_FEED_TAG", "ARDIOS_WINDOWS_PUBLIC_KEY") {
  if (-not $ardios[$name]) { throw "ardios.env has no $name" }
}
$repo = $ardios.ARDIOS_REPO
$publicKeyHex = $ardios.ARDIOS_WINDOWS_PUBLIC_KEY.ToLowerInvariant()
if ($publicKeyHex -notmatch '^[0-9a-f]{64}$') { throw "ARDIOS_WINDOWS_PUBLIC_KEY isn't 64 hex digits" }
$publicPem = Join-Path $root "ardios\windows-update.pem"

if ($Version -and -not $Lane) { throw "-Version names a new release, so it needs -Lane main or -Lane nightly" }
if ($Lane) {
  if (-not $Version) { $version = Get-NextVersion $ardios.ARDIOS_VERSION $Lane }
  $shape = if ($Lane -eq "main") { '^\d+\.\d+\.\d+$' } else { '^\d+\.\d+\.\d+-nightly\.\d+$' }
  if ($version -notmatch $shape) { throw "$version isn't a $Lane version" }
  if ($version -eq $ardios.ARDIOS_VERSION) { throw "ardios.env already records ${version}: leave out -Lane to add Windows to it" }
  $build = [long]$ardios.ARDIOS_BUILD + 1
} else {
  $version = $ardios.ARDIOS_VERSION
  $build = [long]$ardios.ARDIOS_BUILD
}
$channel = if ($version -like "*-nightly.*") { "nightly" } else { "stable" }
$tag = "ardios-v$version"
$publishedUnder = "https://github.com/$repo/releases/download/"
$feedBase = "$publishedUnder$($ardios.ARDIOS_FEED_TAG)/"
$work = Join-Path $root "target\ardios-windows"
$dist = Join-Path $root "dist\ardios\$version-windows"
$commit = (& git -C $root rev-parse HEAD).Trim()

$dirty = & git -C $root status --porcelain --untracked-files=no
if ($dirty) {
  if ($Publish -or -not $AllowDirty) { $dirty | Out-Host; throw "commit these first: a release builds a commit" }
}
if (-not (Test-Path -LiteralPath $Key -PathType Leaf)) {
  throw "no update key at ${Key}: without the private half of ARDIOS_WINDOWS_PUBLIC_KEY no installed Ardios takes this update"
}
if ($Publish) {
  if ((Invoke-Native { & gh auth token *> $null }) -ne 0) { throw "gh isn't signed in: run gh auth login" }
  & git -C $root fetch -q --prune origin
  if (-not (& git -C $root branch -r --contains $commit)) { throw "push $commit first: the release points at it on GitHub" }
  $python = (Get-Command python -ErrorAction SilentlyContinue).Source
  if (-not $python) { throw "publishing checks the release train with scripts/ardios-release-train.py: install Python 3" }
  $trainScript = Join-Path $root "scripts\ardios-release-train.py"
  $releaseBranch = "$(& $python -I $trainScript branch $version)".Trim()
  $onBranch = "$(& git -C $root symbolic-ref --quiet --short HEAD)".Trim()
  if ($onBranch -ne $releaseBranch) {
    $here = if ($onBranch) { $onBranch } else { "a detached HEAD" }
    throw "Ardios $version ships only from $releaseBranch, and this is $here (.agents/skills/ardios-release-train/SKILL.md)"
  }
  if ("$(& git -C $root rev-parse "origin/$releaseBranch")".Trim() -ne $commit) {
    throw "$releaseBranch here isn't origin's tip: pull or push it first, so the release carries everything merged into it"
  }
  if ($Lane) {
    $mainVersion = (Get-NativeLines { & git -C $root show origin/main:ardios.env } | Where-Object { $_ -match '^ARDIOS_VERSION=' }) -replace '^ARDIOS_VERSION=', ''
    $releaseRefs = Get-NativeLines { & git -C $root for-each-ref --format='%(refname:lstrip=3)' 'refs/remotes/origin/release/ardios-*' }
    $open = @($releaseRefs | & $python -I $trainScript open "$mainVersion".Trim() | Where-Object { $_ })
    if ($open.Count -ne 1 -or $open[0].Trim() -ne $releaseBranch) {
      throw "the open release branch is $($open -join ', '), not ${releaseBranch}: releases go out in version order"
    }
  }
  $listed = Get-NativeLines { & gh release view $tag -R $repo --json assets -q ".assets[].name" }
  if ($listed -match "windows-x64-setup\.exe$") { throw "$tag already has a Windows installer" }
}

Say "Ardios $version for Windows x64 (build $build, $channel) from $commit"
New-Item -ItemType Directory -Force -Path $work | Out-Null
if (Test-Path -LiteralPath $dist) { Remove-Item -LiteralPath $dist -Recurse -Force }
New-Item -ItemType Directory -Force -Path $dist | Out-Null

$env:ARDIA_RELEASE_VERSION = $version
$env:ARDIA_BRAND_NAME = "Ardios"
$env:ARDIA_WINDOWS_UPDATE_FEED = $feedBase
$env:ARDIA_WINDOWS_PUBLISHED_UNDER = $publishedUnder
$env:ARDIA_WINDOWS_UPDATE_KEY = $publicKeyHex
if (-not $env:CARGO_INCREMENTAL) { $env:CARGO_INCREMENTAL = "0" }

Say "The app"
$buildLog = Join-Path $dist "build.log"
$env:CARGO_PROFILE_RELEASE_STRIP = "none"
$code = Invoke-Native { & cmd.exe /d /c "cargo build --locked --release -p ardia-app-host > `"$buildLog`" 2>&1" }
if ($code -ne 0) { Get-Content (Join-Path $dist "build.log") -Tail 25 | Out-Host; throw "the app didn't build ($dist\build.log)" }
$targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root "target" }
$appDll = Join-Path $targetDir "release\ardia_app_host.dll"
if (-not (Test-Path -LiteralPath $appDll -PathType Leaf)) { throw "the build made no $appDll" }
$appPdb = Join-Path $targetDir "release\ardia_app_host.pdb"
if (-not (Test-Path -LiteralPath $appPdb -PathType Leaf)) { throw "the build made no $appPdb" }
$bins = Join-Path $work "bins"
& (Join-Path $windows "update-verify.ps1") -Cpu x64 -Out $bins
$verify = Join-Path $bins "ardia-update-verify.exe"
$verifyPdb = Join-Path $bins "ardia_update_verify.pdb"

if (-not $Engine) {
  $prebuilt = Get-Content -Raw (Join-Path $windows "engine\prebuilt.json") | ConvertFrom-Json
  $Engine = Join-Path $work "engine-$($prebuilt.release)-x64"
  if (-not (Test-Path -LiteralPath (Join-Path $Engine "chrome.dll"))) {
    Say "The engine ($($prebuilt.release))"
    & (Join-Path $windows "fetch-engine.ps1") -Cpu x64 -Out $Engine
  }
}
if (-not $UboDir) {
  $git = (Get-Command git -ErrorAction Stop).Source
  $gitHomes = @((Split-Path -Parent $git), ((& git --exec-path) -replace '/', '\'))
  $bash = $gitHomes | ForEach-Object {
    $gitHome = $_
    @("..\bin\bash.exe", "..\..\bin\bash.exe", "..\usr\bin\bash.exe", "..\..\..\bin\bash.exe") | ForEach-Object { Join-Path $gitHome $_ }
  } | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
  if (-not $bash) { throw "bundling uBlock Origin needs Git Bash next to $git, or pass -UboDir" }
  $env:UBO_VENDOR_DIR = (Join-Path $work "ubo-vendor").Replace('\', '/')
  $env:UBO_LOCKED = "1"
  $code = Invoke-Native { & $bash (Join-Path $root "crates/ardia-app/resources/ubo.sh") 2>&1 | Out-Host }
  $UboDir = Join-Path $work "ubo-vendor\ubo\ext"
  if ($code -ne 0 -or -not (Test-Path -LiteralPath (Join-Path $UboDir "manifest.json"))) { throw "uBlock Origin didn't vendor" }
}

Say "Easel page"
$easel = Join-Path $work "easel"
$code = Invoke-Native { & node (Join-Path $root "scripts/build-easel.mjs") --out $easel 2>&1 | Out-Host }
if ($code -ne 0 -or -not (Test-Path -LiteralPath (Join-Path $easel "manifest.json"))) { throw "the easel page didn't build" }

Say "Assemble"
$app = Join-Path $dist "app"
& (Join-Path $windows "assemble-gpui.ps1") -Engine $Engine -AppDll $appDll -UboDir $UboDir -EaselDir $easel -UpdateVerify $verify -Out $app -Shippable -Version $version -Build $build
Copy-Item -LiteralPath $publicPem -Destination (Join-Path $app "windows-update.pem") -Force

Say "Installer"
$installer = Join-Path $dist "installer"
& (Join-Path $windows "make-installer.ps1") -Source $app -Out $installer -Cpu x64 -Version $version -AppName Ardios -SupportUrl "https://github.com/$repo/issues"
$release = Join-Path $dist "release"
& (Join-Path $windows "release-files.ps1") -Installer $installer -Identity (Join-Path $app "Ardia.build.json") -Cpu x64 -AppDll $appDll -AppPdb $appPdb -VerifierExe $verify -VerifierPdb $verifyPdb -Out $release -AppName Ardios
$setupName = "Ardios-$version-windows-x64-setup.exe"
$setup = Join-Path $release $setupName

Say "Sign the update feed"
$code = Invoke-Native { & node (Join-Path $windows "sign-update.mjs") --release-dir $release --version $version --key $Key --public-key $publicPem --published-under $publishedUnder --tag-prefix "ardios-v" --app-name Ardios --verify-bin $verify }
if ($code -ne 0) { throw "sign-update.mjs failed" }
$feed = Join-Path $release "windows-update.feed"
$feeds = @()
if ($channel -eq "stable") {
  Copy-Item -LiteralPath $feed -Destination (Join-Path $release "windows-update-stable.feed") -Force
  $feeds += Join-Path $release "windows-update-stable.feed"
}
$nightlyBuild = if ($Publish) { Get-FeedBuild "${feedBase}windows-update-nightly.feed" } else { 0 }
if ($channel -eq "nightly" -or $nightlyBuild -lt $build) {
  Copy-Item -LiteralPath $feed -Destination (Join-Path $release "windows-update-nightly.feed") -Force
  $feeds += Join-Path $release "windows-update-nightly.feed"
}

$sha = (Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash.ToLowerInvariant()
$size = [Math]::Round((Get-Item -LiteralPath $setup).Length / 1MB)
if (-not $Publish) {
  Say "Built $setup ($size MB) and $($feeds -join ', '). Nothing was published: run again with -Publish to release it."
  exit 0
}

Say "Publish $setupName to $tag on $repo"
if ((Invoke-Native { & gh release view $tag -R $repo *> $null }) -ne 0) {
  $notes = Join-Path $dist "notes.md"
  "Ardios $version ($channel)." | Out-File -Encoding utf8 $notes
  $create = @("release", "create", $tag, "-R", $repo, "--target", $commit, "--title", "Ardios $version", "--notes-file", $notes)
  if ($channel -eq "nightly") { $create += "--prerelease" } else { $create += "--latest=false" }
  if ((Invoke-Native { & gh @create }) -ne 0) { throw "couldn't make $tag" }
}
if (-not (Send-ReleaseFiles $tag $repo @($setup, "$setup.sha256"))) { throw "couldn't upload $setupName" }
$body = (Get-NativeLines { & gh release view $tag -R $repo --json body -q .body }) -join "`n"
if ($body -notmatch "## Windows") {
  $notes = Join-Path $dist "notes-with-windows.md"
  @(
    $body.TrimEnd(),
    "",
    "## Windows",
    "Download ``$setupName`` and run it. Ardios installs for your user only, no administrator needed. Windows SmartScreen may warn once because Ardios isn't signed by Microsoft yet: choose More info, then Run anyway.",
    "",
    "After that, Ardios updates itself on Windows too: Settings > General > Updates.",
    "",
    "SHA-256 of the installer: ``$sha``"
  ) -join "`n" | Out-File -Encoding utf8 $notes
  if ((Invoke-Native { & gh release edit $tag -R $repo --notes-file $notes }) -ne 0) { throw "couldn't add the Windows notes to $tag" }
}
if ((Invoke-Native { & gh release view $ardios.ARDIOS_FEED_TAG -R $repo *> $null }) -ne 0) {
  throw "$($ardios.ARDIOS_FEED_TAG) doesn't exist on ${repo}: publish the Mac half once first"
}
if (-not (Send-ReleaseFiles $ardios.ARDIOS_FEED_TAG $repo $feeds)) { throw "couldn't upload the update feed" }

if ($Lane) {
  Say "Record $version in ardios.env"
  $text = [System.IO.File]::ReadAllText($envFile)
  $text = $text -replace '(?m)^ARDIOS_VERSION=.*$', "ARDIOS_VERSION=$version" -replace '(?m)^ARDIOS_BUILD=.*$', "ARDIOS_BUILD=$build"
  [System.IO.File]::WriteAllText($envFile, $text)
  & git -C $root add $envFile
  & git -C $root commit -q -m "chore(ardios): release $version (build $build)"
  if ((Invoke-Native { & git -C $root push -q origin HEAD }) -ne 0) { throw "couldn't push ardios.env" }
}
Say "Released Ardios $version for Windows: https://github.com/$repo/releases/tag/$tag"
