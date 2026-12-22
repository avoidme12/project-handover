# Handover AI

**Handover AI** — инструмент для передачи программных проектов новой команде.
Он анализирует комплект материалов проекта (README, инструкции, отчёты о
тестах, списки ошибок, планы и т. д.) и оценивает его готовность к передаче:
для каждого пункта чек-листа показывает **статус, причину, обнаруженную
проблему, последствия, рекомендацию, приоритет и подтверждение из материалов**.

Один Core Engine — два интерфейса: кроссплатформенный CLI `handover` и
Desktop-приложение на Rust/egui. Оба используют одну и ту же бизнес-логику,
чек-лист, формулу оценки и экспорт отчётов, поэтому результаты совпадают.

> Оформление Desktop — тёмная тема из `project-handover-dark.zip`: тёмная
> палитра, векторный пиксельный логотип «HAND» (`assets/logo.svg`),
> моноширинные ASCII-иллюстрации, карточки с уголками, точечная сетка и
> текстовые шкалы готовности (см. `DESIGN_INTEGRATION.md` §8).

Примеры отчётов (JSON, Markdown, HTML) по демо-проектам из `examples/projects/`
лежат в `examples/reports/`; HTML-отчёт открывается в браузере как
самодостаточная тёмная страница.

## Установка одной командой

**Linux / macOS** (из папки проекта):

```bash
./install.sh
```

**Windows** (PowerShell из папки проекта; можно также дважды щёлкнуть `install.cmd`):

```powershell
powershell -ExecutionPolicy Bypass -File install.ps1
```

Скрипт сам проверит/установит Rust и системные зависимости (Linux), соберёт
release-версии, установит `handover` и `handover-desktop` в `~/.local/bin`
(Windows — в `%LOCALAPPDATA%\HandoverAI\bin`) и сразу запустит Desktop, если
есть графическое окружение.

- **Linux/macOS:** создаётся ярлык «Handover AI» в меню приложений (`.desktop`
  + иконка), Desktop запускается автоматически при наличии `DISPLAY` или
  `WAYLAND_DISPLAY`; `--no-launch` отключает автозапуск.
- **Windows:** создаются ярлыки «Handover AI» **на рабочем столе** и в меню
  «Пуск» (с иконкой `assets/icon.ico`), каталог `bin` добавляется в
  пользовательский `PATH` с уведомлением Explorer, CLI проверяется запуском
  `handover --version`, Desktop запускается автоматически (`-NoLaunch`
  отключает автозапуск). `install.ps1` сохранён в UTF-8 с BOM — это важно для
  Windows PowerShell 5.1.

После установки:

```bash
handover-desktop    # Desktop (или ярлык «Handover AI» на рабочем столе / в меню)
handover --help     # CLI
```

Опции `install.sh`: `--no-deps` (не устанавливать системные пакеты),
`--skip-build` (использовать готовые бинарники из `target/release`),
`--prefix DIR` (каталог установки), `--no-launch` / `--launch` (управление
автозапуском Desktop). Опции `install.ps1`: `-SkipBuild`, `-Prefix`,
`-NoLaunch`.

## Быстрый старт за 60 секунд

1. Запустите Desktop: `handover-desktop` (после `./install.sh`) или из
   исходников — из папки проекта выполните `cargo run -p handover-desktop`
   (если `cargo` не найден: `source "$HOME/.cargo/env"`).
2. При желании добавьте API-ключ прямо в приложении: **«Настройки» →
   «AI-провайдер и API-ключ» → выбрать провайдера (DeepSeek, OpenAI, Anthropic,
   Gemini, OpenRouter, Groq, Mistral или xAI) → вставить ключ → «Сохранить
   ключ»**. Без ключа всё работает в детерминированном режиме.
3. Откройте **«Инструкция»** в левом меню — там пошаговая памятка
   (ключ, материалы, анализ, отчёт, экспорт, установка).
4. Для проверки за минуту: **«Открыть TaskFlow API»** → **«Запустить анализ»**.
   С ключом используется выбранный AI-провайдер (обычно 5–30 секунд), без
   ключа — детерминированная проверка (мгновенно). Фактический режим,
   провайдер и модель всегда указаны в шапке отчёта.
5. В отчёте: фильтры, раскрывающиеся карточки (причина, проблема, последствия,
   рекомендация, подтверждение), «Повторить анализ» и «Экспорт отчёта»
   (рядом выбирается формат Markdown / JSON / TXT).

Проверка трёх демо-примеров из терминала:

```bash
handover analyze --input assets/examples/full.json --mode deterministic
handover analyze --input assets/examples/incomplete.json --mode deterministic
handover analyze --input assets/examples/unclear.json --mode deterministic
```

(или `./target/debug/handover ...`, если установка не выполнялась).
Ожидаемый результат: `full.json` — 100% (9/9 present), `incomplete.json` —
11.11% (1 present, 8 missing), `unclear.json` — 0% (9 unclear).

## Возможности

- **Объяснимая проверка** 9 категорий: цель проекта, текущий статус, исходный
  код, зависимости, инструкция установки и запуска, результаты тестирования,
  известные ошибки, незавершённые задачи, дальнейшие шаги.
- **Проверка содержимого, а не только наличия файлов:** детерминированный
  анализатор разбивает материалы на разделы, ищет смысловые признаки,
  оговорки и противоречия, приводит цитаты-подтверждения.
