Write-Result @{
  faults = Read-Many {
    Get-CimInstance Win32_PnPEntity -Filter 'ConfigManagerErrorCode <> 0' | Where-Object { $_.ConfigManagerErrorCode -ne 45 } | ForEach-Object {
      [pscustomobject]@{ name = $(if ($_.Name) { [string]$_.Name } else { [string]$_.PNPDeviceID }); code = [int]$_.ConfigManagerErrorCode }
    }
  }
  network = Read-Many {
    Get-NetAdapter -Physical | ForEach-Object {
      [pscustomobject]@{ name = [string]$_.InterfaceDescription; kind = $(if ([string]$_.PhysicalMediaType -match '802\.11') { 'Wi-Fi' } elseif ([string]$_.PhysicalMediaType -match 'BlueTooth') { 'Bluetooth' } elseif ([string]$_.PhysicalMediaType -match 'WAN') { 'Mobile broadband' } else { 'Ethernet' }); connected = ([string]$_.Status -eq 'Up'); speed = $(if ([string]$_.Status -eq 'Up') { [string]$_.LinkSpeed } else { $null }) }
    }
  }
  peripherals = Read-Many {
    $kinds = @{ Camera = 'Camera'; Image = 'Camera'; Biometric = 'Fingerprint or face sign-in'; Bluetooth = 'Bluetooth'; MEDIA = 'Audio' }
    Get-CimInstance Win32_PnPEntity -Filter "PNPClass='Camera' OR PNPClass='Image' OR PNPClass='Biometric' OR PNPClass='Bluetooth' OR PNPClass='MEDIA'" |
      # Paired phones and headsets belong to the owner, not to the laptop.
      Where-Object { $_.PNPDeviceID -notmatch '^(BTH|SW\\)' -and ($_.PNPClass -ne 'Bluetooth' -or $_.PNPDeviceID -match '^(USB|PCI|ACPI)') } |
      ForEach-Object { [pscustomobject]@{ kind = $kinds[[string]$_.PNPClass]; name = [string]$_.Name } } | Sort-Object kind, name -Unique
  }
  temperatureC = Read-One -NeedsAdmin {
    $t = Get-CimInstance -Namespace root\wmi MSAcpi_ThermalZoneTemperature | Measure-Object CurrentTemperature -Maximum
    if ($t.Maximum) { [math]::Round($t.Maximum / 10 - 273.15, 1) }
  }
}
