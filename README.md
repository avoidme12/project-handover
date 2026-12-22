# Handover AI

**Handover AI** — инструмент для передачи программных проектов новой команде.
Он анализирует комплект материалов проекта (README, инструкции, отчёты о
тестах, списки ошибок, планы и т. д.) и оценивает его готовность к передаче:
для каждого пункта чек-листа показывает **статус, причину, обнаруженную
проблему, последствия, рекомендацию, приоритет и подтверждение из материалов**.

Один Core Engine — два интерфейса: кроссплатформенный CLI `handover` и
Desktop-приложение на Rust/egui. Оба используют одну и ту же бизнес-логику,
чек-лист, формулу оценки и экспорт отчётов, поэтому результаты совпадают.

![Экран «Новый анализ»](docs/screenshots/01-new-analysis.png)

| Отчёт (детерминированный режим) | Отчёт (DeepSeek AI) | Настройки |
|---|---|---|
| ![Отчёт](docs/screenshots/02-report.png) | ![Отчёт DeepSeek AI](docs/screenshots/04-report-deepseek-ai.png) | ![Настройки](docs/screenshots/03-settings.png) |

## Быстрый старт за 60 секунд (Linux)

```bash
cd /home/kali/project-handover
source "$HOME/.cargo/env"        # если команда cargo ещё не найдена
cargo run -p handover-desktop    # первая сборка ~1 минута, затем откроется окно
```

1. В окне нажмите **«Открыть TaskFlow API»** — загрузятся два демо-документа
   (или введите название проекта и добавьте свои файлы/папку).
2. Нажмите **«Запустить анализ»**. Если в корне есть `.env` с
   `DEEPSEEK_API_KEY`, используется DeepSeek AI (обычно 5–30 секунд); без
   ключа — детерминированный режим (мгновенно). Фактический режим всегда
   указан в шапке отчёта.
3. В отчёте: фильтры по статусу/приоритету, клик по карточке раскрывает
   причину, обнаруженную проблему, последствия, рекомендацию и подтверждение.
   Формат экспорта (Markdown/JSON/TXT) выбирается рядом с кнопкой
   **«Экспорт отчёта»**.
4. **«Настройки»** — режим анализа по умолчанию и проверка наличия ключа
   (сам ключ в интерфейсе не показывается).

Проверка трёх демо-примеров из терминала:

```bash
./target/debug/handover analyze --input assets/examples/full.json --mode deterministic
./target/debug/handover analyze --input assets/examples/incomplete.json --mode deterministic
./target/debug/handover analyze --input assets/examples/unclear.json --mode deterministic
```

Ожидаемый результат: `full.json` — 100% (9/9 present), `incomplete.json` —
11.11% (1 present, 8 missing), `unclear.json` — 0% (9 unclear).

## Возможности

- **Объяснимая проверка** 9 категорий: цель проекта, текущий статус, исходный
  код, зависимости, инструкция установки и запуска, результаты тестирования,
  известные ошибки, незавершённые задачи, дальнейшие шаги.
- **Проверка содержимого, а не только наличия файлов:** детерминированный
  анализатор разбивает материалы на разделы, ищет смысловые признаки,
  оговорки и противоречия, приводит цитаты-подтверждения.
- **DeepSeek AI** (OpenAI-совместимый API) для смысловой оценки материалов
  с защитой от prompt injection и строгой валидацией JSON-ответа.
- **Детерминированный резервный режим:** если ключа нет, DeepSeek недоступен
  или вернул некорректный ответ, формируется полноценный отчёт; его
  фактический режим всегда виден пользователю.
- **Точная формула готовности** без округления промежуточных значений:
  `Σ весов present / Σ весов всех пунктов × 100%` (по умолчанию веса равны 1).
- **Экспорт** отчёта в JSON, Markdown и TXT (CLI и Desktop).
- **Desktop:** анализ в фоновом потоке (UI не блокируется), выбор файлов и
  папок, drag-and-drop, ручной ввод, просмотр содержимого материалов,
  удаление, фильтры, раскрытие пунктов, повторный анализ, настройки.
