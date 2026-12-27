Write-Result @{
  adapters = Read-Many {
    # Win32_VideoController caps memory at 4 GB, so take the 64-bit registry value.
    $vram = @{}
    $class = 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}'
    Get-ChildItem $class -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -match '^\d{4}$' } | ForEach-Object {
      $p = Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue
      $size = $p.'HardwareInformation.qwMemorySize'
      if ($p.DriverDesc -and $size) { $vram[$p.DriverDesc] = [uint64]$size }
    }
    Get-CimInstance Win32_VideoController | Where-Object { $_.PNPDeviceID -like 'PCI*' -or $_.PNPDeviceID -like 'ACPI*' } | ForEach-Object {
      $bytes = $vram[$_.Name]
      if (-not $bytes -and $_.AdapterRAM -gt 0 -and $_.AdapterRAM -lt 4290772992) { $bytes = [uint64]$_.AdapterRAM }
      [pscustomobject]@{ name = [string]$_.Name; vramBytes = $bytes; driver = [string]$_.DriverVersion; driverDate = Get-Day $_.DriverDate; width = $_.CurrentHorizontalResolution; height = $_.CurrentVerticalResolution; refreshHz = $_.CurrentRefreshRate }
    }
  }
  displays = Read-Many {
    $modes = @{}; $names = @{}; $links = @{}
    try { Get-CimInstance -Namespace root\wmi WmiMonitorListedSupportedSourceModes | ForEach-Object { $modes[$_.InstanceName] = $_.MonitorSourceModes[$_.PreferredMonitorSourceModeIndex] } } catch { }
    try { Get-CimInstance -Namespace root\wmi WmiMonitorConnectionParams | ForEach-Object { $links[$_.InstanceName] = [uint32]$_.VideoOutputTechnology } } catch { }
    try { Get-CimInstance -Namespace root\wmi WmiMonitorID | ForEach-Object {
      $n = -join (@($_.UserFriendlyName) | Where-Object { $_ } | ForEach-Object { [char]$_ })
      if (-not $n) { $n = (-join (@($_.ManufacturerName) | Where-Object { $_ } | ForEach-Object { [char]$_ })) + ' ' + (-join (@($_.ProductCodeID) | Where-Object { $_ } | ForEach-Object { [char]$_ })) }
      $names[$_.InstanceName] = $n
    } } catch { }
    Get-CimInstance -Namespace root\wmi WmiMonitorBasicDisplayParams | ForEach-Object {
      $id = $_.InstanceName
      $w = [double]$_.MaxHorizontalImageSize; $h = [double]$_.MaxVerticalImageSize
      $inches = if ($w -and $h) { [math]::Round([math]::Sqrt($w * $w + $h * $h) / 2.54, 1) } else { $null }
      [pscustomobject]@{
        name = Get-Text $names[$id]
        builtIn = [bool](@(6, 11, 13, 2147483648) -contains $links[$id])
        inches = $inches
        width = $modes[$id].HorizontalActivePixels
        height = $modes[$id].VerticalActivePixels
      }
    }
  }
}
