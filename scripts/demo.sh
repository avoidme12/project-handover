#!/usr/bin/env bash
# Демонстрация кейса 02 из терминала: полный комплект, почти полный без
# инструкции и тестов, добавление инструкции, неоднозначный комплект.
#
# Запуск: ./scripts/demo.sh [binary]
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

BIN="${1:-}"
if [ -z "$BIN" ]; then
  if command -v handover >/dev/null 2>&1; then
    BIN="$(command -v handover)"
  elif [ -x ./target/debug/handover ]; then
    BIN="./target/debug/handover"
  elif [ -x ./target/release/handover ]; then
    BIN="./target/release/handover"
  else
    echo "Сначала установите или соберите CLI: ./install.sh или cargo build -p handover-cli" >&2
    exit 1
  fi
fi

run_case() {
  local title="$1"
  local input="$2"
  printf '\n==================== %s ====================\n' "$title"
  "$BIN" analyze --input "$input" --mode deterministic --format json \
    | python3 -c '
import json, sys
r = json.load(sys.stdin)
c = r["counts"]
print("Готовность: {:.2f}% | present={} missing={} unclear={} | вердикт: {}".format(
    r["readiness_percent"], c["present"], c["missing"], c["unclear"], r["verdict"]["title"]))
for item in r["results"]:
    if item["status"] != "present":
        print("  - {}: {} ({})".format(item["title"], item["status"], item["priority"]))
'
}

run_case "1. Полный комплект (Atlas CRM API)" assets/examples/full.json
run_case "2. Без инструкции запуска и результатов тестирования" assets/examples/partial-no-install-tests.json
run_case "3. Добавили инструкцию запуска (INSTALL.md)" assets/examples/partial-with-install.json
run_case "4. Добавили инструкцию и тесты" assets/examples/partial-with-install-and-tests.json
run_case "5. Неоднозначный комплект (PixelBoard)" assets/examples/unclear.json

echo
echo "Открыть красивый HTML-отчёт:"
echo "  $BIN analyze --input assets/examples/partial-no-install-tests.json --mode deterministic --output report.html"
echo "Объяснить алгоритм:"
echo "  $BIN explain"
