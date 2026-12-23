$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent $PSScriptRoot
Set-Location $RootDir

Write-Host "1/3 Compilando Imhotep Studio (release)..."
cargo build --release --bin imhotep

$InstallDir = Join-Path $env:LOCALAPPDATA "Imhotep"
$DataDir = Join-Path $InstallDir "data"
New-Item -ItemType Directory -Force -Path $InstallDir, $DataDir | Out-Null

$ExeDest = Join-Path $InstallDir "imhotep.exe"
Copy-Item (Join-Path $RootDir "target\release\imhotep.exe") $ExeDest -Force

Write-Host "2/3 Criando atalho no Menu Iniciar..."
$StartMenu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
$ShortcutPath = Join-Path $StartMenu "Imhotep Studio.lnk"
$WshShell = New-Object -ComObject WScript.Shell
$Shortcut = $WshShell.CreateShortcut($ShortcutPath)
$Shortcut.TargetPath = $ExeDest
$Shortcut.Arguments = "--data-dir `"$DataDir`""
$Shortcut.WorkingDirectory = $InstallDir
$Shortcut.Description = "Imhotep Studio — Editor de design nativo em Rust"
$Shortcut.Save()

Write-Host "3/3 Concluido! Procure por 'Imhotep Studio' no Menu Iniciar e fixe na barra de tarefas."