- **8 AI-провайдеров на выбор:** DeepSeek, OpenAI (ChatGPT), Anthropic
  (Claude), Google Gemini, OpenRouter, Groq, Mistral AI и xAI (Grok) — с
  защитой от prompt injection и строгой валидацией JSON-ответа.
- **Детерминированный резервный режим:** если ключа нет, AI-провайдер
  недоступен или вернул некорректный ответ, формируется полноценный отчёт;
  его фактический режим, провайдер и модель всегда видны пользователю.
- **Точная формула готовности** без округления промежуточных значений:
  `Σ весов present / Σ весов всех пунктов × 100%` (по умолчанию веса равны 1).
- **Экспорт** отчёта в JSON, Markdown, TXT и **HTML** (самодостаточный
  красивый отчёт со встроенными стилями; в Desktop формат HTML выбран по
  умолчанию). Поля отчёта в Desktop и HTML-отчёте рендерятся общим
  **Markdown-парсером** (заголовки, списки, цитаты, код, таблицы, ссылки);
  в Desktop рендеринг включён по умолчанию и переключается чекбоксом
  «Markdown».
- **Проверка синтаксиса, сборки и компиляции:** `handover verify <DIR>` и
  `handover analyze ... --project-dir <DIR>` запускают разрешённые команды
  проверки в выбранной папке с тайм-аутом и ограничением вывода: JSON
  (встроенный парсер), JavaScript (`node --check`), Python (`compile`), shell
  (`bash -n`), Rust (`cargo build --workspace --all-targets`), Next.js/Node.js
  (`tsc --noEmit`, `npm run build` при наличии `node_modules`), CMake/C++
  (конфигурация во временном каталоге и `cmake --build`), Go (`go build ./...`).
  При ошибке в отчёте появляется отдельный блок «Проверка синтаксиса, сборки и
  компиляции» с командой, кодом выхода и фрагментом ошибки; `handover verify`
  возвращает код выхода 1. В Desktop проверка включается чекбоксом (включён по
  умолчанию для документов, загруженных из папки).
- **CLI-first:** `handover analyze | verify | checklist | example | explain`,
  скрипты `scripts/analyze-repo.py` (анализ документации и кода любого
  репозитория, `--build-check`) и `scripts/demo.sh` (сценарий кейса 02).
- **Desktop:** анализ в фоновом потоке (UI не блокируется), выбор файлов и
  папок, drag-and-drop, ручной ввод, **просмотр материалов с рендерингом
  Markdown** (заголовки, абзацы, списки и чек-листы, цитаты, блоки кода,
  таблицы, горизонтальные линии, инлайн-стили и ссылки; `.txt`/`.json` —
  исходным текстом), удаление, фильтры, раскрытие пунктов, повторный анализ,
  экран «Чек-лист», настройки с выбором провайдера/модели и управлением
  ключами, встроенная «Инструкция».
- **Безопасность:** ключ не хранится в репозитории, вводится в защищённом
  поле и после сохранения не отображается, не попадает в отчёты, экспорт и
  логи; лимиты размеров; пользовательский код не исполняется.
- **Кроссплатформенность:** Windows, Linux, macOS (CI-матрица сборки и тестов).

> Готовность — это оценка **комплектности передаваемых материалов**.
> Она не гарантирует качество проекта.

## Структура репозитория

```
project-handover/
├── Cargo.toml / Cargo.lock        # Cargo Workspace (5 крейтов)
├── install.sh                     # установка одной командой: Linux / macOS
├── install.ps1 / install.cmd      # установка одной командой: Windows
├── crates/
│   ├── core/                      # handover-core: модели, чек-лист, checker, analyzer, report (HTML/MD/TXT/JSON), markdown-парсер, explain
│   ├── ai/                        # handover-ai: 8 AI-провайдеров (OpenAI-совместимые + Anthropic), выбор ключа/модели
│   ├── cli/                       # handover-cli: бинарник `handover` (analyze/checklist/example/explain)
│   ├── desktop/                   # handover-desktop: egui/eframe UI (дизайн, чек-лист, инструкция)
│   └── platform/                  # handover-platform: пути ОС, settings.json, credentials.json (ключи по провайдерам)
├── assets/
│   ├── examples/                  # full/incomplete/unclear + partial-* (кейс 02)
│   ├── demo-project/              # Desktop-демо: проект без инструкции и тестов
│   ├── demo-add/                  # INSTALL.md и TESTING.md для добавления в демо
│   ├── demo-vague/                # README с неоднозначным содержимым (PixelBoard)
│   ├── fonts/                     # DejaVuSans.ttf (fallback для символов дизайна)
│   ├── icon.svg, icon.ico         # иконки для ярлыков (Linux / Windows)
│   └── logo.svg                   # векторный логотип «HAND» в сайдбаре
├── examples/
│   ├── projects/                  # крупные демо-проекты для анализа
│   │   ├── nextjs-nebula-board/   # Next.js: запутанный роутинг, слабое SEO, код без комментариев
│   │   └── cpp-imgui-pulsedeck/   # C++/Dear ImGui: нативный системный монитор
│   └── reports/                   # готовые отчёты Handover AI по этим проектам
├── scripts/
│   ├── check-secrets.sh           # проверка, что секреты не попали в git (CI)
│   ├── analyze-repo.py            # статический анализ документации любого репозитория
│   └── demo.sh                    # демо кейса 02 из терминала
├── tests/README.md                # где лежат тесты
├── .github/workflows/ci.yml       # fmt, clippy, build и тесты на Linux/Windows/macOS
├── .env.example                   # шаблон окружения (без секретов)
├── DESIGN_INTEGRATION.md          # что было в ZIP дизайнера и как это интегрировано
├── TECHNICAL_ARCHITECTURE.md      # архитектура, алгоритмы, безопасность, тесты
├── project-handover.zip           # исходный архив дизайнера (сохранён без изменений)
├── project-handover-dark.zip      # архив с тёмной темой (интегрирована, §8 DESIGN_INTEGRATION.md)
└── README.md
```

