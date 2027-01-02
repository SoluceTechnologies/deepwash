param([string] $Program)

$ErrorActionPreference = 'Stop'
$Work = Join-Path $env:LOCALAPPDATA 'MadeUpRun'
New-Item -ItemType Directory -Force $Work | Out-Null
$Output = Join-Path $Work 'output.txt'
$End = Join-Path $Work 'end.txt'
$Names = 'DEEPWASH_REAL_OWNER_TOOLS', 'DEEPWASH_REAL_REMOVAL', 'DEEPWASH_REAL_REMOVAL_ENDS',
    'DEEPWASH_REAL_REMOVAL_SAYS', 'DEEPWASH_REAL_REMOVAL_STAYS', 'USERPROFILE', 'APPDATA',
    'LOCALAPPDATA', 'TEMP', 'TMP'
$Lines = @('@echo off', 'cd /d C:\')
foreach ($Name in $Names) {
    $Lines += "set `"$Name=$([Environment]::GetEnvironmentVariable($Name))`""
}
$Lines += "whoami /groups | findstr /i `"Mandatory Level`" > `"$Output`""
$Lines += "`"$Program`" --nocapture --test-threads=1 >> `"$Output`" 2>&1"
$Lines += "echo %ERRORLEVEL% > `"$End`""
$Script = Join-Path $Work 'run.cmd'
Set-Content -Encoding ascii $Script $Lines

runas /trustlevel:0x20000 "cmd /c `"$Script`""
$Limit = (Get-Date).AddMinutes(10)
while (-not (Test-Path $End) -and (Get-Date) -lt $Limit) { Start-Sleep 1 }
if (Test-Path $Output) { Get-Content $Output }
if (-not (Test-Path $End)) { throw 'the program without rights did not end' }
if ((Get-Content $End).Trim() -ne '0') { throw 'the program without rights failed' }
