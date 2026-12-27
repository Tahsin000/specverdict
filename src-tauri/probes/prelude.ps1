$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false
$elevated = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)

function Get-Failure($err, [bool]$needsAdmin) {
  if ($needsAdmin -and -not $elevated) { return @{ status = 'unavailable'; reason = 'Needs Administrator' } }
  return @{ status = 'unavailable'; reason = ([string]$err.Exception.Message).Trim() }
}
function Read-One([scriptblock]$Block, [switch]$NeedsAdmin) {
  try {
    $value = @(& $Block)
    if ($value.Count -eq 0 -or $null -eq $value[0]) { return @{ status = 'unavailable'; reason = 'Not reported by this device' } }
    return @{ status = 'ok'; value = $value[0] }
  } catch { return Get-Failure $_ $NeedsAdmin }
}
function Read-Many([scriptblock]$Block, [switch]$NeedsAdmin) {
  try { return @{ status = 'ok'; value = @(& $Block) } } catch { return Get-Failure $_ $NeedsAdmin }
}
# Firmware often ships with unfilled template text. Treat it as missing.
function Get-Text($raw) {
  if ($null -eq $raw) { return $null }
  $text = ([string]$raw).Trim()
  if ($text -eq '' -or $text -match '^(default string|to be filled by o\.?e\.?m\.?|system (serial number|product name|manufacturer|version)|sku|not (specified|applicable|available)|none|n/a|unknown|0+|x+|chassis serial number|base board serial number)$') { return $null }
  return $text
}
function Get-Day($date) { if ($null -eq $date) { return $null }; return ([datetime]$date).ToString('yyyy-MM-dd') }
function Write-Result($data) { ConvertTo-Json -InputObject $data -Depth 6 -Compress }
