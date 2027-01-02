param([string] $Kind)

$ErrorActionPreference = 'Stop'
$Shared = 'C:\MadeUp'

function Show-WhereItIsRegistered([string] $Code) {
    $Uninstall = 'Software\Microsoft\Windows\CurrentVersion\Uninstall'
    $Places = "HKEY_CURRENT_USER\$Uninstall", "HKEY_LOCAL_MACHINE\$Uninstall",
        'HKEY_LOCAL_MACHINE\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall'
    foreach ($Place in $Places) {
        "registered in ${Place}: $(Test-Path "Registry::$Place\$Code")"
    }
}

function Install-Product([string] $Name, [string] $Code, [string[]] $Scope) {
    $Package = Join-Path $Shared "$Name.msi"
    $Log = Join-Path $env:TEMP "$Name.log"
    $Words = @('/i', "`"$Package`"", '/qn', '/norestart', '/l*v', "`"$Log`"") + $Scope
    $Installation = Start-Process msiexec -Wait -PassThru -ArgumentList $Words
    "msiexec installed $Name and ended with code $($Installation.ExitCode). The end of its log:"
    if (Test-Path $Log) { Get-Content $Log -Tail 60 } else { 'there is no log' }
    Show-WhereItIsRegistered $Code
    if ($Installation.ExitCode -ne 0) { throw "msiexec ended with $($Installation.ExitCode)" }
}

function Register-Uninstaller([string] $Root, [string] $Arguments) {
    $Name = 'MadeUpDraw'
    $Folder = Join-Path $env:LOCALAPPDATA $Name
    New-Item -ItemType Directory -Force $Folder | Out-Null
    $Program = Join-Path $Folder "$Name.exe"
    Copy-Item (Join-Path $Shared "$Name.exe") $Program
    $Key = "$Root\Software\Microsoft\Windows\CurrentVersion\Uninstall\$Name"
    $Line = "`"$Program`" $($Arguments.Replace('KEY', $Key))"
    New-Item -Path "Registry::$Key" -Force | Out-Null
    foreach ($Value in @{ DisplayName = $Name; DisplayVersion = '1.0'; UninstallString = $Line }.GetEnumerator()) {
        New-ItemProperty -Path "Registry::$Key" -Name $Value.Key -Value $Value.Value -Force | Out-Null
    }
}

switch ($Kind) {
    'product-of-the-machine' {
        Install-Product 'MadeUpDraw' '{6F1B7B5E-52A0-4B0C-9B55-0A8C6F1D2E01}' @()
        Install-Product 'MadeUpNotes' '{6F1B7B5E-52A0-4B0C-9B55-0A8C6F1D2E02}' @()
    }
    'product-of-the-account' {
        Install-Product 'MadeUpDraw' '{6F1B7B5E-52A0-4B0C-9B55-0A8C6F1D2E03}' 'ALLUSERS=2', 'MSIINSTALLPERUSER=1'
    }
    'uninstaller-of-the-machine' { Register-Uninstaller 'HKEY_LOCAL_MACHINE' '/first KEY' }
    'uninstaller-of-the-account' { Register-Uninstaller 'HKEY_CURRENT_USER' '/first KEY' }
    'uninstaller-that-is-closed' { Register-Uninstaller 'HKEY_CURRENT_USER' '/close' }
    default { throw "nobody knows how to install '$Kind'" }
}
