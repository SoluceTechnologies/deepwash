param([string] $Kind)

$ErrorActionPreference = 'Stop'
$Here = Split-Path -Parent $MyInvocation.MyCommand.Path
$Shared = 'C:\MadeUp'
New-Item -ItemType Directory -Force $Shared | Out-Null
foreach ($Disk in 'C:\', 'D:\') {
    if (Test-Path $Disk) {
        New-Item -ItemType File -Force (Join-Path $Disk 'this-machine-may-lose-everything') | Out-Null
    }
}

function Build-Product([string] $Name, [string] $Code, [string] $Scope, [string] $Folder) {
    $Text = Join-Path $Shared "$Name.txt"
    Set-Content $Text $Name
    $Object = Join-Path $Shared "$Name.wixobj"
    $Values = @(
        "-dCode=$Code", "-dName=$Name", "-dScope=$Scope", "-dFolder=$Folder", "-dFile=$Text",
        "-dUpgrade={$([guid]::NewGuid())}", "-dComponent={$([guid]::NewGuid())}"
    )
    $Wix = Join-Path $env:WIX 'bin'
    & "$Wix\candle.exe" -nologo -arch x64 @Values -out $Object (Join-Path $Here 'made-up.wxs')
    if ($LASTEXITCODE -ne 0) { throw "candle ended with $LASTEXITCODE" }
    & "$Wix\light.exe" -nologo -sval -out (Join-Path $Shared "$Name.msi") $Object
    if ($LASTEXITCODE -ne 0) { throw "light ended with $LASTEXITCODE" }
}

function Build-Uninstaller {
    & rustc --edition 2024 -o (Join-Path $Shared 'MadeUpDraw.exe') (Join-Path $Here 'made_up_uninstaller.rs')
    if ($LASTEXITCODE -ne 0) { throw "rustc ended with $LASTEXITCODE" }
}

switch ($Kind) {
    'product-of-the-machine' {
        Build-Product 'MadeUpDraw' '{6F1B7B5E-52A0-4B0C-9B55-0A8C6F1D2E01}' 'perMachine' 'ProgramFiles64Folder'
        Build-Product 'MadeUpNotes' '{6F1B7B5E-52A0-4B0C-9B55-0A8C6F1D2E02}' 'perMachine' 'ProgramFiles64Folder'
    }
    'product-of-the-account' {
        Build-Product 'MadeUpDraw' '{6F1B7B5E-52A0-4B0C-9B55-0A8C6F1D2E03}' 'perUser' 'LocalAppDataFolder'
    }
    default { Build-Uninstaller }
}
Copy-Item (Join-Path $Here 'install-on-windows.ps1') $Shared