## Требования

Обычно ничего устанавливать вручную не нужно: `install.sh` / `install.ps1`
сами ставят Rust и системные зависимости. Требования при ручной сборке:

- Rust **1.80+** (проверено на `rustc 1.100.1`, stable) и Cargo;
- Linux (Debian/Ubuntu/Kali): системные библиотеки для egui/GTK3-диалогов:

  ```bash
  sudo apt-get update
  sudo apt-get install -y build-essential pkg-config libgtk-3-dev \
      libxkbcommon-dev libx11-dev libxcb-render0-dev libxcb-shape0-dev \
      libxcb-xfixes0-dev libwayland-dev
  ```

- Windows: MSVC Build Tools (Visual Studio Build Tools с компонентом
  «Desktop development with C++») и CMake (для сборки зависимостей);
- macOS: `xcode-select --install`.

## Установка Rust

Если Rust ещё не установлен:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
rustc --version
cargo --version
```

## AI-провайдеры и API-ключи

> **Чей ключ используется?** Только ваш (bring your own key), для выбранного
> вами провайдера. Handover AI не содержит встроенного или общего
> API-ключа: его нет ни в репозитории, ни в собранных бинарниках, а
> `install.sh` / `install.ps1` не копируют `.env` и `credentials.json`.
> Каждый пользователь вводит собственный ключ в «Настройках» или через `.env` /
> переменную окружения, либо работает без ключа в детерминированном режиме.
> Не раздавайте свой `.env`, `credentials.json` и сборки с ключом.

Поддерживаемые провайдеры:

| Провайдер | ID (`--provider`) | Переменная окружения | Модель по умолчанию | API |
|---|---|---|---|---|
| DeepSeek | `deepseek` | `DEEPSEEK_API_KEY` | `deepseek-chat` | OpenAI-совместимый |
| OpenAI (ChatGPT) | `openai` | `OPENAI_API_KEY` | `gpt-4o-mini` | OpenAI-совместимый |
| Anthropic (Claude) | `anthropic` | `ANTHROPIC_API_KEY` | `claude-sonnet-4-5` | Messages API |
| Google Gemini | `gemini` | `GEMINI_API_KEY` (или `GOOGLE_API_KEY`) | `gemini-2.5-flash` | OpenAI-совместимый |
| OpenRouter | `openrouter` | `OPENROUTER_API_KEY` | `openai/gpt-4o-mini` | OpenAI-совместимый |
| Groq | `groq` | `GROQ_API_KEY` | `llama-3.3-70b-versatile` | OpenAI-совместимый |
| Mistral AI | `mistral` | `MISTRAL_API_KEY` | `mistral-small-latest` | OpenAI-совместимый |
| xAI (Grok) | `xai` | `XAI_API_KEY` | `grok-3-mini` | OpenAI-совместимый |

Ключ можно задать (в порядке приоритета):

1. **Переменной окружения провайдера** из таблицы или файлом `.env` в каталоге
   запуска (Desktop и CLI загружают `.env` из текущего каталога и его родителей).
2. **Прямо в приложении:** «Настройки» → «AI-провайдер и API-ключ» → выбрать
   провайдера, вставить ключ → «Сохранить ключ». Модель можно изменить в поле
   рядом. Ключи хранятся локально **раздельно для каждого провайдера** в
   `credentials.json` в каталоге конфигурации пользователя:
   - Linux: `~/.config/handover-ai/credentials.json` (права `600`);
   - Windows: `%APPDATA%\HandoverAI\credentials.json`;
   - macOS: `~/Library/Application Support/HandoverAI/credentials.json`.
   Кнопка «Удалить сохранённый ключ» удаляет ключ только выбранного
   провайдера; ключи других провайдеров сохраняются. Этот же ключ использует CLI.
3. **Не задавать ключ** — тогда работает детерминированный режим (без сети).

Выбор активного провайдера: CLI `--provider <id>` → переменная окружения
`HANDOVER_AI_PROVIDER` → настройка `ai_provider` в `settings.json` → первый
провайдер с доступным ключом (в порядке таблицы) → DeepSeek по умолчанию.
Модель: `--model` → `HANDOVER_AI_MODEL` → (для DeepSeek также `DEEPSEEK_MODEL`)
→ модель из настроек → модель по умолчанию. Дополнительно для всех
провайдеров: `HANDOVER_AI_BASE_URL` (свой прокси/шлюз, только https или
loopback http), `HANDOVER_AI_TIMEOUT_SECS`, `HANDOVER_AI_MAX_RETRIES`.
Старые переменные `DEEPSEEK_API_KEY`, `DEEPSEEK_BASE_URL`, `DEEPSEEK_MODEL`,
`DEEPSEEK_TIMEOUT_SECS`, `DEEPSEEK_MAX_RETRIES` продолжат работать.

Шаблон `.env` (альтернатива для терминала и CI):

```bash
cp .env.example .env
```

```dotenv
DEEPSEEK_API_KEY=ваш_ключ_DeepSeek
# Любой другой провайдер (достаточно одного или нескольких):
# OPENAI_API_KEY=
# ANTHROPIC_API_KEY=
# GEMINI_API_KEY=
# OPENROUTER_API_KEY=
# GROQ_API_KEY=
# MISTRAL_API_KEY=
# XAI_API_KEY=
# Необязательно:
# HANDOVER_AI_PROVIDER=openai
# HANDOVER_AI_MODEL=gpt-4o-mini
# HANDOVER_AI_BASE_URL=https://api.openai.com/v1
# HANDOVER_AI_TIMEOUT_SECS=60
# HANDOVER_AI_MAX_RETRIES=2
```

- Где получить ключ — подсказка выводится в «Настройках» для каждого
  провайдера (например, `platform.deepseek.com -> API keys`,
  `platform.openai.com -> API keys`, `console.anthropic.com -> API keys`,
  `aistudio.google.com -> API keys`).
- Переменная окружения имеет приоритет над сохранённым локальным ключом.
- **Никогда не коммитьте `.env` и `credentials.json`** — `.env` в
  `.gitignore`, а `credentials.json` лежит вне репозитория, в каталоге
  конфигурации пользователя.
- В Desktop ключ вводится в поле со скрытыми символами, после сохранения поле
  очищается и ключ больше не отображается; он не пишется в `settings.json`,
  отчёты, экспорт, историю и логи.
- Без ключа Desktop и CLI показывают фактический режим анализа
  (детерминированный или резервный).

## Запуск CLI

```bash
# Сборка и установка бинарника `handover` в ~/.cargo/bin (необязательно)
cargo install --path crates/cli

