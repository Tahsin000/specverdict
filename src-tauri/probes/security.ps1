Write-Result @{
  tpm = Read-One {
    # Win32_Tpm needs elevation. The device entry carries the version and does not.
    $dev = Get-CimInstance Win32_PnPEntity -Filter "PNPClass='SecurityDevices'" | Where-Object { $_.PNPDeviceID -match 'MSFT0[12]01' -or $_.Name -match 'Trusted Platform Module' } | Select-Object -First 1
    if (-not $dev) { return [pscustomobject]@{ present = $false; version = $null } }
    $version = $null
    if ($dev.PNPDeviceID -match 'MSFT0101' -or $dev.Name -match '2\.0') { $version = '2.0' } elseif ($dev.Name -match '1\.2') { $version = '1.2' }
    [pscustomobject]@{ present = $true; version = $version }
  }
  secureBoot = Read-One {
    $s = Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\SecureBoot\State' -ErrorAction SilentlyContinue
    if ($null -ne $s.UEFISecureBootEnabled) { [bool]$s.UEFISecureBootEnabled }
  }
  activated = Read-One {
    $l = @(Get-CimInstance SoftwareLicensingProduct -Filter "ApplicationID='55c92734-d682-4d71-983e-d6ec3f16059f' AND PartialProductKey IS NOT NULL" -Property LicenseStatus)
    [bool]($l | Where-Object { $_.LicenseStatus -eq 1 })
  }
  encryption = Read-One {
    $code = (New-Object -ComObject Shell.Application).NameSpace($env:SystemDrive).Self.ExtendedProperty('System.Volume.BitLockerProtection')
    $names = @{ 1 = 'On'; 2 = 'Off'; 3 = 'Encrypting'; 4 = 'Decrypting'; 5 = 'Suspended'; 6 = 'Locked' }
    if ($null -ne $code) { $names[[int]$code] }
  }
  ownership = Read-One {
    $signs = @()
    $c = Get-CimInstance Win32_ComputerSystem
    if ($c.PartOfDomain) { $signs += "Joined to company domain $($c.Domain)" }
    $status = & "$env:SystemRoot\System32\dsregcmd.exe" /status 2>$null | Out-String
    if ($status -notmatch 'AzureAdJoined') { throw 'dsregcmd returned no join status' }
    if ($status -match 'AzureAdJoined\s*:\s*YES') {
      $tenant = if ($status -match '(?m)^\s*TenantName\s*:\s*(\S.*?)\s*$') { " ($($Matches[1]))" } else { '' }
      $signs += "Joined to Microsoft Entra ID$tenant"
    }
    # Windows creates Deploy, Cloud and Local Authority entries on every PC. Only real MDM providers count.
    Get-ChildItem 'HKLM:\SOFTWARE\Microsoft\Enrollments' -ErrorAction SilentlyContinue | ForEach-Object {
      $e = Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue
      if ($e.ProviderID -and $e.ProviderID -notmatch '^(Deploy|Cloud|Local) Authority$' -and ($e.UPN -or $e.DiscoveryServiceFullURL)) { $signs += "Enrolled in device management ($($e.ProviderID))" }
    }
    $a = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Provisioning\Diagnostics\Autopilot' -ErrorAction SilentlyContinue
    if ($a.CloudAssignedTenantDomain) { $signs += "Registered for Windows Autopilot by $($a.CloudAssignedTenantDomain)" }
    elseif ($a.CloudAssignedTenantId) { $signs += 'Registered for Windows Autopilot by an organization' }
    [pscustomobject]@{ signs = @($signs | Select-Object -Unique); workAccount = [bool]($status -match 'WorkplaceJoined\s*:\s*YES') }
  }
}
