<#
.SYNOPSIS
    Atomic change validation, cross-compilation, Graphify sync, Git push, and router deploy pipeline for Mihomo-controller.
    Compatible with Windows PowerShell 5.1+.
#>
[CmdletBinding()]
param(
    [switch]$CheckOnly,
    [switch]$SkipFrontend,
    [switch]$BuildRelease,
    [string]$Message = "",
    [switch]$Push,
    [string]$RouterHost = "",
    [int]$RouterPort = 222
)

$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
$GraphifyExe = Join-Path $env:USERPROFILE ".gemini\config\plugins\graphify\.venv\Scripts\graphify.exe"
$ReleaseBin = Join-Path $RepoRoot "target\aarch64-unknown-linux-musl\release\mihomo-controller"
$DistBin = Join-Path $RepoRoot "dist\mihomo-controller-aarch64"

function Step-Log([string]$Text) {
    Write-Host "==> $Text" -ForegroundColor Cyan
}

function Fail-Gate([string]$Text) {
    Write-Host "ERROR: $Text" -ForegroundColor Red
    exit 1
}

function Ensure-ToolPath {
    $extraDirs = @()
    $cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
    if (Test-Path $cargoBin) { $extraDirs += $cargoBin }
    if (Test-Path "F:\") { $extraDirs += "F:\" }

    $zigPkgRoot = Join-Path $env:LOCALAPPDATA "Microsoft\WinGet\Packages"
    if (Test-Path $zigPkgRoot) {
        $zigExe = Get-ChildItem -Path $zigPkgRoot -Filter "zig.exe" -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($zigExe) { $extraDirs += $zigExe.DirectoryName }
    }

    foreach ($dir in $extraDirs) {
        if ($env:PATH -notlike "*$dir*") {
            $env:PATH = "$dir;$env:PATH"
        }
    }
}

function Assert-Command([string]$Name) {
    if (-not (Get-Command $Name -ErrorAction SilentlyContinue)) {
        Fail-Gate "Required tool '$Name' was not found in PATH."
    }
}

function Test-ElfAarch64([string]$Path) {
    if (-not (Test-Path $Path)) { return $false }
    $bytes = [System.IO.File]::ReadAllBytes($Path)
    if ($bytes.Length -lt 20) { return $false }
    # ELF magic: 7F 45 4C 46, e_machine (LE at offset 18..19): B7 00 (EM_AARCH64)
    return ($bytes[0] -eq 0x7F -and $bytes[1] -eq 0x45 -and $bytes[2] -eq 0x4C -and $bytes[3] -eq 0x46 -and $bytes[18] -eq 0xB7 -and $bytes[19] -eq 0x00)
}

Push-Location $RepoRoot
try {
    # ------------------------------------------------------------------
    # Gate 1: Scope & Tool Preflight
    # ------------------------------------------------------------------
    Step-Log "Gate 1/7: Scope and environment preflight"
    if (-not (Test-Path (Join-Path $RepoRoot ".git")) -or -not (Test-Path (Join-Path $RepoRoot "Cargo.toml"))) {
        Fail-Gate "Script must reside inside the Mihomo-controller git repository root."
    }
    if (-not $CheckOnly -and [string]::IsNullOrWhiteSpace($Message) -and -not $RouterHost) {
        Fail-Gate "Provide -Message '...' to commit, or use -CheckOnly."
    }

    Ensure-ToolPath
    Assert-Command "git"
    Assert-Command "cargo"
    Assert-Command "rustc"

    # ------------------------------------------------------------------
    # Gate 2: Shell Script Line-Ending Hygiene (LF only for BusyBox ash)
    # ------------------------------------------------------------------
    Step-Log "Gate 2/7: Verifying .sh scripts use LF line endings"
    $shFiles = Get-ChildItem -Path $RepoRoot -Filter "*.sh" -Recurse -File | Where-Object {
        $_.FullName -notmatch "\\(target|node_modules|\.git)\\"
    }
    foreach ($sh in $shFiles) {
        $raw = [System.IO.File]::ReadAllBytes($sh.FullName)
        if ($raw -contains 0x0D) {
            Fail-Gate "Shell script contains CR (CRLF) bytes: $($sh.FullName). Convert to LF first."
        }
    }

    # Detect changed scopes
    $frontendChanges = git status --porcelain -- frontend/
    $backendOrBuildChanges = git status --porcelain -- src/ frontend/ Cargo.toml Cargo.lock
    $frontendDistMissing = -not (Test-Path (Join-Path $RepoRoot "frontend\dist\index.html"))

    # ------------------------------------------------------------------
    # Gate 3: Frontend Build (when changed or dist missing)
    # ------------------------------------------------------------------
    if (-not $SkipFrontend -and ($frontendChanges -or $frontendDistMissing)) {
        Step-Log "Gate 3/7: Building React frontend (frontend/dist)"
        Assert-Command "npm"
        Push-Location (Join-Path $RepoRoot "frontend")
        try {
            & npm run build
            if ($LASTEXITCODE -ne 0) { Fail-Gate "Frontend build failed (exit $LASTEXITCODE)." }
        } finally {
            Pop-Location
        }
    } else {
        Step-Log "Gate 3/7: Frontend build skipped (no frontend changes or -SkipFrontend)"
    }

    # ------------------------------------------------------------------
    # Gate 4: Rust Unit Tests
    # ------------------------------------------------------------------
    Step-Log "Gate 4/7: Running cargo test"
    & cargo test
    if ($LASTEXITCODE -ne 0) { Fail-Gate "cargo test failed (exit $LASTEXITCODE)." }

    # ------------------------------------------------------------------
    # Gate 5: Cross-Compile Static aarch64 Binary & Atomic Dist Stage
    # ------------------------------------------------------------------
    $needReleaseBuild = $BuildRelease -or ((-not $CheckOnly) -and [bool]$backendOrBuildChanges)
    if ($needReleaseBuild) {
        Step-Log "Gate 5/7: Cross-compiling static aarch64 release binary via cargo-zigbuild"
        Assert-Command "cargo-zigbuild"
        Assert-Command "zig"

        & cargo zigbuild --release --target aarch64-unknown-linux-musl
        if ($LASTEXITCODE -ne 0) { Fail-Gate "cargo zigbuild failed (exit $LASTEXITCODE)." }

        if (-not (Test-ElfAarch64 $ReleaseBin)) {
            Fail-Gate "Built binary '$ReleaseBin' failed ELF/EM_AARCH64 verification."
        }

        $distDir = Split-Path -Parent $DistBin
        if (-not (Test-Path $distDir)) { New-Item -ItemType Directory -Force -Path $distDir | Out-Null }
        $tmpDist = "$DistBin.tmp"
        Copy-Item -Force $ReleaseBin $tmpDist
        Move-Item -Force $tmpDist $DistBin

        if (-not (Test-ElfAarch64 $DistBin)) {
            Fail-Gate "Staged dist binary '$DistBin' failed ELF/EM_AARCH64 verification."
        }
        $sizeBytes = (Get-Item $DistBin).Length
        Write-Host "    Verified aarch64 ELF binary ($sizeBytes bytes) -> dist/mihomo-controller-aarch64" -ForegroundColor Green
    } else {
        Step-Log "Gate 5/7: Release cross-compile skipped (no src/frontend changes; pass -BuildRelease to force)"
    }

    # ------------------------------------------------------------------
    # Gate 6: Graphify Knowledge Graph Update
    # ------------------------------------------------------------------
    $graphJsonPath = Join-Path $RepoRoot "graphify-out\graph.json"
    if ((Test-Path $GraphifyExe) -and (Test-Path $graphJsonPath)) {
        Step-Log "Gate 6/7: Updating Graphify knowledge graph"
        # SMB shares mark dotfiles Hidden+System, causing PermissionError on open('w')
        $rootMarker = Join-Path $RepoRoot "graphify-out\.graphify_root"
        Remove-Item -Force -ErrorAction SilentlyContinue $rootMarker
        & $GraphifyExe update .
        $graphifyExit = $LASTEXITCODE
        Remove-Item -Force -ErrorAction SilentlyContinue $rootMarker
        if ($graphifyExit -ne 0) {
            Fail-Gate "Graphify update failed (exit $graphifyExit)."
        }
    } else {
        Step-Log "Gate 6/7: Graphify update skipped (graphify-out/graph.json or graphify.exe not present)"
    }

    if ($CheckOnly) {
        Step-Log "CheckOnly complete. All gates passed."
        exit 0
    }

    # ------------------------------------------------------------------
    # Gate 7: Atomic Git Commit, Push, and Optional Router Deploy
    # ------------------------------------------------------------------
    if (-not [string]::IsNullOrWhiteSpace($Message)) {
        Step-Log "Gate 7/7: Staging, committing, and pushing changes"
        & git add -A
        if ($LASTEXITCODE -ne 0) { Fail-Gate "git add failed." }

        & git diff --cached --quiet
        if ($LASTEXITCODE -eq 0) {
            Write-Host "    Nothing staged to commit; working tree is clean." -ForegroundColor Yellow
        } else {
            & git commit -m $Message
            if ($LASTEXITCODE -ne 0) { Fail-Gate "git commit failed (check pre-commit hook output)." }
        }

        if ($Push) {
            & git push origin main
            if ($LASTEXITCODE -ne 0) { Fail-Gate "git push origin main failed." }
            Write-Host "    Pushed to origin/main." -ForegroundColor Green
        }
    } else {
        Step-Log "Gate 7/7: Git commit skipped (no -Message)"
    }

    if (-not [string]::IsNullOrWhiteSpace($RouterHost)) {
        Step-Log "Deploying atomically to router $RouterHost (port $RouterPort)"
        Assert-Command "scp"
        Assert-Command "ssh"
        if (-not (Test-ElfAarch64 $DistBin)) {
            Fail-Gate "Refusing deploy: '$DistBin' is missing or invalid ELF AArch64."
        }

        & scp -P $RouterPort $DistBin "${RouterHost}:/opt/root/mihomo-controller/mihomo-controller.new"
        if ($LASTEXITCODE -ne 0) { Fail-Gate "scp upload failed." }

        $remoteScript = @'
set -e
BIN=/opt/root/mihomo-controller/mihomo-controller
NEW=/opt/root/mihomo-controller/mihomo-controller.new
PREV=/opt/root/mihomo-controller/mihomo-controller.prev
INIT=/opt/etc/init.d/S99mihomo-controller

chmod +x "$NEW"
"$INIT" stop >/dev/null 2>&1 || true
if [ -f "$BIN" ]; then cp -f "$BIN" "$PREV"; fi
mv -f "$NEW" "$BIN"
"$INIT" start

ok=0
for i in 1 2 3 4 5; do
  if curl -fsS http://127.0.0.1:4000/api/version >/dev/null 2>&1; then
    ok=1
    break
  fi
  sleep 1
done

if [ "$ok" -ne 1 ]; then
  echo "Health check failed! Rolling back to previous binary..."
  "$INIT" stop >/dev/null 2>&1 || true
  if [ -f "$PREV" ]; then mv -f "$PREV" "$BIN"; fi
  "$INIT" start >/dev/null 2>&1 || true
  exit 1
fi
echo "Router deploy healthy!"
'@ -replace "`r`n", "`n"

        & ssh -p $RouterPort $RouterHost $remoteScript
        if ($LASTEXITCODE -ne 0) { Fail-Gate "Router deploy failed or rolled back." }
    }

    Step-Log "Pipeline completed successfully."
    exit 0
} finally {
    Pop-Location
}