# Либо запуск без установки
cargo run -p handover-cli -- --help
cargo run -p handover-cli -- --version
```

Или напрямую `./target/debug/handover` после `cargo build -p handover-cli`.

### Команды

```bash
# Справка и версия
handover --help
handover --version

# Анализ проекта из JSON (режим по умолчанию — из настроек, иначе auto)
handover analyze --input assets/examples/full.json

# Явный детерминированный режим (без сети) и экспорт в JSON
handover analyze --input assets/examples/incomplete.json \
    --mode deterministic --output report.json

# Экспорт в Markdown, TXT или красивый самодостаточный HTML
handover analyze --input assets/examples/unclear.json \
    --mode deterministic --output report.md
handover analyze --input assets/examples/full.json --output report.txt
handover analyze --input assets/examples/partial-no-install-tests.json \
    --mode deterministic --output report.html

# Принудительный формат и вывод в stdout
handover analyze --input assets/examples/full.json --mode deterministic --format json
handover analyze --input assets/examples/full.json --mode deterministic --format html > report.html

# AI-режим: провайдер и модель можно выбрать явно; при недоступности — резерв
handover analyze --input assets/examples/full.json --mode ai --format markdown
handover analyze --input assets/examples/full.json --mode ai --provider openai --model gpt-4o-mini
handover analyze --input assets/examples/full.json --mode deterministic --provider anthropic

# Проверка синтаксиса, сборки и компиляции (код выхода 1 при ошибке)
handover verify examples/projects/nextjs-nebula-board
handover verify examples/projects/cpp-imgui-pulsedeck --timeout 180 --format json

# Анализ с проверкой сборки: блок проверки попадает в отчёт
handover analyze --input assets/examples/full.json \
    --mode deterministic --project-dir examples/projects/nextjs-nebula-board

# Чек-лист (text, markdown, json, html)
handover checklist
handover checklist --format markdown
handover checklist --format json
handover checklist --format html

# Объяснить алгоритм статического анализа и формулу оценки
handover explain

# Демонстрационные проекты
handover example --type full
handover example --type incomplete --output my-incomplete.json
handover example --type unclear
```

Параметры `analyze`:

| Флаг | Описание |
|---|---|
| `--input FILE` | JSON-файл проекта (обязателен) |
| `--output FILE` | файл отчёта (`.json`, `.md`, `.txt`, `.html`) или `-` для stdout |
| `--format text\|markdown\|json\|html` | формат; по умолчанию — по расширению `--output`, иначе `text` |
| `--mode auto\|deterministic\|ai` | режим анализа; по умолчанию — из пользовательских настроек, иначе `auto` |
| `--provider deepseek\|openai\|anthropic\|gemini\|openrouter\|groq\|mistral\|xai` | AI-провайдер (по умолчанию — из настроек/окружения или первый с ключом) |
| `--model MODEL` | модель провайдера (переопределяет модель из настроек/по умолчанию) |
| `--project-dir DIR` | каталог проекта: дополнительно проверить синтаксис, сборку и компиляцию и добавить блок в отчёт |
| `--build-timeout SECS` | тайм-аут одной команды проверки сборки (по умолчанию 180 с) |

Команда `handover verify DIR [--format text|json] [--output FILE] [--timeout SECS]`
выполняет только проверку синтаксиса, сборки и компиляции; при ошибке печатает
результат и завершается с кодом 1 (удобно для CI).

Поведение режимов:

- `deterministic` — только локальная проверка, без сети;
- `auto` — выбранный AI-провайдер, если задан его ключ, иначе детерминированный
  режим;
- `ai` — выбранный AI-провайдер; если ключа нет или сервис недоступен/вернул
  некорректный ответ, формируется отчёт в **резервном детерминированном
  режиме** (`mode = "ai_fallback"`), код выхода 0.

### Скрипты статического анализа

```bash
# Собрать документацию любого репозитория и запустить анализ одной командой
python3 scripts/analyze-repo.py /path/to/repo --mode deterministic
python3 scripts/analyze-repo.py . --output report.html
python3 scripts/analyze-repo.py /path/to/repo --provider openai --mode ai

