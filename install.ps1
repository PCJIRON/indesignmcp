<#
.SYNOPSIS
  One-command setup for indesignmcp:
    1. Builds the headless engine (designcraft-cli) from the bundled source
    2. Registers the MCP server in your OpenCode config

.EXAMPLE
  .\install.ps1
  .\install.ps1 -Root "C:\Users\me\Documents"        # sandbox root for the agent
  .\install.ps1 -SkipBuild                            # reuse an existing build
  .\install.ps1 -SkipConfig                           # build only, configure manually
#>
param(
  [string]$Root = (Get-Location).Path,
  [switch]$SkipBuild,
  [switch]$SkipConfig
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path $MyInvocation.MyCommand.Path -Parent
$EngineDir = Join-Path $RepoRoot "designcraft"
$Bin = Join-Path $EngineDir "target\release\designcraft-cli.exe"

Write-Host "== indesignmcp installer ==" -ForegroundColor Cyan

# --- 1. Rust toolchain ---
if (-not $SkipBuild) {
  if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Error ("Rust toolchain (cargo) not found.`n" +
      "Install it first:  https://rustup.rs  (download rustup-init.exe and run it),`n" +
      "then re-run .\install.ps1")
    exit 1
  }
  if (-not (Test-Path $EngineDir)) { Write-Error "Bundled engine source missing: $EngineDir"; exit 1 }

  Write-Host "[1/3] Building designcraft-cli (release) - first run takes 10-30 minutes..." -ForegroundColor Yellow
  Push-Location $EngineDir
  try { cargo build --release -p designcraft-cli }
  finally { Pop-Location }
} else {
  Write-Host "[1/3] Build skipped (-SkipBuild)" -ForegroundColor Yellow
}

if (-not (Test-Path $Bin)) { Write-Error "Build output not found: $Bin"; exit 1 }
Write-Host "[2/3] Engine ready: $Bin" -ForegroundColor Green

# --- 2. MCP config ---
if (-not $SkipConfig) {
  & (Join-Path $RepoRoot "scripts\install-opencode.ps1") -CliPath $Bin -Root $Root
  Write-Host "[3/3] MCP server registered in OpenCode config." -ForegroundColor Green
} else {
  Write-Host "[3/3] Config skipped (-SkipConfig)" -ForegroundColor Yellow
}

Write-Host ""
Write-Host "Done! Next steps:" -ForegroundColor Cyan
Write-Host "  OpenCode : restart OpenCode - the 'indesignmcp' server loads automatically."
Write-Host "  Claude   : claude mcp add indesignmcp -- `"$Bin`" mcp --automation-read-root `"$Root`" --automation-write-root `"$Root`""
Write-Host "  Test     : ask your agent to create a document and call render_page."
