# Handover AI - установка одной командой для Windows.
#
# ВАЖНО: файл должен оставаться в кодировке UTF-8 С BOM (EF BB BF).
# Windows PowerShell 5.1 без BOM читает кириллицу как ANSI (cp1251),
# символы тире/кавычек превращаются в мусор и ломают разбор скрипта.
#
# Что делает скрипт:
#   1. проверяет/устанавливает Rust (rustup);
#   2. собирает release-версии handover.exe (CLI) и handover-desktop.exe;
#   3. устанавливает бинарники в %LOCALAPPDATA%\HandoverAI\bin;
#   4. добавляет каталог в пользовательский PATH и уведомляет Explorer;
#   5. создаёт ярлыки «Handover AI» на рабочем столе и в меню «Пуск»;
#   6. проверяет CLI и запускает Desktop (если не указан -NoLaunch).
#
# Запуск (из папки с проектом):
#   powershell -ExecutionPolicy Bypass -File install.ps1
#
# Параметры:
#   -SkipBuild        не собирать проект, использовать готовые бинарники из target\release
#   -Prefix <каталог> каталог установки (по умолчанию %LOCALAPPDATA%\HandoverAI)
#   -NoLaunch         не запускать Desktop после установки

#Requires -Version 5.1
[CmdletBinding()]
param(
    [switch]$SkipBuild,
    [string]$Prefix = "",
    [switch]$NoLaunch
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
    Write-Info "Rust не найден - устанавливаю через rustup (это может занять пару минут)..."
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

# 3. Установка бинарников и иконки
if ([string]::IsNullOrWhiteSpace($Prefix)) {
    $Prefix = Join-Path $env:LOCALAPPDATA "HandoverAI"
}
$binDir = Join-Path $Prefix "bin"
New-Item -ItemType Directory -Force -Path $binDir | Out-Null
$handoverDst = Join-Path $binDir "handover.exe"
$desktopDst = Join-Path $binDir "handover-desktop.exe"
Copy-Item $handoverSrc $handoverDst -Force
Copy-Item $desktopSrc $desktopDst -Force
$iconDst = Join-Path $Prefix "icon.ico"
$iconSrc = Join-Path $ScriptDir "assets\icon.ico"
if (Test-Path $iconSrc) {
    Copy-Item $iconSrc $iconDst -Force
}
if (-not (Test-Path $handoverDst) -or -not (Test-Path $desktopDst)) {
    throw "Не удалось установить бинарники в $binDir."
}
Write-Info "Бинарники установлены в $binDir"

# 4. Пользовательский PATH (+ уведомление Explorer, чтобы новые терминалы сразу видели handover)
$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
if (-not $userPath) { $userPath = "" }
$parts = $userPath.Split(';', [System.StringSplitOptions]::RemoveEmptyEntries)
$pathChanged = $false
if ($parts -notcontains $binDir) {
    $trimmed = $userPath.TrimEnd(';')
    $newPath = if ($trimmed) { "$trimmed;$binDir" } else { $binDir }
    [Environment]::SetEnvironmentVariable("Path", $newPath, "User")
    $pathChanged = $true
    Write-Info "Каталог $binDir добавлен в пользовательский PATH."
}
if (($env:Path -split ';') -notcontains $binDir) {
    $env:Path = "$binDir;$env:Path"
}
if ($pathChanged) {
    try {
        if (-not ("HandoverAi.NativeMethods" -as [type])) {
            Add-Type -Namespace HandoverAi -Name NativeMethods -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll", SetLastError = true, CharSet = System.Runtime.InteropServices.CharSet.Auto)]
public static extern System.IntPtr SendMessageTimeout(System.IntPtr hWnd, uint Msg, System.UIntPtr wParam, string lParam, uint fuFlags, uint uTimeout, out System.UIntPtr lpdwResult);
'@ -ErrorAction Stop
        }
        $broadcastResult = [UIntPtr]::Zero
        [void][HandoverAi.NativeMethods]::SendMessageTimeout([IntPtr]0xffff, 0x001A, [UIntPtr]::Zero, "Environment", 2, 5000, [ref]$broadcastResult)
    } catch {
        Write-Warning "PATH сохранён в реестре; чтобы новые терминалы увидели handover, перезапустите проводник или войдите в систему заново."
    }
}

# 5. Ярлыки: рабочий стол (Windows) и меню «Пуск»
function New-HandoverShortcut([string]$LinkPath) {
    $parent = Split-Path -Parent $LinkPath
    if (-not (Test-Path $parent)) {
        New-Item -ItemType Directory -Force -Path $parent | Out-Null
    }
    $shell = New-Object -ComObject WScript.Shell
    $shortcut = $shell.CreateShortcut($LinkPath)
    $shortcut.TargetPath = $desktopDst
    $shortcut.WorkingDirectory = $binDir
    $shortcut.Description = "Handover AI - проверка готовности проекта к передаче"
    if (Test-Path $iconDst) {
        $shortcut.IconLocation = "$iconDst,0"
    }
    $shortcut.Save()
}

$shortcutTargets = @()
if (-not [string]::IsNullOrWhiteSpace($env:APPDATA)) {
    $startMenuDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
    $shortcutTargets += (Join-Path $startMenuDir "Handover AI.lnk")
}
$desktopDir = [Environment]::GetFolderPath("Desktop")
if (-not [string]::IsNullOrWhiteSpace($desktopDir)) {
    $shortcutTargets += (Join-Path $desktopDir "Handover AI.lnk")
}
$createdShortcuts = @()
foreach ($link in $shortcutTargets) {
    try {
        New-HandoverShortcut $link
        $createdShortcuts += $link
        Write-Info "Ярлык создан: $link"
    } catch {
        Write-Warning "Не удалось создать ярлык ${link}: $($_.Exception.Message)"
    }
}
if ($createdShortcuts.Count -eq 0) {
    Write-Warning "Ярлыки не созданы. Запускайте приложение: $desktopDst"
}

# 6. Проверка CLI и Desktop
$cliVersion = (& $handoverDst --version | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($cliVersion)) {
    throw "CLI $handoverDst не запускается (код выхода $LASTEXITCODE)."
}
Write-Info "Проверка CLI: $cliVersion"
if (-not (Get-Command handover -ErrorAction SilentlyContinue)) {
    Write-Warning "Команда handover пока не видна в этой сессии. Откройте новый терминал (или проверьте PATH)."
}
if ((Get-Item $desktopDst).Length -le 0) {
    throw "Файл Desktop-приложения повреждён: $desktopDst"
}

# 7. Запуск Desktop (если не указан -NoLaunch)
if (-not $NoLaunch) {
    try {
        Write-Info "Запускаю Handover AI..."
        Start-Process -FilePath $desktopDst -WorkingDirectory $binDir
    } catch {
        Write-Warning "Не удалось автоматически запустить Desktop: $($_.Exception.Message)"
    }
}

Write-Host ""
Write-Host "Готово! Handover AI установлен."
Write-Host "  CLI:     $handoverDst"
Write-Host "  Desktop: $desktopDst"
Write-Host ""
Write-Host "На рабочем столе и в меню «Пуск» создан ярлык «Handover AI»."
Write-Host "CLI доступен как handover в новом терминале (при запуске из PowerShell - уже в текущем окне)."
Write-Host ""
Write-Host "AI-провайдера и API-ключ можно выбрать прямо в приложении:"
Write-Host "  «Настройки» -> «AI-провайдер и API-ключ» -> выбрать провайдера ->"
Write-Host "  вставить ключ -> «Сохранить ключ»."
Write-Host "Без ключа приложение работает в детерминированном режиме."
