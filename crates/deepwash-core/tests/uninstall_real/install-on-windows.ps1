param([string] $Kind)

$ErrorActionPreference = 'Stop'
$Shared = 'C:\MadeUp'

function Install-Product([string] $Name) {
    $Package = Join-Path $Shared "$Name.msi"
    $Installation = Start-Process msiexec -Wait -PassThru -ArgumentList '/i', "`"$Package`"", '/qn', '/norestart'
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
        Install-Product 'MadeUpDraw'
        Install-Product 'MadeUpNotes'
    }
    'product-of-the-account' { Install-Product 'MadeUpDraw' }
    'uninstaller-of-the-machine' { Register-Uninstaller 'HKEY_LOCAL_MACHINE' '/first KEY' }
    'uninstaller-of-the-account' { Register-Uninstaller 'HKEY_CURRENT_USER' '/first KEY' }
    'uninstaller-that-is-closed' { Register-Uninstaller 'HKEY_CURRENT_USER' '/close' }
    default { throw "nobody knows how to install '$Kind'" }
}
