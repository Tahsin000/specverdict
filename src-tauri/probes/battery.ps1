Write-Result @{
  batteries = Read-Many {
    $found = @(Get-CimInstance Win32_Battery)
    if ($found.Count -eq 0) { return }
    $list = @()
    $file = Join-Path $env:TEMP "SpecVerdict-battery-$PID.xml"
    try {
      & "$env:SystemRoot\System32\powercfg.exe" /batteryreport /xml /output $file 2>&1 | Out-Null
      if (Test-Path $file) {
        $xml = New-Object Xml.XmlDocument
        $xml.Load($file)
        $list = @($xml.BatteryReport.Batteries.Battery | Where-Object { $_ } | ForEach-Object {
          [pscustomobject]@{ name = Get-Text $_.Id; manufacturer = Get-Text $_.Manufacturer; chemistry = Get-Text $_.Chemistry; design = [uint64]$_.DesignCapacity; full = [uint64]$_.FullChargeCapacity; cycles = [uint64]$_.CycleCount; unit = 'mWh'; condition = $null }
        })
      }
    } catch { } finally { Remove-Item $file -Force -ErrorAction SilentlyContinue }
    if ($list.Count -eq 0) {
      $full = @(Get-CimInstance -Namespace root\wmi BatteryFullChargedCapacity)
      $static = @(Get-WmiObject -Namespace root\wmi BatteryStaticData)
      for ($i = 0; $i -lt $full.Count; $i++) {
        $list += [pscustomobject]@{ name = Get-Text $static[$i].DeviceName; manufacturer = Get-Text $static[$i].ManufactureName; chemistry = $null; design = [uint64]$static[$i].DesignedCapacity; full = [uint64]$full[$i].FullChargedCapacity; cycles = [uint64]0; unit = 'mWh'; condition = $null }
      }
    }
    if ($list.Count -eq 0) { throw 'Battery present, but Windows returned no capacity data' }
    $list
  }
  charge = Read-One {
    $b = Get-CimInstance Win32_Battery | Select-Object -First 1
    if ($b) { [pscustomobject]@{ percent = [int]$b.EstimatedChargeRemaining; onMains = [bool](@(2, 3, 6, 7, 8, 9) -contains [int]$b.BatteryStatus) } }
  }
}
