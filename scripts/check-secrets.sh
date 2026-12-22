#!/usr/bin/env bash
# Проверка, что в отслеживаемых файлах репозитория нет секретов.
# Запускается локально и в CI (job lint).
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

if ! git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  echo "Проверка секретов пропущена: это не git-репозиторий." >&2
  exit 0
fi

failed=0

if git ls-files | grep -Eq '(^|/)\.env$|(^|/)credentials\.json$'; then
  echo "Ошибка: в репозиторий добавлен файл с секретами (.env или credentials.json)." >&2
  failed=1
fi

if git grep -nI -E 'sk-[A-Za-z0-9_-]{24,}|ghp_[A-Za-z0-9]{30,}' -- . \
  ':(exclude).env.example' \
  ':(exclude)Cargo.lock' \
  ':(exclude)project-handover.zip' \
  ':(exclude)docs/screenshots/*' \
  ':(exclude)assets/fonts/*' >&2; then
  echo "Ошибка: найдено значение, похожее на API-ключ или GitHub-токен." >&2
  failed=1
fi

if [ "$failed" -ne 0 ]; then
  exit 1
fi
echo "Проверка секретов: отслеживаемые файлы чистые."