# Добавить проверку синтаксиса, сборки и компиляции
python3 scripts/analyze-repo.py examples/projects/nextjs-nebula-board --build-check --mode deterministic
python3 scripts/analyze-repo.py examples/projects/cpp-imgui-pulsedeck --build-check --mode deterministic

# Самоанализ документации Handover AI (без демо-фикстур и примеров)
python3 scripts/analyze-repo.py . --exclude assets --exclude examples --mode deterministic

# Демо кейса 02 из терминала: 100% → 77.78% → 88.89% → 100% и 0% unclear
./scripts/demo.sh

# Проверка, что секреты не попали в git (используется в CI)
./scripts/check-secrets.sh
```

При сохранении в файл CLI печатает краткую сводку (путь, режим, готовность,
счётчики). При выводе в stdout печатается только отчёт: JSON пригоден для
обработки другими программами. Ошибки выводятся в stderr, код выхода — 1.
Флаг `-v`/`-vv` включает подробные логи в stderr.

### Формат входного JSON

```json
{
  "name": "Atlas CRM API",
  "description": "Необязательное описание проекта",
  "materials": [
    { "name": "README.md", "content": "# Atlas CRM API\n..." },
    { "name": "TESTING.md", "content": "# Результаты тестирования\n..." }
  ]
}
```

- `materials[].name` — имя файла (по расширению определяется вид:
  `.md`/`.markdown`, `.txt`/`.text`, `.json`, иное — `other`).
- Ограничения: до 64 материалов, до 512 КиБ на материал, входной файл до
  8 МиБ, только UTF-8; пустые материалы и дубликаты имён отклоняются.

## Запуск Desktop

После `./install.sh` (или `install.ps1` на Windows) достаточно команды
`handover-desktop` или ярлыка «Handover AI» (Linux — меню приложений,
Windows — рабочий стол и меню «Пуск»). Запуск из исходников без установки:

```bash
cargo run -p handover-desktop
```

Или release-сборка вручную:

```bash
cargo build --release -p handover-desktop
./target/release/handover-desktop
```

Что можно сделать в приложении:

1. **Новый анализ:** введите название проекта; добавьте материалы файлами
   (`.md`, `.txt`, `.json`), перетащите их в окно, загрузите из папки
   (корень и подпапки до двух уровней; скрытые и служебные каталоги вроде
   `target`, `node_modules`, `.git` пропускаются) или вставьте текст вручную.
   Кнопка «Просмотреть» раскрывает содержимое, «Удалить» — убирает материал.
   «Открыть TaskFlow API» загружает демо-набор из дизайнерского прототипа.
2. Нажмите **«Запустить анализ»** — анализ выполняется в фоновом потоке;
   показываются выбранный режим и реальное время, без фиктивного прогресса.
3. **Отчёт:** круг готовности, вердикт, режим, статистика, фильтры по статусу
   и приоритету, раскрывающиеся карточки с причиной, проблемой, последствиями,
   рекомендацией; при резервном режиме — причина и замечания к ответу AI.
   Чекбокс «Проверить синтаксис, сборку и компиляцию» (включён по умолчанию)
   после анализа запускает разрешённые команды проверки в папке, из которой
   загружены документы; результат появляется в отчёте отдельной карточкой с
   командами, кодами выхода и фрагментами ошибок. Для ручных материалов без
   папки проверка не выполняется.
   «Повторить анализ» перезапускает проверку. Рядом с кнопкой «Экспорт отчёта»
   выбирается формат (по умолчанию HTML, также Markdown, JSON, TXT): формат
   определяет имя файла и фильтр в диалоге, а если ввести другое
   поддерживаемое расширение — оно имеет приоритет. Причины, проблемы,
   рекомендации и подтверждения рендерятся Markdown-парсером (чекбокс
   «Markdown» включён по умолчанию).
4. **Чек-лист:** отдельный экран со всеми 9 требованиями, категориями,
   приоритетами, весами и пояснением формулы готовности.
5. **Настройки:** режим анализа по умолчанию (общий с CLI); выбор
   AI-провайдера (8 вариантов), редактируемая модель, управление ключом
   выбранного провайдера — ввод в защищённом поле, «Сохранить ключ», «Удалить
   сохранённый ключ», «Проверить наличие ключа», индикатор источника ключа
   (переменная окружения или сохранённый локальный ключ) и пути к
   `settings.json` / `credentials.json` (ключи хранятся раздельно для каждого
   провайдера). Сам ключ после сохранения не отображается.
6. **Инструкция:** встроенная пошаговая памятка (провайдер и ключ, материалы,
   анализ, отчёт, экспорт, установка, краткое объяснение статического анализа)
   с кнопками «Открыть TaskFlow API», «Настройки AI» и «Новый анализ».

> На Linux файловые диалоги работают через GTK3 (`libgtk-3-dev`), на Windows и
> macOS — через нативные диалоги ОС.

## Чек-лист и оценка готовности

| ID | Пункт | Категория | Приоритет при отсутствии |
|---|---|---|---|
| `project_goal` | Цель проекта | Контекст | Высокий |
| `current_status` | Текущий статус | Контекст | Высокий |
| `source_code` | Исходный код | Код и запуск | Критический |
| `dependencies` | Зависимости | Код и запуск | Критический |
| `install_run` | Инструкция установки и запуска | Код и запуск | Критический |
| `testing` | Результаты тестирования | Качество | Высокий |
| `known_issues` | Известные ошибки | Качество | Высокий |
| `unfinished_tasks` | Незавершённые задачи | Планы | Средний |
| `next_steps` | Дальнейшие шаги | Планы | Средний |

Статусы: `present` — материал достаточен; `missing` — материал отсутствует;
`unclear` — материал требует уточнения (неполные сведения, оговорка или
противоречие). Выполненными считаются только `present`.

```
Readiness = Σ весов пунктов present / Σ весов всех пунктов × 100%
```

- Промежуточные значения не округляются; в JSON хранится точное `f64`.
- Вес каждого пункта по умолчанию `1.0`; модель уже поддерживает
  индивидуальные веса (поле `weight`), формула и отчёт готовы к их введению.
- В отчёте всегда есть формула, веса и дисклеймер: оценка отражает
  комплектность материалов и не гарантирует качество проекта.

## Крупные демо-проекты для анализа

В `examples/projects/` лежат два больших учебных проекта, специально
собранных с типичными проблемами передачи. `scripts/analyze-repo.py`
дополнительно строит для них материал `STATIC_CODE_AUDIT.md`: карту
маршрутов, SEO-аудит, подсчёт комментариев и TODO, зависимости, CMake/CTest и
список файлов проверок. Именно на него опираются и детерминированный
анализатор, и AI-провайдер.

| Проект | Что внутри | Детерминированно | Через AI API (DeepSeek) |
|---|---|---|---|
| `examples/projects/nextjs-nebula-board` | Next.js 14 App Router (58 файлов кода, ~5 тыс. строк): 22 страницы, 3 route groups, 5 динамических сегментов, слот `@modal`, перехватывающий маршрут, 3 legacy-маршрута, правила в `next.config.mjs` и `middleware.ts`; у 22 из 22 страниц нет метаданных, в layout только `title`, нет sitemap/robots, 0 комментариев в коде, автотестов нет | **33.33%**: 3 present (`project_goal`, `source_code`, `dependencies`), 6 unclear, 0 missing; в цитатах — запутанная маршрутизация, слабое SEO, 0 комментариев | **33.33%**: 3 present, 5 unclear, 1 missing (`testing`); AI отдельно подтверждает конкретные проблемы маршрутизации, SEO и отсутствие комментариев |
| `examples/projects/cpp-imgui-pulsedeck` | C++20 + Dear ImGui + GLFW + OpenGL (39 файлов кода, ~3.4 тыс. строк): CMake с FetchContent, панели CPU/памяти/дисков/сети/процессов, платформенный слой Linux/Windows, 4 файла тестов; версии зависимостей не зафиксированы (`master`, `docking`), команды сборки описаны общими словами, результатов прогона тестов нет | **66.67%**: 6 present, 3 unclear (`dependencies`, `install_run`, `testing`), 0 missing | **66.67%**: те же 3 unclear; AI указывает на плавающие теги `master`/`docking`, отсутствие точных команд CMake и результатов тестов |

Готовые отчёты (JSON, Markdown и самодостаточный HTML) — в
[`examples/reports/`](examples/reports/):

- `nextjs-nebula-board-deterministic.{json,md,html}` и
  `nextjs-nebula-board-ai.{json,html}`;
- `cpp-imgui-pulsedeck-deterministic.{json,md,html}` и
  `cpp-imgui-pulsedeck-ai.{json,html}`.

Детерминированные отчёты демо-проектов дополнительно содержат блок «Проверка
синтаксиса, сборки и компиляции»: для Next.js — частично (JSON и JS-синтаксис
пройдены, TypeScript/сборка пропущены без `node_modules`), для C++/ImGui —
полная конфигурация и сборка CMake пройдены.

AI-ответы вариативны: сохранённые JSON и HTML — результаты разных реальных
вызовов. Для `nextjs-nebula-board` JSON-прогон дал **33.33%** (3 present,
1 missing, 5 unclear), HTML-прогон — **44.44%** (4 present, 1 missing,
4 unclear); для `cpp-imgui-pulsedeck` JSON — **66.67%** (6 present, 3 unclear),
HTML-прогон после обновления — **66.67%** (ранее отдельный прогон давал
**77.78%**, 2 unclear). Все варианты честно показывают, что без уточнений
проект передавать нельзя. Ключи API в отчёты не попадают.

```bash
# Next.js: запутанный роутинг, слабое SEO, код без комментариев
python3 scripts/analyze-repo.py examples/projects/nextjs-nebula-board --mode deterministic
python3 scripts/analyze-repo.py examples/projects/nextjs-nebula-board \
    --mode ai --provider deepseek --output examples/reports/nextjs-nebula-board-ai.html

