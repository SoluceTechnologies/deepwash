param([string] $Kind)

$ErrorActionPreference = 'Stop'
$Here = Split-Path -Parent $MyInvocation.MyCommand.Path
$Work = Join-Path $env:LOCALAPPDATA 'MadeUp'
New-Item -ItemType Directory -Force $Work | Out-Null
foreach ($Disk in 'C:\', 'D:\') {
    if (Test-Path $Disk) {
        New-Item -ItemType File -Force (Join-Path $Disk 'this-machine-may-lose-everything') | Out-Null
    }
}

function Install-Product([string] $Name, [string] $Code, [string] $Scope, [string] $Folder) {
    $Text = Join-Path $Work "$Name.txt"
    Set-Content $Text $Name
    $Object = Join-Path $Work "$Name.wixobj"
    $Package = Join-Path $Work "$Name.msi"
    $Values = @(
        "-dCode=$Code", "-dName=$Name", "-dScope=$Scope", "-dFolder=$Folder", "-dFile=$Text",
        "-dUpgrade={$([guid]::NewGuid())}", "-dComponent={$([guid]::NewGuid())}"
    )
    $Wix = Join-Path $env:WIX 'bin'
    & "$Wix\candle.exe" -nologo -arch x64 @Values -out $Object (Join-Path $Here 'made-up.wxs')
    if ($LASTEXITCODE -ne 0) { throw "candle ended with $LASTEXITCODE" }
    & "$Wix\light.exe" -nologo -sval -out $Package $Object
    if ($LASTEXITCODE -ne 0) { throw "light ended with $LASTEXITCODE" }
    $Installation = Start-Process msiexec -Wait -PassThru -ArgumentList '/i', "`"$Package`"", '/qn', '/norestart'
    if ($Installation.ExitCode -ne 0) { throw "msiexec ended with $($Installation.ExitCode)" }
}

function Register-Uninstaller([string] $Root, [string] $Name, [string] $Arguments) {
    $Program = Join-Path $Work "$Name.exe"
    & rustc --edition 2024 -o $Program (Join-Path $Here 'made_up_uninstaller.rs')
    if ($LASTEXITCODE -ne 0) { throw "rustc ended with $LASTEXITCODE" }
    $Key = "$Root\Software\Microsoft\Windows\CurrentVersion\Uninstall\$Name"
    $Line = "`"$Program`" $($Arguments.Replace('KEY', $Key))"
    reg add $Key /v DisplayName /d $Name /f | Out-Null
    reg add $Key /v DisplayVersion /d 1.0 /f | Out-Null
    New-ItemProperty -Path "Registry::$Key" -Name UninstallString -Value $Line -Force | Out-Null
}

switch ($Kind) {
    'product-of-the-machine' {
        Install-Product 'MadeUpDraw' '{6F1B7B5E-52A0-4B0C-9B55-0A8C6F1D2E01}' 'perMachine' 'ProgramFiles64Folder'
        Install-Product 'MadeUpNotes' '{6F1B7B5E-52A0-4B0C-9B55-0A8C6F1D2E02}' 'perMachine' 'ProgramFiles64Folder'
    }
    'product-of-the-account' {
        Install-Product 'MadeUpDraw' '{6F1B7B5E-52A0-4B0C-9B55-0A8C6F1D2E03}' 'perUser' 'LocalAppDataFolder'
    }
    'uninstaller-of-the-machine' { Register-Uninstaller 'HKEY_LOCAL_MACHINE' 'MadeUpDraw' '/first KEY' }
    'uninstaller-of-the-account' { Register-Uninstaller 'HKEY_CURRENT_USER' 'MadeUpDraw' '/first KEY' }
    'uninstaller-that-is-closed' { Register-Uninstaller 'HKEY_CURRENT_USER' 'MadeUpDraw' '/close' }
    default { throw "nobody knows how to plant '$Kind'" }
}