- **Безопасность:** ключ не хранится в репозитории, не показывается в UI, не
  попадает в отчёты и логи; лимиты размеров; пользовательский код не
  исполняется.
- **Кроссплатформенность:** Windows, Linux, macOS (CI-матрица сборки и тестов).

> Готовность — это оценка **комплектности передаваемых материалов**.
> Она не гарантирует качество проекта.

## Структура репозитория

```
project-handover/
├── Cargo.toml / Cargo.lock        # Cargo Workspace (5 крейтов)
├── crates/
│   ├── core/                      # handover-core: модели, чек-лист, checker, analyzer, report, demo
│   ├── ai/                        # handover-ai: DeepSeek-клиент, промпты, разбор JSON
│   ├── cli/                       # handover-cli: бинарник `handover`
│   ├── desktop/                   # handover-desktop: egui/eframe UI (сохранённый дизайн)
│   └── platform/                  # handover-platform: пути ОС и settings.json
├── assets/
│   ├── examples/                  # full.json, incomplete.json, unclear.json
│   └── fonts/                     # DejaVuSans.ttf (fallback для символов дизайна)
├── docs/screenshots/              # реальные скриншоты Desktop
├── tests/README.md                # где лежат тесты
├── .github/workflows/ci.yml       # fmt, clippy, build и тесты на Linux/Windows/macOS
├── .env.example                   # шаблон окружения (без секретов)
├── DESIGN_INTEGRATION.md          # что было в ZIP дизайнера и как это интегрировано
├── TECHNICAL_ARCHITECTURE.md      # архитектура, алгоритмы, безопасность, тесты
├── project-handover.zip           # исходный архив дизайнера (сохранён без изменений)
└── README.md
```

## Требования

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

## Настройка окружения и API-ключ

Скопируйте шаблон и при необходимости заполните ключ:

```bash
cp .env.example .env
```

`.env`:

```dotenv
DEEPSEEK_API_KEY=ваш_ключ_DeepSeek
# Необязательно:
# DEEPSEEK_BASE_URL=https://api.deepseek.com
# DEEPSEEK_MODEL=deepseek-chat
# DEEPSEEK_TIMEOUT_SECS=60
# DEEPSEEK_MAX_RETRIES=2
```

- Ключ берётся из `DEEPSEEK_API_KEY` (переменная окружения или `.env` в
  рабочем каталоге / его родителях).
- **Никогда не коммитьте `.env`** — он в `.gitignore`. В репозитории есть
  только `.env.example` с пустым значением.
- Без ключа всё работает в детерминированном режиме; Desktop и CLI показывают
  фактический режим анализа.
- Ключ не отображается в Desktop, не сохраняется в `settings.json`, не
  попадает в отчёты, экспорт и логи.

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

# Экспорт в Markdown или TXT (формат определяется расширением)
handover analyze --input assets/examples/unclear.json \
    --mode deterministic --output report.md
handover analyze --input assets/examples/full.json --output report.txt

# Принудительный формат и вывод в stdout
handover analyze --input assets/examples/full.json --mode deterministic --format json

# Режим DeepSeek AI; при недоступности — детерминированный резерв
handover analyze --input assets/examples/full.json --mode ai --format markdown

# Чек-лист (text, markdown, json)
handover checklist
handover checklist --format markdown
handover checklist --format json

