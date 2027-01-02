param([string] $Kind, [string] $Program, [switch] $IsInside)

$ErrorActionPreference = 'Stop'
$Shared = 'C:\MadeUp'
$Results = Join-Path $Shared 'results'
$Output = Join-Path $Results 'output.txt'
$End = Join-Path $Results 'end.txt'
$Values = Join-Path $Shared 'values.json'
$Administrators = 'S-1-5-32-544'
$Profiles = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList'
$NamesOfTheSystem = 'ALLUSERSPROFILE', 'CommonProgramFiles', 'CommonProgramFiles(x86)', 'CommonProgramW6432',
    'COMPUTERNAME', 'ComSpec', 'NUMBER_OF_PROCESSORS', 'OS', 'PATHEXT', 'PROCESSOR_ARCHITECTURE', 'ProgramData',
    'ProgramFiles', 'ProgramFiles(x86)', 'ProgramW6432', 'PSModulePath', 'PUBLIC', 'SystemDrive', 'SystemRoot', 'windir'
$NamesOfTheTest = 'DEEPWASH_REAL_OWNER_TOOLS', 'DEEPWASH_REAL_REMOVAL', 'DEEPWASH_REAL_REMOVAL_ENDS',
    'DEEPWASH_REAL_REMOVAL_SAYS', 'DEEPWASH_REAL_REMOVAL_STAYS'

if ($IsInside) {
    $Code = 1
    try {
        $Account = [Security.Principal.WindowsIdentity]::GetCurrent()
        foreach ($Name in (Get-ChildItem env:).Name | Where-Object { $_ -notin $NamesOfTheSystem }) {
            [Environment]::SetEnvironmentVariable($Name, $null)
        }
        $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine')
        $OwnFolder = (Get-ItemProperty "$Profiles\$($Account.User.Value)").ProfileImagePath
        $env:USERPROFILE = $OwnFolder
        $env:USERNAME = $Account.Name.Split('\')[-1]
        $env:APPDATA = Join-Path $OwnFolder 'AppData\Roaming'
        $env:LOCALAPPDATA = Join-Path $OwnFolder 'AppData\Local'
        $env:TEMP = Join-Path $env:LOCALAPPDATA 'Temp'
        $env:TMP = $env:TEMP
        New-Item -ItemType Directory -Force $env:TEMP | Out-Null
        foreach ($Value in Get-Content -Raw $Values | ConvertFrom-Json) {
            Set-Item "env:$($Value.Name)" $Value.Value
        }
        if ($Account.Groups.Value -contains $Administrators) {
            throw 'this account is one of the administrators'
        }
        "started as $($Account.Name), in $env:USERPROFILE" >> $Output
        & (Join-Path $Shared 'install-on-windows.ps1') $Kind *>> $Output
        & $Program --nocapture --test-threads=1 *>> $Output
        $Code = $LASTEXITCODE
    } catch {
        "$_ $($_.ScriptStackTrace)" >> $Output
    }
    Set-Content $End $Code
    exit $Code
}

$Name = 'made-up-person'
$Password = "Aa1!$([guid]::NewGuid())$([guid]::NewGuid())"
$Account = ([adsi] "WinNT://$env:COMPUTERNAME,computer").Create('user', $Name)
$Account.SetPassword($Password)
$Account.SetInfo()
net localgroup Users $Name /add | Out-Null
if ($LASTEXITCODE -ne 0) { throw "net ended with $LASTEXITCODE" }
$Policy = 'HKLM:\Software\Policies\Microsoft\Windows\Installer'
New-Item -Force $Policy | Out-Null
New-ItemProperty -Force $Policy -Name DisableMSI -PropertyType DWord -Value 0 | Out-Null

New-Item -ItemType Directory -Force $Results | Out-Null
icacls $Results /grant "${Name}:(OI)(CI)M" | Out-Null
if ($LASTEXITCODE -ne 0) { throw "icacls ended with $LASTEXITCODE" }
Copy-Item $Program (Join-Path $Shared 'uninstall_real.exe')
Copy-Item $MyInvocation.MyCommand.Path $Shared
Get-ChildItem env: | Where-Object Name -In $NamesOfTheTest | Select-Object Name, Value | ConvertTo-Json -AsArray | Set-Content $Values

$Words = @(
    '-NoProfile', '-NonInteractive', '-File', (Join-Path $Shared 'run-as-an-ordinary-account.ps1'),
    '-Kind', $Kind, '-Program', (Join-Path $Shared 'uninstall_real.exe'), '-IsInside'
)
$Secret = ConvertTo-SecureString $Password -AsPlainText -Force
$Person = [pscredential]::new("$env:COMPUTERNAME\$Name", $Secret)
$Shell = Join-Path $PSHOME 'pwsh.exe'
Start-Process $Shell -Credential $Person -LoadUserProfile -WorkingDirectory $Shared -ArgumentList $Words

$Limit = (Get-Date).AddMinutes(10)
while (-not (Test-Path $End) -and (Get-Date) -lt $Limit) { Start-Sleep 1 }
if (Test-Path $Output) { Get-Content $Output }
if (-not (Test-Path $End)) { throw 'the run of the ordinary account did not end' }
Start-Sleep 1
if ((Get-Content $End).Trim() -ne '0') { throw 'the run of the ordinary account failed' }