# C++/Dear ImGui: нативный системный монитор
python3 scripts/analyze-repo.py examples/projects/cpp-imgui-pulsedeck --mode deterministic --output report.html
python3 scripts/analyze-repo.py examples/projects/cpp-imgui-pulsedeck --mode ai --provider deepseek

# Исходники C++-ядра и тестов собираются и проходят без GUI-зависимостей:
# g++ -std=c++20 -Iinclude tests/*.cpp src/metrics.cpp src/sampler.cpp \
#     src/platform/*.cpp src/util/*.cpp -pthread -o pulsedeck_tests && ./pulsedeck_tests
```

## Демонстрационные сценарии

| Пример | Команда | Результат (детерминированный режим) |
|---|---|---|
| Полный комплект | `handover analyze --input assets/examples/full.json --mode deterministic` | 9/9 present, **100%**, «Комплект готов к передаче» |
| Неполный: без инструкции и тестов (кейс 02) | `handover analyze --input assets/examples/partial-no-install-tests.json --mode deterministic` | 7 present, 2 missing (`install_run`, `testing`), **77.78%**, «Нужна доработка» |
| + добавили инструкцию запуска | `handover analyze --input assets/examples/partial-with-install.json --mode deterministic` | 8 present, 1 missing (`testing`), **88.89%** |
| + добавили инструкцию и тесты | `handover analyze --input assets/examples/partial-with-install-and-tests.json --mode deterministic` | 9 present, **100%**, «Комплект готов к передаче» |
| Неоднозначный комплект (непонятное содержимое) | `handover analyze --input assets/examples/unclear.json --mode deterministic` | 9 unclear, **0%**, «Нужны уточнения» |
| Минимальный неполный комплект | `handover analyze --input assets/examples/incomplete.json --mode deterministic` | 1 present, 8 missing, **11.111…%**, «Требуется существенная доработка» |

Файлы `full.json`, `incomplete.json`, `unclear.json` синхронизированы с
`handover example` и `handover_core::demo` (проверяется тестами). Комплекты
`partial-*.json` — демонстрация кейса 02 «без инструкции и тестов» и
изменения отчёта после добавления недостающих материалов (проверяется
тестом `case_demo_shows_progress_after_adding_install_and_tests`).

### Сценарий показа жюри (кейс 02) — Desktop, 2–3 минуты

1. **Полный комплект:** «Новый анализ» → название `Atlas CRM API` → в поле
   «Папка проекта» вставьте `assets/demo-project` и нажмите «Загрузить
   документы из папки» — загрузятся `README.md`, `KNOWN_ISSUES.md`,
   `ROADMAP.md` (без инструкции запуска и тестов) → «Запустить анализ».
   Отчёт: **77.78%**, 7 present, 2 missing (критические: «Инструкция установки
   и запуска» и «Результаты тестирования»). Раскройте карточку — видны
   причина, обнаруженная проблема, последствия, рекомендация и подтверждение.
2. **Добавляем инструкцию:** «Новый анализ» → «Выбрать файлы» →
   `assets/demo-add/INSTALL.md` (или вставьте путь к файлу в диалоге) →
   «Запустить анализ». Отчёт: **88.89%**, `install_run` стал `present`,
   остался missing только `testing`; рекомендация по инструкции исчезла.
3. **Добавляем тесты:** «Выбрать файлы» → `assets/demo-add/TESTING.md` →
   «Запустить анализ». Отчёт: **100%**, 9/9 present, «Комплект готов к
   передаче».
4. **Непонятное содержимое:** удалите документы и загрузите папку
   `assets/demo-vague` (README проекта PixelBoard с общими фразами) →
   «Запустить анализ». Отчёт: **0%**, 9 `unclear`, «Нужны уточнения» — ни один
   пункт не `present`, но и не `missing`: сведения упомянуты без конкретики.
5. **AI-режим (опционально):** в «Настройках» выберите провайдера (DeepSeek,
   OpenAI, Anthropic, Gemini, OpenRouter, Groq, Mistral или xAI), вставьте свой
   ключ → «Сохранить ключ» → повторите шаг 1–4; в шапке отчёта появится
   `AI-анализ · <провайдер> / <модель>`. Без ключа тот же сценарий полностью
   работает офлайн в детерминированном режиме — AI для демо не обязателен.
6. **Экспорт для жюри:** формат HTML уже выбран по умолчанию → «Экспорт
   отчёта» → готовый самодостаточный файл (примеры — в `examples/reports/`).

Тот же сценарий из терминала — командами из таблицы выше, скриптом
`./scripts/demo.sh` или `python3 scripts/analyze-repo.py . --mode deterministic`
для анализа документации любого репозитория.

## Тесты, форматирование и статический анализ

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

- 119 автоматических тестов: Core (53), AI (30), CLI (21), Desktop (5),
  Platform (10).
- Тесты **не обращаются** к реальным AI-сервисам: используется локальный mock
  HTTP-сервер (OpenAI-совместимый и Anthropic Messages API), проверяются
  резервный режим, ошибки, тайм-ауты, сетевая граница и отсутствие утечки
  ключа. CLI-тесты запускают бинарник в изолированном временном каталоге и
  очищают переменные окружения всех провайдеров, поэтому наличие `.env` или
  ключей в окружении разработчика не приведёт к платным запросам при
  `cargo test`.
- Тесты CLI запускают собранный бинарник и сравнивают его JSON-отчёт с
  результатом Core Engine (тот же движок вызывает Desktop).
- Подробное описание покрытия — в `TECHNICAL_ARCHITECTURE.md` §11.

## Сборка приложения

```bash
# Debug-сборка всех крейтов
cargo build --workspace

