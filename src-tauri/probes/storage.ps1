$systemDisk = $null
try { $systemDisk = [string](Get-Partition -DriveLetter $env:SystemDrive.Substring(0, 1)).DiskNumber } catch { }
$predicted = @{}
$predictReading = Read-One -NeedsAdmin {
  $list = @(Get-CimInstance -Namespace root\wmi MSStorageDriver_FailurePredictStatus)
  [pscustomobject]@{ checked = $list.Count; failing = @($list | Where-Object { $_.PredictFailure }).Count }
}
Write-Result @{
  smartPrediction = $predictReading
  disks = Read-Many {
    Get-PhysicalDisk | Where-Object { [string]$_.BusType -ne 'USB' } | ForEach-Object {
      $disk = $_
      $wear = Read-One -NeedsAdmin {
        $r = $disk | Get-StorageReliabilityCounter
        $bad = $null
        if ($null -ne $r.ReadErrorsUncorrected -or $null -ne $r.WriteErrorsUncorrected) { $bad = [uint64]$r.ReadErrorsUncorrected + [uint64]$r.WriteErrorsUncorrected }
        [pscustomobject]@{ wearPercent = $r.Wear; hours = $r.PowerOnHours; temperatureC = $(if ($r.Temperature) { $r.Temperature } else { $null }); uncorrectedErrors = $bad }
      }
      [pscustomobject]@{
        name = ([string]$disk.FriendlyName).Trim()
        kind = [string]$disk.MediaType
        bus = [string]$disk.BusType
        bytes = [uint64]$disk.Size
        health = [string]$disk.HealthStatus
        firmware = Get-Text $disk.FirmwareVersion
        system = ([string]$disk.DeviceId -eq $systemDisk)
        reliability = $wear
      }
    }
  }
}
