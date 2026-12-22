#!/usr/bin/env bash
# Handover AI — установка одной командой для Linux и macOS.
#
# Что делает скрипт:
#   1. проверяет/устанавливает Rust (rustup) и системные зависимости (Linux);
#   2. собирает release-версии handover (CLI) и handover-desktop;
#   3. устанавливает бинарники в ~/.local/bin (или --prefix);
#   4. на Linux создаёт ярлык «Handover AI» в меню приложений.
#
# Использование:
#   ./install.sh [--no-deps] [--skip-build] [--prefix DIR] [--no-launch]

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

INSTALL_DEPS=1
SKIP_BUILD=0
LAUNCH_MODE="auto"
PREFIX="${PREFIX:-$HOME/.local}"

usage() {
  cat <<'EOF'
Использование: ./install.sh [опции]

Опции:
  --no-deps      не устанавливать системные зависимости (Linux)
  --skip-build   не собирать проект, использовать готовые бинарники из target/release
  --prefix DIR   каталог установки (по умолчанию ~/.local; бинарники попадут в DIR/bin)
  --no-launch    не запускать Desktop после установки
  --launch       запустить Desktop после установки (по умолчанию запускается,
                 если обнаружено графическое окружение)
  -h, --help     показать эту справку
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --no-deps) INSTALL_DEPS=0 ;;
    --skip-build) SKIP_BUILD=1 ;;
    --launch) LAUNCH_MODE="always" ;;
    --no-launch) LAUNCH_MODE="never" ;;
    --prefix)
      [ $# -ge 2 ] || {
        echo "Ошибка: --prefix требует путь" >&2
        exit 2
      }
      PREFIX="$2"
      shift
      ;;
    --prefix=*) PREFIX="${1#--prefix=}" ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      echo "Неизвестная опция: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
  shift
done

log() { printf '[handover] %s\n' "$*"; }
warn() { printf '[handover] Внимание: %s\n' "$*" >&2; }
die() {
  printf '[handover] Ошибка: %s\n' "$*" >&2
  exit 1
}

OS="$(uname -s)"
case "$OS" in
  Linux) ;;
  Darwin) ;;
  *) die "Поддерживаются Linux и macOS. Для Windows запустите: powershell -ExecutionPolicy Bypass -File install.ps1" ;;
esac

# 1. Rust
if ! command -v cargo >/dev/null 2>&1 && [ -f "$HOME/.cargo/env" ]; then
  # shellcheck disable=SC1091
  . "$HOME/.cargo/env"
fi
if ! command -v cargo >/dev/null 2>&1; then
  log "Rust не найден — устанавливаю через rustup (это может занять пару минут)..."
  if command -v curl >/dev/null 2>&1; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
  elif command -v wget >/dev/null 2>&1; then
    wget -qO- https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
  else
    die "Для установки Rust нужен curl или wget (либо установите Rust с https://rustup.rs вручную)."
  fi
  # shellcheck disable=SC1091
  . "$HOME/.cargo/env"
fi
command -v cargo >/dev/null 2>&1 || die "Не удалось найти cargo после установки Rust."
log "Rust: $(cargo --version)"

# 2. Системные зависимости
if [ "$OS" = "Linux" ]; then
  if [ "$INSTALL_DEPS" = "1" ]; then
    MISSING=0
    command -v cc >/dev/null 2>&1 || MISSING=1
    command -v pkg-config >/dev/null 2>&1 || MISSING=1
    if command -v pkg-config >/dev/null 2>&1; then
      for lib in gtk+-3.0 xkbcommon x11 wayland-client xcb; do
        if ! pkg-config --exists "$lib" 2>/dev/null; then
          MISSING=1
          log "Не найдена библиотека: $lib"
        fi
      done
    fi
    if [ "$MISSING" = "1" ]; then
      log "Устанавливаю системные зависимости (может потребоваться пароль sudo)..."
      SUDO=""
      if [ "$(id -u)" -ne 0 ]; then
        command -v sudo >/dev/null 2>&1 || die "Нужны права root для установки зависимостей (sudo не найден). Установите зависимости вручную или запустите с --no-deps."
        SUDO="sudo"
      fi
      if command -v apt-get >/dev/null 2>&1; then
        $SUDO apt-get update -qq
        $SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
          build-essential pkg-config libgtk-3-dev libxkbcommon-dev libx11-dev \
          libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libwayland-dev ca-certificates
      elif command -v dnf >/dev/null 2>&1; then
        $SUDO dnf install -y gcc gcc-c++ pkgconf-pkg-config gtk3-devel libxkbcommon-devel libX11-devel libxcb-devel wayland-devel ca-certificates
      elif command -v pacman >/dev/null 2>&1; then
        $SUDO pacman -Sy --needed --noconfirm base-devel pkgconf gtk3 libxkbcommon libx11 libxcb wayland ca-certificates
      else
        die "Не удалось определить пакетный менеджер. Установите зависимости из раздела «Требования» README и повторите с --no-deps."
      fi
    else
      log "Системные зависимости уже установлены."
    fi
  else
    log "Проверка/установка системных зависимостей пропущена (--no-deps)."
  fi