# Release-сборка CLI и Desktop
cargo build --release -p handover-cli -p handover-desktop

# Бинарники:
#   target/release/handover
#   target/release/handover-desktop
#   (на Windows: handover.exe, handover-desktop.exe)
```

## Кроссплатформенность и CI

`.github/workflows/ci.yml` выполняет:

- `cargo fmt --all -- --check` и `cargo clippy --workspace --all-targets -- -D warnings` (Ubuntu);
- проверку синтаксиса `install.sh` (`bash -n`) на Unix и `install.ps1`
  через **Windows PowerShell 5.1** (Parser + проверка наличия UTF-8 BOM) на
  Windows — именно отсутствие BOM ломало кириллицу в PowerShell 5.1;
- `cargo build --workspace --all-targets` и `cargo test --workspace` на
  **Ubuntu, Windows и macOS** (с установкой системных зависимостей на Linux);
- все GitHub Actions закреплены по полному SHA коммита (защита от подмены
  тегов); SHA `dtolnay/rust-toolchain` обновляется вручную при выходе нового
  stable (список SHA — в шапке workflow).

Статус проверки:

- **Linux (Kali, rustc 1.100.1):** сборка, 119 тестов, fmt, clippy, запуск
  Desktop под Xvfb и ручной сценарий — проверены локально. `./install.sh`
  проверен полностью (release-сборка, установка в `~/.local/bin`, ярлык в
  меню, `handover --version`). Ввод, сохранение и удаление API-ключа в
  «Настройках» проверены под Xvfb (файл `credentials.json` создаётся с
  правами `600`). Реальный вызов DeepSeek API проверен вручную на всех трёх
  примерах: `mode = "ai"`, `fallback_used = false`, все результаты получены
  от модели, ключ не попал в отчёт и stderr.
- **Windows:** `install.ps1` (UTF-8 с BOM) и `install.cmd` обновлены:
  ярлык на рабочем столе и в меню «Пуск», автозапуск Desktop, проверка CLI,
  уведомление Explorer об изменении PATH. Локально на Windows скрипт не
  запускался (в этой среде нет Windows); синтаксис проверен через PowerShell
  Parser, в CI синтаксис и BOM проверяются под Windows PowerShell 5.1.
- **Windows и macOS:** подготовлены платформенные модули путей, нативные
  диалоги и CI-матрица; локальный запуск на этих ОС не выполнялся, поэтому
  до получения зелёного CI его нельзя считать подтверждённым.

## Безопасность

- **Проверка сборки — отдельная явная операция:** обычный анализ материалов
  не исполняет пользовательский код. `handover verify` / `--project-dir` /
  Desktop-чекбокс запускают только фиксированный список команд сборки и
  синтаксиса (без shell), с тайм-аутом, ограничением вывода и удалением
  API-ключей провайдеров из окружения; ошибки попадают в отчёт, а не скрываются.
- Приложение не поставляет встроенный/общий API-ключ: каждый пользователь
  использует свой ключ выбранного провайдера (BYOK) либо детерминированный
  режим. В репозитории и бинарниках ключа нет; CI-скрипт
  `scripts/check-secrets.sh` проверяет, что `.env`, `credentials.json` и
  значения, похожие на ключи, не попали в git. Ключи разных провайдеров
  хранятся раздельно; удаление ключа одного провайдера не затрагивает другие.
- Секреты не хранятся в репозитории (`.env` игнорируется, есть только
  `.env.example`; `credentials.json` лежит вне репозитория в каталоге
  конфигурации пользователя).
- Введённый в Desktop API-ключ хранится в `credentials.json` (на Unix —
  `0600`, атомарная запись через временный файл), после сохранения не
  отображается в интерфейсе и не пишется в `settings.json`. Ключ не
  включается в отчёты, экспорт и логи; `Debug` конфигурации AI, клиента и
  `StoredCredentials` маскирует ключ.
- Без ключа приложение полностью работоспособно в детерминированном режиме.
- Загруженные материалы не исполняются; поддерживаются только текстовые
  файлы, размеры ограничены.
- Содержимое материалов считается недоверенным: системный промпт запрещает
  модели выполнять инструкции из документов, менять роль или придумывать
  факты; ответ AI проверяется по контракту до включения в отчёт.
- **Сетевая граница AI-клиента:** только `https` (либо `http` строго к
  `localhost`/loopback), запрет логина/пароля/query/fragment в URL; редиректы
  отключены, чтобы запрос с `Authorization: Bearer` не ушёл на другой адрес;
  тела ответов читаются потоково с лимитом 512 КиБ (успех) и 8 КиБ (ошибка)
  и прерываются сразу при превышении; имя модели из ответа обрезается до 100
  символов.
- Ошибки сети обрабатываются тайм-аутами и ограниченными повторами
  (для 429/503 учитывается `Retry-After`, но не более 30 с); при сбое
  используется детерминированный резерв.
- Импорт папки в Desktop не падает из-за нечитаемого вложенного каталога:
  такой каталог пропускается с предупреждением, остальные документы
  добавляются.

## Документация

- [`DESIGN_INTEGRATION.md`](DESIGN_INTEGRATION.md) — разбор ZIP-архива
  дизайнера, сохранённые компоненты, адаптация под Rust, что реализовано.
- [`TECHNICAL_ARCHITECTURE.md`](TECHNICAL_ARCHITECTURE.md) — архитектура
  крейтов, алгоритмы, AI-контракт, режимы, безопасность, тесты, CI.
- [`tests/README.md`](tests/README.md) — где находятся тесты.
- `examples/projects/` и `examples/reports/` — крупные демо-проекты
  (Next.js и C++/Dear ImGui) и готовые отчёты по ним.

## Лицензия

MIT (см. `LICENSE`). Шрифт DejaVu Sans распространяется по собственной
свободной лицензии — см. `assets/fonts/DejaVuSans-LICENSE.txt`.
