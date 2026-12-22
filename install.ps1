# Handover AI — установка одной командой для Windows.
#
# Что делает скрипт:
#   1. проверяет/устанавливает Rust (rustup);
#   2. собирает release-версии handover.exe (CLI) и handover-desktop.exe;
#   3. устанавливает бинарники в %LOCALAPPDATA%\HandoverAI\bin;
#   4. добавляет каталог в пользовательский PATH и создаёт ярлык в меню «Пуск».
#
# Запуск (из папки с проектом):
#   powershell -ExecutionPolicy Bypass -File install.ps1
#
# Параметры:
#   -SkipBuild        не собирать проект, использовать готовые бинарники из target\release
#   -Prefix <каталог> каталог установки (по умолчанию %LOCALAPPDATA%\HandoverAI)

#Requires -Version 5.1
[CmdletBinding()]
param(
    [switch]$SkipBuild,
    [string]$Prefix = ""
)

$ErrorActionPreference = "Stop"

function Write-Info([string]$Message) {
    Write-Host "[handover] $Message"
}

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $ScriptDir

# 1. Rust
$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if (-not $cargo) {
    $cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
    if (Test-Path (Join-Path $cargoBin "cargo.exe")) {
        $env:Path = "$cargoBin;$env:Path"
        $cargo = Get-Command cargo -ErrorAction SilentlyContinue
    }
}
if (-not $cargo) {
    Write-Info "Rust не найден — устанавливаю через rustup (это может занять пару минут)..."
    $rustupInit = Join-Path $env:TEMP "rustup-init.exe"
    Invoke-WebRequest -Uri "https://win.rustup.rs/x86_64" -OutFile $rustupInit -UseBasicParsing
    & $rustupInit -y --profile minimal --default-toolchain stable
    if ($LASTEXITCODE -ne 0) {
        throw "Не удалось установить Rust. Установите его вручную с https://rustup.rs и повторите запуск."
    }
    $env:Path = (Join-Path $env:USERPROFILE ".cargo\bin") + ";" + $env:Path
}
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "Не удалось найти cargo. Установите Rust с https://rustup.rs и повторите запуск."
}
Write-Info ("Rust: " + (& cargo --version))

# 2. Сборка
if ($SkipBuild) {
    Write-Info "Сборка пропущена (-SkipBuild)."
} else {
    Write-Info "Собираю release-версии handover и handover-desktop (первая сборка занимает несколько минут)..."
    & cargo build --release --locked -p handover-cli -p handover-desktop
    if ($LASTEXITCODE -ne 0) {
        throw "Сборка завершилась с ошибкой. Проверьте, установлены ли MSVC Build Tools (Desktop development with C++)."
    }
}

$srcDir = Join-Path $ScriptDir "target\release"
$handoverSrc = Join-Path $srcDir "handover.exe"
$desktopSrc = Join-Path $srcDir "handover-desktop.exe"
if (-not (Test-Path $handoverSrc) -or -not (Test-Path $desktopSrc)) {
    throw "Не найдены собранные бинарники в $srcDir. Запустите установку без -SkipBuild."
}

# 3. Установка
if ([string]::IsNullOrWhiteSpace($Prefix)) {
    $Prefix = Join-Path $env:LOCALAPPDATA "HandoverAI"
}
$binDir = Join-Path $Prefix "bin"
New-Item -ItemType Directory -Force -Path $binDir | Out-Null
Copy-Item $handoverSrc (Join-Path $binDir "handover.exe") -Force
Copy-Item $desktopSrc (Join-Path $binDir "handover-desktop.exe") -Force
Write-Info "Бинарники установлены в $binDir"

# 4. Пользовательский PATH
$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
if (-not $userPath) { $userPath = "" }
$parts = $userPath.Split(';', [System.StringSplitOptions]::RemoveEmptyEntries)
if ($parts -notcontains $binDir) {
    $trimmed = $userPath.TrimEnd(';')
    $newPath = if ($trimmed) { "$trimmed;$binDir" } else { $binDir }
    [Environment]::SetEnvironmentVariable("Path", $newPath, "User")
    Write-Info "Каталог $binDir добавлен в пользовательский PATH (в новом терминале)."
}
if (($env:Path -split ';') -notcontains $binDir) {
    $env:Path = "$binDir;$env:Path"
}

# 5. Ярлык в меню «Пуск»
$startMenu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
if (Test-Path $startMenu) {
    try {
        $shell = New-Object -ComObject WScript.Shell
        $shortcut = $shell.CreateShortcut((Join-Path $startMenu "Handover AI.lnk"))
        $shortcut.TargetPath = Join-Path $binDir "handover-desktop.exe"
        $shortcut.WorkingDirectory = $binDir
        $shortcut.Description = "Handover AI — проверка готовности проекта к передаче"
        $shortcut.Save()
        Write-Info "Ярлык «Handover AI» создан в меню «Пуск»."
    } catch {
        Write-Warning "Не удалось создать ярлык в меню «Пуск»: $($_.Exception.Message)"
    }
}

# 6. Проверка
& (Join-Path $binDir "handover.exe") --version

Write-Host ""
Write-Host "Готово! Handover AI установлен."
Write-Host "  CLI:     $(Join-Path $binDir 'handover.exe')"
Write-Host "  Desktop: $(Join-Path $binDir 'handover-desktop.exe')"
Write-Host ""
Write-Host "Запуск Desktop:  handover-desktop (в новом терминале) или ярлык «Handover AI» в меню «Пуск»."
Write-Host "Запуск CLI:      handover --help"
Write-Host ""
Write-Host "API-ключ DeepSeek можно добавить прямо в приложении:"
Write-Host "  «Настройки» -> «DeepSeek API» -> вставить ключ -> «Сохранить ключ»."
Write-Host "Без ключа приложение работает в детерминированном режиме."