else
  if ! xcode-select -p >/dev/null 2>&1; then
    die "Не найдены Xcode Command Line Tools. Выполните: xcode-select --install, затем повторите установку."
  fi
fi

# 3. Сборка
if [ "$SKIP_BUILD" = "1" ]; then
  log "Сборка пропущена (--skip-build)."
else
  log "Собираю release-версии handover и handover-desktop (первая сборка занимает несколько минут)..."
  cargo build --release --locked -p handover-cli -p handover-desktop
fi

SRC_DIR="$SCRIPT_DIR/target/release"
[ -x "$SRC_DIR/handover" ] || die "Не найден бинарник $SRC_DIR/handover. Запустите установку без --skip-build."
[ -x "$SRC_DIR/handover-desktop" ] || die "Не найден бинарник $SRC_DIR/handover-desktop. Запустите установку без --skip-build."

# 4. Установка
BIN_DIR="$PREFIX/bin"
mkdir -p "$BIN_DIR"
install -m 755 "$SRC_DIR/handover" "$BIN_DIR/handover"
install -m 755 "$SRC_DIR/handover-desktop" "$BIN_DIR/handover-desktop"
log "Бинарники установлены в $BIN_DIR"

if [ "$OS" = "Linux" ]; then
  DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
  APPS_DIR="$DATA_DIR/applications"
  ICONS_DIR="$DATA_DIR/icons/hicolor/scalable/apps"
  mkdir -p "$APPS_DIR" "$ICONS_DIR"
  if [ -f "$SCRIPT_DIR/assets/icon.svg" ]; then
    install -m 644 "$SCRIPT_DIR/assets/icon.svg" "$ICONS_DIR/handover-ai.svg"
  fi
  cat >"$APPS_DIR/handover-ai.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Handover AI
Comment=Проверка готовности проекта к передаче
Exec="$BIN_DIR/handover-desktop"
Icon=handover-ai
Terminal=false
Categories=Development;Utility;
StartupWMClass=handover-desktop
EOF
  chmod 644 "$APPS_DIR/handover-ai.desktop"
  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
  fi
  if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t -f "$DATA_DIR/icons/hicolor" >/dev/null 2>&1 || true
  fi
  log "Ярлык «Handover AI» создан в меню приложений ($APPS_DIR/handover-ai.desktop)"
fi

# 5. Проверка
"$BIN_DIR/handover" --version

case ":$PATH:" in
  *":$BIN_DIR:"*) PATH_OK=1 ;;
  *) PATH_OK=0 ;;
esac
if [ "$PATH_OK" = "0" ]; then
  warn "Каталог $BIN_DIR сейчас не в PATH. Откройте новый терминал или выполните: export PATH=\"$BIN_DIR:\$PATH\""
fi

HAS_DISPLAY=0
if [ -n "${DISPLAY:-}" ] || [ -n "${WAYLAND_DISPLAY:-}" ]; then
  HAS_DISPLAY=1
fi
LAUNCH=0
case "$LAUNCH_MODE" in
  always) LAUNCH=1 ;;
  never) LAUNCH=0 ;;
  auto)
    if [ "$HAS_DISPLAY" = "1" ]; then
      LAUNCH=1
    fi
    ;;
esac
if [ "$LAUNCH" = "1" ]; then
  if [ "$HAS_DISPLAY" = "1" ]; then
    log "Запускаю Handover AI..."
    nohup "$BIN_DIR/handover-desktop" >/dev/null 2>&1 &
  else
    warn "Графическое окружение не обнаружено — запустите handover-desktop вручную."
  fi
fi

DESKTOP_NOTE="  или в Linux — через меню приложений «Handover AI»."
if [ "$LAUNCH" = "1" ] && [ "$HAS_DISPLAY" = "1" ]; then
  DESKTOP_NOTE="$DESKTOP_NOTE Desktop запущен."
fi

cat <<EOF

Готово! Handover AI установлен.
  CLI:     $BIN_DIR/handover
  Desktop: $BIN_DIR/handover-desktop

Запуск Desktop:  handover-desktop
$DESKTOP_NOTE
Запуск CLI:      handover --help

AI-провайдера и API-ключ можно выбрать прямо в приложении:
  «Настройки» → «AI-провайдер и API-ключ» → выбрать провайдера →
  вставить ключ → «Сохранить ключ».
Без ключа приложение работает в детерминированном режиме.
EOF