# Демонстрационные проекты
handover example --type full
handover example --type incomplete --output my-incomplete.json
handover example --type unclear
```

Параметры `analyze`:

| Флаг | Описание |
|---|---|
| `--input FILE` | JSON-файл проекта (обязателен) |
| `--output FILE` | файл отчёта (`.json`, `.md`, `.txt`) или `-` для stdout |
| `--format text\|markdown\|json` | формат; по умолчанию — по расширению `--output`, иначе `text` |
| `--mode auto\|deterministic\|ai` | режим анализа; по умолчанию — из пользовательских настроек, иначе `auto` |

Поведение режимов:

- `deterministic` — только локальная проверка, без сети;
- `auto` — DeepSeek, если задан `DEEPSEEK_API_KEY`, иначе детерминированный режим;
- `ai` — DeepSeek; если ключа нет или сервис недоступен/вернул некорректный
  ответ, формируется отчёт в **резервном детерминированном режиме**
  (`mode = "ai_fallback"`), код выхода 0.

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

```bash
cargo run -p handover-desktop
```

Или release-сборка:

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
   «Повторить анализ» перезапускает проверку. Рядом с кнопкой «Экспорт отчёта»
   выбирается формат (Markdown, JSON, TXT): формат определяет имя файла и
   фильтр в диалоге, а если ввести другое поддерживаемое расширение — оно
   имеет приоритет.
4. **Настройки:** режим анализа по умолчанию (общий с CLI), наличие
   `DEEPSEEK_API_KEY` (без показа ключа), путь к `settings.json`.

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

## Демонстрационные сценарии

| Пример | Команда | Результат (детерминированный режим) |
|---|---|---|
| Полный комплект | `handover analyze --input assets/examples/full.json --mode deterministic` | 9/9 present, **100%**, «Комплект готов к передаче» |
| Неполный комплект | `handover analyze --input assets/examples/incomplete.json --mode deterministic` | 1 present, 8 missing, **11.111…%**, «Требуется существенная доработка» |
| Неоднозначный комплект | `handover analyze --input assets/examples/unclear.json --mode deterministic` | 9 unclear, **0%**, «Нужны уточнения» |

Файлы в `assets/examples/` синхронизированы с `handover example` и
`handover_core::demo` (проверяется тестами).

## Тесты, форматирование и статический анализ

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

- 68 автоматических тестов: Core (31), AI (16), CLI (13), Desktop (3),
  Platform (5).
- Реальные запросы к DeepSeek в тестах **не выполняются**: используется
  локальный mock HTTP-сервер, а также проверяются резервный режим, ошибки,
  тайм-ауты и отсутствие утечки ключа. CLI-тесты запускают бинарник в
  изолированном временном каталоге, поэтому даже наличие `.env` с реальным
  ключом в корне репозитория не приведёт к платным запросам при `cargo test`.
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
- `cargo build --workspace --all-targets` и `cargo test --workspace` на
  **Ubuntu, Windows и macOS** (с установкой системных зависимостей на Linux).

Статус проверки:

- **Linux (Kali, rustc 1.100.1):** сборка, 68 тестов, fmt, clippy, запуск
  Desktop под Xvfb и ручной сценарий — проверены локально. Реальный вызов
  DeepSeek API проверен вручную на всех трёх примерах: `mode = "ai"`,
  `fallback_used = false`, все результаты получены от модели, ключ не попал
  в отчёт и stderr (ключ передавался только через окружение и в репозитории
  не хранится).
- **Windows и macOS:** подготовлены платформенные модули путей, нативные
  диалоги и CI-матрица; локальный запуск на этих ОС не выполнялся, поэтому
  до получения зелёного CI его нельзя считать подтверждённым.

## Безопасность

- Секреты не хранятся в репозитории (`.env` игнорируется, есть только
  `.env.example`).
- API-ключ не включается в отчёты, экспорт, настройки, UI и логи; `Debug`
  конфигурации AI маскирует ключ.
- Загруженные материалы не исполняются; поддерживаются только текстовые
  файлы, размеры ограничены.
- Содержимое материалов считается недоверенным: системный промпт запрещает
  модели выполнять инструкции из документов, менять роль или придумывать
  факты; ответ AI проверяется по контракту до включения в отчёт.
- Ошибки сети обрабатываются тайм-аутами и ограниченными повторами; при
  сбое используется детерминированный резерв.

## Документация

- [`DESIGN_INTEGRATION.md`](DESIGN_INTEGRATION.md) — разбор ZIP-архива
  дизайнера, сохранённые компоненты, адаптация под Rust, что реализовано.
- [`TECHNICAL_ARCHITECTURE.md`](TECHNICAL_ARCHITECTURE.md) — архитектура
  крейтов, алгоритмы, AI-контракт, режимы, безопасность, тесты, CI.
- [`tests/README.md`](tests/README.md) — где находятся тесты.

## Лицензия

MIT (см. `LICENSE`). Шрифт DejaVu Sans распространяется по собственной
свободной лицензии — см. `assets/fonts/DejaVuSans-LICENSE.txt`.
