<#
.SYNOPSIS
  Adds (or updates) the indesignmcp MCP server entry in the OpenCode config.

.EXAMPLE
  .\install-opencode.ps1 -CliPath "C:\tools\designcraft\target\release\designcraft-cli.exe" -Root "C:\Users\me\Documents"
#>
param(
  [Parameter(Mandatory = $true)]
  [string]$CliPath,

  [string]$Root = (Get-Location).Path,

  [string]$ConfigPath = (Join-Path $env:USERPROFILE ".config\opencode\opencode.json")
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $CliPath)) { throw "designcraft-cli not found at: $CliPath" }

# Ensure the config exists with the skeleton we can merge into.
if (-not (Test-Path $ConfigPath)) {
  New-Item -ItemType Directory -Force -Path (Split-Path $ConfigPath) | Out-Null
  [IO.File]::WriteAllText($ConfigPath, "{`n  `"mcp`": { `"servers`": {} }`n}", [Text.UTF8Encoding]::new($false))
}

$raw = Get-Content $ConfigPath -Raw
if ([string]::IsNullOrWhiteSpace($raw)) { $raw = "{}" }
$cfg = $raw | ConvertFrom-Json

if (-not $cfg.mcp) { $cfg | Add-Member -NotePropertyName mcp -NotePropertyValue ([pscustomobject]@{ servers = [pscustomobject]@{} }) }
if (-not $cfg.mcp.servers) { $cfg.mcp | Add-Member -NotePropertyName servers -NotePropertyValue ([pscustomobject]@{}) }

$entry = [pscustomobject]@{
  type    = "local"
  command = @($CliPath, "mcp", "--automation-read-root", $Root, "--automation-write-root", $Root)
  cwd     = (Split-Path $CliPath -Parent)
  enabled = $true
}

$props = $cfg.mcp.servers.PSObject.Properties
if ($props.Name -contains "indesignmcp") {
  $cfg.mcp.servers.indesignmcp = $entry
  Write-Host "Updated existing 'indesignmcp' entry in $ConfigPath"
} else {
  $cfg.mcp.servers | Add-Member -NotePropertyName indesignmcp -NotePropertyValue $entry
  Write-Host "Added 'indesignmcp' entry to $ConfigPath"
}

$json = $cfg | ConvertTo-Json -Depth 32
[IO.File]::WriteAllText($ConfigPath, $json + "`n", [Text.UTF8Encoding]::new($false))
Write-Host "Done. Restart OpenCode to load the server."
