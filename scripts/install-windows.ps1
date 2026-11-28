# Builds the NSIS installer, installs it silently into %LOCALAPPDATA%\Programs\roster, then starts it.
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"

npm run tauri build
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# The login item and the Claude status line point at this path, so keep it fixed.
$dir = Join-Path $env:LOCALAPPDATA 'Programs\roster'
$exe = Join-Path $dir 'roster.exe'
$setup = Get-ChildItem 'src-tauri\target\release\bundle\nsis\*-setup.exe' | Sort-Object LastWriteTime | Select-Object -Last 1

Get-Process roster -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } | ForEach-Object {
  Stop-Process -Id $_.Id -Force
  $_.WaitForExit(10000) | Out-Null
}

# NSIS reads /D= raw to the end of the command line, so it must come last and stay unquoted.
$p = Start-Process -FilePath $setup.FullName -ArgumentList "/S /D=$dir" -Wait -PassThru
if ($p.ExitCode -ne 0) { throw "설치 프로그램이 실패했습니다: $($p.ExitCode)" }

Start-Process -FilePath $exe -ArgumentList '--hidden'
Write-Output "설치했습니다: $exe"
