Write-Result @{
  computer = Read-One {
    $c = Get-CimInstance Win32_ComputerSystem
    $p = Get-CimInstance Win32_ComputerSystemProduct
    # Lenovo stores the friendly name in the product version field.
    $model = Get-Text $c.Model
    $family = Get-Text $p.Version
    if ($c.Manufacturer -match 'lenovo' -and $family) { $model = "$family ($model)" }
    [pscustomobject]@{ manufacturer = Get-Text $c.Manufacturer; model = $model; sku = Get-Text $c.SystemSKUNumber }
  }
  bios = Read-One {
    $b = Get-CimInstance Win32_BIOS
    [pscustomobject]@{ serial = Get-Text $b.SerialNumber; vendor = Get-Text $b.Manufacturer; version = Get-Text $b.SMBIOSBIOSVersion; released = Get-Day $b.ReleaseDate }
  }
  board = Read-One {
    $b = Get-CimInstance Win32_BaseBoard | Select-Object -First 1
    [pscustomobject]@{ manufacturer = Get-Text $b.Manufacturer; product = Get-Text $b.Product; serial = Get-Text $b.SerialNumber }
  }
  chassis = Read-One {
    $portable = 8, 9, 10, 11, 14, 30, 31, 32
    $types = @(Get-CimInstance Win32_SystemEnclosure | ForEach-Object { $_.ChassisTypes } | ForEach-Object { [int]$_ })
    if ($types.Count -eq 0) { return }
    [pscustomobject]@{ portable = [bool]($types | Where-Object { $portable -contains $_ }); types = @($types) }
  }
  os = Read-One {
    $o = Get-CimInstance Win32_OperatingSystem
    $r = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
    [pscustomobject]@{ name = ([string]$o.Caption).Trim(); version = [string]$r.DisplayVersion; build = "$($o.BuildNumber).$($r.UBR)"; architecture = [string]$o.OSArchitecture; installed = Get-Day $o.InstallDate }
  }
  cpu = Read-One {
    $c = Get-CimInstance Win32_Processor | Select-Object -First 1
    [pscustomobject]@{ name = (([string]$c.Name) -replace '\s+', ' ').Trim(); cores = [int]$c.NumberOfCores; threads = [int]$c.NumberOfLogicalProcessors; maxMhz = [int]$c.MaxClockSpeed; l3Kb = [int]$c.L3CacheSize; virtualization = [bool]$c.VirtualizationFirmwareEnabled }
  }
  memory = Read-Many {
    $kinds = @{ 20 = 'DDR'; 21 = 'DDR2'; 24 = 'DDR3'; 26 = 'DDR4'; 27 = 'LPDDR'; 28 = 'LPDDR2'; 29 = 'LPDDR3'; 30 = 'LPDDR4'; 34 = 'DDR5'; 35 = 'LPDDR5' }
    Get-CimInstance Win32_PhysicalMemory | ForEach-Object {
      [pscustomobject]@{ slot = Get-Text $_.DeviceLocator; bytes = [uint64]$_.Capacity; kind = $kinds[[int]$_.SMBIOSMemoryType]; ratedMhz = [int]$_.Speed; runningMhz = [int]$_.ConfiguredClockSpeed; manufacturer = Get-Text $_.Manufacturer; part = Get-Text $_.PartNumber }
    }
  }
  memorySlots = Read-One {
    $n = (Get-CimInstance Win32_PhysicalMemoryArray | Where-Object { $_.Use -eq 3 } | Measure-Object MemoryDevices -Sum).Sum
    if ($n) { [int]$n }
  }
}
