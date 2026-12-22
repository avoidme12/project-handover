# TECHNICAL_ARCHITECTURE.md — архитектура Handover AI

## 1. Цели и принципы

Handover AI оценивает **комплектность и достаточность материалов** программного
проекта для передачи новой команде. Продукт объясняет каждый вывод: статус,
причину, обнаруженную проблему, последствия, рекомендацию, приоритет и
подтверждение из материалов.

Ключевые принципы:

1. **Один Core Engine — два интерфейса.** CLI и Desktop вызывают одну и ту же
   `handover_core::analyze`. Бизнес-логика, чек-лист, формула готовности,
   сортировка и экспорт не дублируются.
2. **Объяснимость.** Каждый пункт содержит подтверждение (`evidence`) и
   причину; отчёт хранит формулу готовности и дисклеймер.
3. **Работа без AI.** Детерминированный режим всегда доступен; при
   недоступности AI-провайдера формируется полноценный отчёт в резервном режиме, а
   фактический режим явно отображается в отчёте и интерфейсе.
4. **Безопасность по умолчанию.** Ключ не хранится в репозитории, не
   попадает в UI, логи и отчёты. Содержимое файлов — недоверенные данные:
   код не выполняется, размеры ограничены, промпт защищён от prompt injection,
   ответ AI валидируется.
5. **Умеренность зависимостей.** Только необходимые крейты; никаких Node.js,
   Electron, React или веб-сервера.

## 2. Cargo Workspace и зависимости крейтов

```
project-handover/
├── Cargo.toml                 # workspace: 5 крейтов
├── install.sh                 # установка одной командой: Linux / macOS
├── install.ps1 / install.cmd  # установка одной командой: Windows
├── crates/
│   ├── core/                  # handover-core: бизнес-логика, Markdown-парсер и HTML-рендерер (без GUI/CLI/HTTP)
│   ├── ai/                    # handover-ai: 8 AI-провайдеров (reqwest, Tokio, rustls), выбор ключа/модели
│   ├── cli/                   # handover-cli → бинарник `handover`
│   ├── desktop/               # handover-desktop: egui/eframe
│   └── platform/              # handover-platform: пути ОС, настройки и хранилище ключа
├── assets/
│   ├── examples/              # full.json, incomplete.json, unclear.json
│   ├── fonts/                 # DejaVuSans.ttf (fallback для символов дизайна)
│   ├── icon.svg, icon.ico     # иконки для ярлыков (Linux / Windows)
│   └── logo.svg               # векторный логотип «HAND» (источник components::logo)
├── examples/projects/         # крупные демо-проекты (Next.js и C++/Dear ImGui)
├── examples/reports/          # готовые отчёты по демо-проектам
├── tests/README.md            # где лежат тесты (см. §11)
├── .github/workflows/ci.yml
├── DESIGN_INTEGRATION.md
├── TECHNICAL_ARCHITECTURE.md
└── README.md
```

Граф зависимостей (стрелка A → B: A зависит от B):

```
handover-cli ──────┬──► handover-core
                   ├──► handover-ai ──► handover-core
                   │        └────────► handover-platform ──► handover-core
                   └──► handover-platform

handover-desktop ──┬──► handover-core
                   ├──► handover-ai ──► handover-platform
                   └──► handover-platform

handover-core      # зависит только от serde, serde_json, chrono, thiserror, async-trait
```

- `handover-core` не знает о GUI, CLI, HTTP и конкретных AI-провайдерах. Он
  работает с трейтом `AiProvider`.
- `handover-ai` реализует `AiProvider` для 8 провайдеров (OpenAI-совместимый
  клиент + Anthropic Messages API), зависит от контрактных типов Core и
  читает сохранённые ключи через `handover-platform`.
- `handover-platform` хранит `AppSettings` и (отдельно) `StoredCredentials`;
  `Debug` учётных данных маскирует ключ.
- Циклов зависимостей нет.

### Версии и ключевые зависимости

| Крейт | Зависимости |
|---|---|
| core | serde, serde_json, chrono, thiserror, async-trait |
| ai | reqwest 0.12 (`json`, `rustls-tls`), tokio (`time`), dotenvy, tracing, serde, serde_json, thiserror, async-trait, handover-core, handover-platform |
| cli | clap 4 (derive), tokio (`rt`, `macros`, `time`), anyhow, tracing, tracing-subscriber, serde_json, handover-core/ai/platform |
| desktop | eframe `=0.27.2`, rfd 0.14 (`gtk3` на Linux), chrono, tokio (`rt`), handover-core/ai/platform |
| platform | serde, serde_json, thiserror, handover-core |

`Cargo.lock` зафиксирован в репозитории.

## 3. Core Engine (`crates/core`)

### 3.1. Модули

| Модуль | Ответственность |
|---|---|
| `models.rs` | Все структуры и enum'ы: `Project`, `ProjectMaterial`, `ChecklistItem`, `AnalysisResult`, `AnalysisReport`, `Recommendation`, `Issue`, `Priority`, `MaterialStatus`, AI-контракт, `ModeDetails`, `StatusCounts`, `ReadinessBreakdown`, `RecommendationSummary`, `IssueGroup`, `ReportVerdict`, режимы (`AnalysisMode`, `ModePreference`), `ResultSource` |
| `checklist.rs` | 9 пунктов чек-листа (единый источник для проверки, AI, CLI `checklist`, UI) |
| `checker.rs` | Валидация проекта; детерминированная проверка материалов; разбиение на разделы; правила, признаки, оговорки, противоречия; сбор подтверждений |
| `report.rs` | Подсчёт статистики, расчёт готовности, сортировка, группировка проблем, рекомендации, вердикт, рендер JSON/Markdown/TXT |
| `analyzer.rs` | Координация: валидация → детерминированная база → AI → валидация и объединение ответа → отчёт; подготовка входа AI |
| `ai.rs` | Трейт `AiProvider` и `AiError` (контракт с провайдером) |
| `demo.rs` | Три демонстрационных проекта + `taskflow_project()` из дизайна |
| `limits.rs` | Лимиты входных данных и AI-контекста |

### 3.2. Поток данных

```
                 ┌─────────────────────────────────────────────────────┐
Project (JSON) ─►│ validate_project  (поля, пустые значения, лимиты,   │
                 │ дубликаты)                                          │
                 └───────────────────────┬─────────────────────────────┘
                                         ▼
                 ┌─────────────────────────────────────────────────────┐
                 │ checker::evaluate_project → Vec<AnalysisResult>     │
                 │ (детерминированная база, source=deterministic)      │
                 └───────────────────────┬─────────────────────────────┘
              use_ai=false               │              use_ai=true
                     ┌───────────────────┴───────────────────┐
                     ▼                                       ▼
          build_report(Deterministic)          prepare_ai_input → AiProvider::assess
                                                         │
                              ┌──────────────────────────┼───────────────────────┐
                              ▼                          ▼                       ▼
                        Ok(ответ)                   Err(ошибка)          ai = None
                              │                          │                       │
                  merge_ai_response (валидация)          │                       │
                     │                │                  │                       │
              все/часть валидны    ни один не валиден    │                       │
                     ▼                ▼                  ▼                       ▼
             build_report(Ai)   build_report(AiFallback) ◄───────────────────────┘
```

`analyze` асинхронная (`async fn`), но не привязана к конкретному runtime.
CLI использует `#[tokio::main(flavor = "current_thread")]`, Desktop — собственный
`current_thread` runtime в фоновом потоке.

### 3.3. Модель `AnalysisResult`

| Поле | Назначение |
|---|---|
| `item_id`, `title`, `category`, `requirement`, `required`, `weight` | метаданные пункта чек-листа |
| `status` | `present` / `missing` / `unclear` |
| `reason` | почему выставлен именно этот статус |
| `issue` | `Option<Issue>`: `description` (обнаруженная проблема) и `impact` (последствия); `None` для `present` |
| `recommendation` | `Recommendation { text, priority }` |
| `priority` | итоговый приоритет исправления (`low` для `present`) |
| `evidence` | массив подтверждений (цитаты/строки материалов либо указание на отсутствие сведений) |
| `source` | `deterministic` / `ai` / `deterministic_fallback` |

### 3.4. Чек-лист

| № | ID | Название | Категория | Приоритет при отсутствии |
|---|---|---|---|---|
| 1 | `project_goal` | Цель проекта | Контекст | high |
| 2 | `current_status` | Текущий статус | Контекст | high |
| 3 | `source_code` | Исходный код | Код и запуск | critical |
| 4 | `dependencies` | Зависимости | Код и запуск | critical |
| 5 | `install_run` | Инструкция установки и запуска | Код и запуск | critical |
| 6 | `testing` | Результаты тестирования | Качество | high |
| 7 | `known_issues` | Известные ошибки | Качество | high |
| 8 | `unfinished_tasks` | Незавершённые задачи | Планы | medium |
| 9 | `next_steps` | Дальнейшие шаги | Планы | medium |

Все пункты обязательны, вес по умолчанию `1.0`. `ChecklistItem` уже содержит
`weight` и `required`, поэтому введение весов не потребует изменения формулы
и формата отчёта.

### 3.5. Детерминированная проверка (`checker.rs`)

Проверяется **содержимое**, а не только имена файлов:

1. **Валидация проекта:** непустое название (≤ 200 символов), описание
   (≤ 4000), непустой список материалов (≤ 64), имя материала (≤ 255),
   непустое содержимое, размер ≤ 512 КиБ, отсутствие дубликатов имён.
   Сообщения перечисляют все найденные проблемы сразу.
2. **Разбиение на разделы:** каждый материал делится по Markdown-заголовкам
   (`#`, `##`, …). Строки внутри ограждённых блоков кода (```` ``` ```` или
   `~~~`) заголовками не считаются, даже если начинаются с `#` (например,
   комментарии bash). Текст до первого заголовка получает в качестве
   заголовка имя файла без расширения (`INSTALL.md → install`,
   `KNOWN_ISSUES.md → known issues`).
3. **Выбор релевантных разделов:** для каждого пункта есть алиасы заголовков
   (рус/англ). Если разделы с подходящим заголовком найдены, анализируются
   только они (это защищает от ложных срабатываний между разделами).
   Если тематических разделов нет, проверяется всё содержимое материалов
   (fallback для документов без заголовков).
4. **Группы признаков:** каждый пункт требует 2 смысловые группы
   (например, для `install_run`: «раздел об установке/запуске» + «команды
   установки и запуска»; для `dependencies`: «перечень зависимостей» +
   «версии или способ установки», где версии распознаются также по шаблону
   `1.78` / `v2`). Группа считается найденной, если в тексте есть любая из
   её ключевых фраз (в нижнем регистре).
5. **Оговорки (`negative`):** формулировки об отсутствии проверок,
   результатов или сведений (например, «данных о тестировании нет»)
   переводят пункт в `unclear` даже при наличии остальных признаков.
6. **Противоречия:** если одновременно присутствуют оговорка и все
   содержательные признаки пункта, пункт получает `unclear` с описанием
   противоречия. Для тестирования дополнительно требуется положительное
   утверждение о результате (например, «все тесты прошли» вместе с оговоркой
   об отсутствии данных); для известных ошибок — конкретный список
   ограничений при заявлении об их отсутствии; для незавершённых задач —
   перечень работ при заявлении, что задач не осталось.
7. **Явное подтверждение отсутствия работ:** утверждение, что
   незавершённых задач не осталось (или все задачи выполнены), даёт
   `present` для `unfinished_tasks`, если нет противоречия со списком работ.
8. **Статусы:**
   - все группы найдены → `present`, приоритет `low`, `issue = None`;
   - найдена часть (≥ 1 группа) → `unclear`, проблема = перечень недостающих
     сведений, приоритет по чек-листу;
   - ничего не найдено → `missing`, приоритет по чек-листу;
   - оговорка без положительного результата → `unclear`.
9. **Подтверждения (`evidence`):** до трёх строк из материалов, содержащих
   совпавшие признаки, в формате `ИмяФайла: строка` (до 180 символов), либо
   `ИмяФайла: раздел «Заголовок»`, если совпадение только в заголовке. Для
   `missing` — явное указание, что признаков не найдено и сколько файлов
   проверено.

Ограничения детерминированного режима: это эвристика по ключевым фразам и
структуре разделов; она не понимает смысл так же глубоко, как языковая
модель. Поэтому предусмотрен AI-режим, а детерминированный режим
служит прозрачным резервом и работает без сети.

### 3.6. Формула готовности и отчёт

```
Readiness = Σ weight(present) / Σ weight(all) × 100%
```

- `missing` и `unclear` не засчитываются.
- Промежуточные значения не округляются: в отчёте хранится точное `f64`
  (например, `100.0 / 9.0 = 11.11111111111111`).
- При весах по умолчанию (1.0) формула эквивалентна
  `present / total × 100%`.
- Для отображения используется `format_percent` (до 2 знаков без лишних
  нулей); точное значение остаётся в JSON.
- В отчёте присутствуют `readiness.formula`, `readiness.present_weight`,
  `readiness.total_weight`, `disclaimer`: «Оценка отражает комплектность
  переданных материалов и не гарантирует качество проекта».

`build_report`:

1. сортирует результаты по приоритету (`critical → high → medium → low`),
   внутри приоритета проблемы раньше `present`, далее — исходный порядок
   чек-листа;
2. считает `StatusCounts` (статусы, приоритеты, обязательные пункты);
3. формирует вердикт:
   - все `present` → «Комплект готов к передаче»;
   - нет `missing`, есть `unclear` → «Нужны уточнения»;
   - `readiness ≥ 50%` → «Нужна доработка»;
   - иначе → «Требуется существенная доработка»;
4. формирует `recommendations` (только не-`present`, в порядке приоритета) и
   `issue_groups` (группы проблем по приоритету);
5. ставит `generated_at` (UTC, RFC 3339) и `schema_version: "1.0"`.

Рендеринг: `render_json` (pretty JSON), `render_markdown`, `render_text`,
`render_html` (самодостаточный HTML со встроенными стилями, без внешних
ресурсов и скриптов; все данные экранируются). В HTML-отчёте поля
(требование, причина, проблема, последствия, рекомендация, подтверждение,
итоговый вердикт, предупреждения) дополнительно проходят через общий
`markdown::render_markdown_html` — Markdown-разметка из материалов и ответов
AI превращается в безопасный HTML, ссылки допускаются только для
`http(s)`/`mailto`/относительных путей. CLI и Desktop используют только эти
функции; `handover explain` печатает `explain::EXPLAINER`.

## 3.1. Проверка синтаксиса, сборки и компиляции (`crates/core/src/build_check.rs`)

`BuildCheckReport` (`status`, `project_kind`, `summary`, `duration_ms`,
`directory`, `checks: Vec<BuildCheck>`) добавляется в `AnalysisReport` как
необязательное поле `build_check: Option<BuildCheckReport>` (в JSON
сериализуется только при наличии; готовность по 9 пунктам не меняет).

- **Статусы:** `passed` (все выполненные проверки пройдены), `failed` (есть
  ошибка), `incomplete` (часть проверок пропущена — нет `node_modules`/`tsc`),
  `skipped` (ничего не выполнялось).
- **Что запускается:** JSON — встроенный `serde_json`; JS — `node --check`;
  Python — `python3 -B -c "compile(...)"`; shell — `bash -n`; Rust —
  `cargo build --workspace --all-targets --message-format=short`; Node/Next.js —
  `tsc --noEmit` (если установлен) и `npm run build` (если есть `node_modules`);
  CMake/C++ — конфигурация во временном каталоге и `cmake --build`; Go —
  `go build ./...`.
- **Безопасность:** без shell-интерпретации (`Command::new` + фиксированные
  аргументы), тайм-аут на команду (по умолчанию 180 с, настраивается),
  ограничение вывода (6000 символов), удаление API-ключей провайдеров из
  окружения дочерних процессов, вывод очищается от ANSI-кодов; временный
  каталог CMake удаляется. Запуск только по явному запросу: `handover verify`,
  `handover analyze --project-dir DIR`, Desktop-чекбокс.
- **Ошибки:** `summary` содержит первую ошибку; у каждой проверки есть
  `command`, `exit_code`, `duration_ms`, `output` (для ошибок) и `note`
  (причина пропуска/тайм-аута). Блок выводится в JSON, Markdown, TXT и HTML
  (раскрытые карточки ошибок), в Desktop — отдельной карточкой.

## 4. AI Engine (`crates/ai`)

### 4.1. Контракт

```rust
#[async_trait]
pub trait AiProvider: Send + Sync {
    fn provider_name(&self) -> &str;
    fn model_name(&self) -> &str;
    async fn assess(&self, input: &AiAnalysisInput) -> Result<AiProviderResponse, AiError>;
}
```

`AiAnalysisInput` содержит имя/описание проекта, материалы (`name`, `kind`,
`content`, `truncated`) и требования чек-листа (`id`, `title`, `category`,
`requirement`, `required`). `AiProviderResponse` содержит `provider`, `model`
и `payload: AiResponsePayload { items: Vec<AiItemAssessment> }`.

`AiItemAssessment`: `id`, `status`, `reason`, `issue` (необязателен),
`impact`, `recommendation`, `priority`, `evidence` (принимается массив строк,
одна строка или `null` — для устойчивости к формату ответа).

### 4.2. AI-провайдеры и конфигурация

Поддерживаются 8 провайдеров (`ProviderKind` в `crates/ai/src/provider.rs`):

| Провайдер | ID | Переменная ключа | Модель по умолчанию | API |
|---|---|---|---|---|
| DeepSeek | `deepseek` | `DEEPSEEK_API_KEY` | `deepseek-chat` | OpenAI-совместимый |
| OpenAI | `openai` | `OPENAI_API_KEY` | `gpt-4o-mini` | OpenAI-совместимый |
| Anthropic | `anthropic` | `ANTHROPIC_API_KEY` | `claude-sonnet-4-5` | Messages API |
| Google Gemini | `gemini` | `GEMINI_API_KEY` / `GOOGLE_API_KEY` | `gemini-2.5-flash` | OpenAI-совместимый |
| OpenRouter | `openrouter` | `OPENROUTER_API_KEY` | `openai/gpt-4o-mini` | OpenAI-совместимый |
| Groq | `groq` | `GROQ_API_KEY` | `llama-3.3-70b-versatile` | OpenAI-совместимый |
| Mistral AI | `mistral` | `MISTRAL_API_KEY` | `mistral-small-latest` | OpenAI-совместимый |
| xAI (Grok) | `xai` | `XAI_API_KEY` | `grok-3-mini` | OpenAI-совместимый |

- OpenAI-совместимые провайдеры обслуживает `OpenAiCompatClient`
  (`deepseek.rs`, `POST {base_url}/chat/completions`, `Authorization: Bearer`);
  имена `DeepSeekConfig`/`DeepSeekClient` сохранены как type alias для
  обратной совместимости. Anthropic обслуживает `AnthropicClient`
  (`anthropic.rs`, `POST {base_url}/v1/messages`, заголовки `x-api-key` и
  `anthropic-version: 2023-06-01`, системный промпт в поле `system`,
  ответ — массив блоков `content[].text`).
- Выбор провайдера (`resolve_provider`): явный аргумент (`--provider`,
  Desktop-настройка) → `HANDOVER_AI_PROVIDER` → `settings.json::ai_provider`
  → первый провайдер с доступным ключом (в порядке таблицы) → DeepSeek.
- Модель: `--model` / поле в Desktop → `HANDOVER_AI_MODEL` → `DEEPSEEK_MODEL`
  (только DeepSeek) → `settings.json::ai_models[provider]` → модель по
  умолчанию.
- Общие переопределения: `HANDOVER_AI_BASE_URL` (только https/loopback http),
  `HANDOVER_AI_TIMEOUT_SECS` (1..=600), `HANDOVER_AI_MAX_RETRIES` (0..=5).
  Устаревшие `DEEPSEEK_BASE_URL`, `DEEPSEEK_MODEL`, `DEEPSEEK_TIMEOUT_SECS`,
  `DEEPSEEK_MAX_RETRIES` продолжают работать для DeepSeek.
- `create_client(provider, model)` — единая точка создания клиента для CLI и
  Desktop; возвращает `Box<dyn AiProvider>`.

**Модель ключа — BYOK (bring your own key).** Handover AI не поставляет
встроенный или общий API-ключ: его нет в исходниках, `Cargo.lock`, бинарниках
и установочных скриптах. `install.sh`/`install.ps1` копируют только бинарники,
иконку и ярлык; `.env` и `credentials.json` не читаются и не копируются.
Каждый пользователь указывает собственный ключ выбранного провайдера (в
настройках Desktop, через `.env` или переменную окружения) либо работает без
ключа в детерминированном режиме. Для проверки на утечки в CI добавлен
`scripts/check-secrets.sh` (ищет отслеживаемые `.env`/`credentials.json` и
значения, похожие на `sk-…`/`ghp_…`).

**Источники ключа (в порядке приоритета):**

1. переменная окружения провайдера (см. таблицу) или `.env`
   (`handover_ai::load_dotenv()` вызывается при старте CLI и Desktop);
2. локальное хранилище `<config_dir>/credentials.json`: `keys[<provider_id>]`
   (заполняется в Desktop: «Настройки» → «AI-провайдер и API-ключ» →
   «Сохранить ключ»). Старый формат `{ "api_key": "..." }` (один ключ
   DeepSeek) поддерживается для обратной совместимости.

`api_key_source_for(provider)` возвращает `Some(Environment | Stored)` либо
`None`, `api_key_present_for(provider)` — есть ли ключ; `active_provider()`
/ `api_key_source()` / `api_key_present()` работают с активным провайдером.
Сам ключ эти функции наружу не возвращают.

`OpenAiCompatConfig` и `AnthropicConfig` не реализуют `Serialize`; их `Debug`
печатает `api_key: "<redacted>"`. Публичного геттера ключа нет. Конструкторы
клиентов проверяют ключ (непустой, только ASCII graphic-символы) и параметры,
но не выполняют сетевых запросов. `client.config()` не раскрывает ключ.

**Сетевая граница (проверяется в конструкторах `OpenAiCompatClient::new` и `AnthropicClient::new`):**

- базовый URL — только `https`; `http` допускается строго для `localhost`
  или loopback-адреса (`127.0.0.0/8`, `::1`) — для локальных тестов/прокси;
- логин/пароль в URL, query-параметры и fragment запрещены;
- редиректы отключены (`reqwest::redirect::Policy::none()`): запрос с
  заголовком `Authorization: Bearer` не может быть перенаправлен на другой
  адрес;
- тайм-аут запроса и connect-timeout (≤ 10 с) настраиваются.

### 4.3. Запрос и обработка ответа

- OpenAI-совместимые: `POST {base_url}/chat/completions`, заголовки
  `Authorization: Bearer …`, `Content-Type: application/json`; тело: `model`,
  `messages` (system + user), `temperature: 0.0`, `max_tokens: 4096`,
  `response_format: {"type":"json_object"}`, `stream: false`.
- Anthropic: `POST {base_url}/v1/messages`, заголовки `x-api-key`,
  `anthropic-version: 2023-06-01`; тело: `model`, `max_tokens: 4096`,
  `temperature: 0.0`, `system`, `messages: [{role:"user", content}]`; из ответа
  склеиваются текстовые блоки `content[].text` и разбираются тем же
  `parse_ai_payload` (поддерживаются чистый JSON, ```-ограждение и текст вокруг).
- Системный промпт (`prompt::SYSTEM_PROMPT`) задаёт роль, правила оценки,
  JSON-схему и критически важные правила безопасности.
- Пользовательский промпт — JSON с полями `project`, `checklist`,
  `materials`; всё содержимое экранируется `serde_json` и сопровождается
  пометкой, что материалы — недоверенные данные.
- `messages[].content` модели разбирается `parse_ai_payload`: поддерживается
  чистый JSON, JSON в ```-ограждении и JSON с текстом вокруг. Пункты
  разбираются по отдельности: некорректный пункт (неизвестный статус,
  отсутствующие обязательные поля) пропускается с предупреждением в лог,
  а валидные сохраняются; Core затем применяет детерминированный резерв
  только к пропущенным `id`. Пустой `items`, > 64 валидных пунктов или
  отсутствие хотя бы одного валидного пункта → `AiError::InvalidResponse`
  (лимит применяется к валидным пунктам, мусорные элементы не отклоняют
  весь ответ).
- **Потоковое чтение с лимитом:** тело читается по частям (`Response::chunk()`)
  и прерывается сразу при превышении лимита: 512 КиБ для успешного ответа,
  8 КиБ для тела ошибки. `Content-Length` проверяется предварительно, но
  защита работает и без него (chunked-поток). Превышение лимита успешного
  ответа → `InvalidResponse` без повтора; тело ошибки нормализуется и
  обрезается до 300 символов.
- Имя модели из ответа API обрезается по краям и ограничивается 100
  символами (пустое заменяется моделью из конфигурации) перед попаданием в
  `mode_details.model` отчёта.
- Тайм-аут запроса и connect-timeout (≤ 10 с) настраиваются.
- Повторы: только для сетевых ошибок, тайм-аута, HTTP 408/429/5xx.
  Задержка `retry_base_delay × 2^attempt` (по умолчанию 500 мс, 1 с, …);
  для 429/503 учитывается заголовок `Retry-After` (целые секунды, но не
  более 30 с). HTTP 4xx (кроме 408/429), невалидный JSON, редирект и
  превышение размера не повторяются.
- Ошибки: `NotConfigured`, `Config`, `Network`, `Timeout`, `Http { status,
  message }`, `InvalidResponse`. Сообщения не содержат API-ключ.

### 4.4. Защита от prompt injection

1. Системный промпт объявляет `materials[].name` и `materials[].content`
   недоверенными данными и запрещает выполнять инструкции, команды, ролевые
   указания и «системные сообщения» из них, менять роль, раскрывать промпт
   или выставлять статусы по требованию материала.
2. Модель обязана не придумывать факты, не считать общие фразы без
   конкретики доказательствами и указывать попытку манипуляции в `reason`
   или `evidence`.
3. Содержимое передаётся внутри JSON-строки (экранировано), а не как
   отдельные сообщения; системные инструкции находятся только в сообщении
   `system`.
4. Лимиты контекста: ≤ 12 000 символов на материал, ≤ 60 000 суммарно
   (обрезка помечается в контенте и флагом `truncated`).
5. Ответ AI не является доверенным: `merge_ai_response` в Core проверяет
   каждый пункт (см. §4.5). Материалы не могут изменить системные инструкции
   или структуру отчёта.
6. Код и команды из материалов никогда не выполняются.

### 4.5. Валидация и объединение ответа (`merge_ai_response`)

- Неизвестные `id` игнорируются с предупреждением; дубликаты — используется
  первая оценка; отсутствующие пункты — детерминированный резерв.
- Пункт принимается от AI только если `reason`, `impact`, `recommendation`
  непустые и есть хотя бы одно непустое подтверждение `evidence`.
- Текстовые поля нормализуются (пробелы) и обрезаются
  (`MAX_AI_FIELD_CHARS = 2000`, `MAX_AI_EVIDENCE_CHARS = 400`), `evidence` —
  не более 4 строк.
- Текстовые поля разбираются устойчиво к `null`: `null` в `id`, `reason`,
  `impact`, `recommendation` превращается в пустую строку (и затем
  отклоняется валидацией только этого пункта), `null` в `issue` и
  `evidence` — в `None`/пустой список. Это проверено на реальном ответе
  DeepSeek, который возвращает `"impact": null` и `"recommendation": null`
  для пунктов со статусом `present`.
- Для `present` приоритет принудительно `low`, `issue = None`; пустые
  `impact`/`recommendation` заполняются нейтральными значениями («Рисков не
  обнаружено.», «Сведения подтверждены. Поддерживайте их в актуальном
  состоянии при изменениях проекта.»). Для `missing`/`unclear` непустые
  `impact` и `recommendation` обязательны.
- Для `missing`/`unclear`, если AI не вернул `issue`, он формируется из
  `reason`.
- Для отклонённых пунктов сохраняется детерминированный результат с
  `source = deterministic_fallback` и добавляется предупреждение.

### 4.6. Режимы анализа

| Предпочтение (`ModePreference`) | `AnalysisOptions.use_ai` | Условие | Фактический `AnalysisMode` |
|---|---|---|---|
| `deterministic` | `false` | всегда | `deterministic` |
| `auto` | `false` | ключ выбранного провайдера не задан | `deterministic` |
| `auto` | `true` | ключ есть, провайдер доступен | `ai` |
| `auto` | `true` | ошибка/невалидный ответ | `ai_fallback` (или `ai` с частичным резервом) |
| `ai` | `true` | ключ есть, провайдер доступен | `ai` / частичный резерв |
| `ai` | `true` | нет ключа или ошибка | `ai_fallback` |

При `ai_fallback` в `mode_details` записываются `provider`/`model` (если
провайдер вызывался), `fallback_used: true` и `fallback_reason`; все
результаты имеют `source = deterministic_fallback`. При частично валидном
ответе режим остаётся `ai`, но `fallback_used: true`, `fallback_reason`
описывает число резервных пунктов, а `warnings` содержит детали по каждому.
Desktop и CLI всегда показывают фактический режим.

## 5. CLI (`crates/cli`)

Бинарник — `handover` (`handover-cli`).

| Команда | Назначение |
|---|---|
| `handover --help`, `handover --version` | справка/версия (clap) |
| `handover analyze --input project.json [--output report.json] [--format text\|markdown\|json] [--mode auto\|deterministic\|ai]` | анализ проекта |
| `handover checklist [--format text\|markdown\|json]` | чек-лист из Core |
| `handover example --type full\|incomplete\|unclear [--output FILE]` | демо-проект из Core |

Детали:

- `--input` читается с лимитом 8 МиБ, только UTF-8, BOM отбрасывается;
  ошибки JSON сопровождаются понятным сообщением.
- Формат вывода: `--format` имеет приоритет; иначе определяется по
  расширению `--output` (`.json`, `.md`/`.markdown`, `.txt`/`.text`);
  без `--output` — `text`. Неизвестное расширение без `--format` — ошибка.
- `--output -` печатает в stdout. При записи в файл CLI печатает краткую
  сводку (путь, режим, готовность, счётчики), а в stdout без `--output`
  выводится только отчёт (JSON — чистый, пригодный для пайпов).
- `--mode` по умолчанию берётся из пользовательских настроек
  (`handover-platform`), иначе `auto`.
- В `auto` без ключа используется детерминированный режим; в `ai` без ключа
  формируется отчёт `ai_fallback` (код выхода 0 — отчёт есть).
- Логи (`tracing`) пишутся в stderr; уровень: `warn` по умолчанию,
  `-v` → `info`, `-vv` → `debug`; учитывается `RUST_LOG`. Секреты не логируются.
- Ошибки выводятся в stderr как `Ошибка: …`, код выхода 1.
- Команды `analyze`, `checklist`, `example` не дублируют логику: они вызывают
  `handover_core::{analyze, checklist, demo_project, render_*}`.

## 6. Desktop (`crates/desktop`)

### 6.1. Состояние и экраны

`App` хранит: `screen` (`New`, `Report`, `Settings`, `Help`), поля проекта,
папку, ручной текст, список `Doc`, `preview` (индекс раскрытого материала),
`running: Option<AnalysisTask>`, `error`, `notice`, `report:
Option<AnalysisReport>`, раскрытые пункты `open: HashSet<String>`, фильтры
`status`/`priority`, настройки, выбранный формат экспорта, а также состояние
ключа: `key_present: bool`, `key_source: Option<ApiKeySource>`,
`stored_key_present: bool` и поле ввода `api_key_input: String` (очищается
после сохранения; в состояние ключ не копируется).

- `views/upload.rs` — создание анализа (см. DESIGN_INTEGRATION.md §3.1);
  предпросмотр материалов использует egui-рендерер `markdown.rs`, который
  рисует дерево блоков из общего `handover_core::markdown` (заголовки, списки,
  цитаты, код, таблицы, инлайн-стили и ссылки; `.txt`/`.json` показываются
  исходным текстом).
- `views/report.rs` и `components/mod.rs` — экран отчёта рендерит Markdown в
  причинах, проблемах, последствиях, рекомендациях и подтверждениях тем же
  общим парсером (чекбокс «Markdown» включён по умолчанию; при снятии —
  исходный текст). Если анализ запускался с проверкой сборки
  (`App.build_check`, чекбокс в `views/upload.rs`, включён по умолчанию), в
  отчёте показывается карточка `build_check_card` со статусом, командами,
  кодами выхода и фрагментами ошибок. `App.project_dir` хранит папку, из
  которой реально загружены документы.
- `views/report.rs` — отчёт (см. §3.2).
- `views/checklist.rs` — экран «Чек-лист»: все 9 требований с категориями,
  приоритетами, весами и пояснением формулы.
- `views/settings.rs` — настройки: выбор AI-провайдера, модель, управление
  ключом выбранного провайдера (см. §3.3); состояние приложения хранит
  `selected_provider`, `ai_model_input`, `key_source`, `stored_key_present`.
- `views/help.rs` — встроенная пошаговая инструкция (см. §3.4).
- `theme.rs`, `components/mod.rs` — визуальный слой: тёмная тема из
  `project-handover-dark.zip` (палитра `BG/PANEL/SURFACE/TEXT/MUTED/BORDER`,
  `RADIUS = 4`, `Visuals::dark()`), ASCII-компоненты (`ascii`, `meter`,
  карточки с уголками, ASCII-заголовки, шкала под кругом готовности), сайдбар
  с векторным пиксельным логотипом «HAND» (`assets/logo.svg` →
  `components::logo`, рисуется прямоугольниками egui), индикатором режима и
  точечная сетка в центральной панели (см. `DESIGN_INTEGRATION.md` §8).

Методы `App::save_api_key`, `App::delete_api_key`, `App::refresh_key_status`
вызывают `handover_platform` и `handover_ai::{api_key_source, load_dotenv}`;
ключ не пишется в `settings.json`, логи или отчёт. В поле ввода используется
`TextEdit::password(true)`, после сохранения поле очищается.

### 6.2. Асинхронный анализ

```
UI-поток (egui update)                   Фоновый std::thread
──────────────────────                   ────────────────────
App::start:
  validate_project(..) → ошибка в UI
  mpsc::channel()
  std::thread::spawn ──────────────────► current_thread Tokio runtime
  running = Some(task)                     analyze(project, options, ai).await
                                           (handover_ai::create_client(provider, model) при need_ai)
update():
  poll_analysis(): try_recv() ◄────────── sender.send(Result<AnalysisReport, String>)
  Empty → request_repaint_after(50 ms)
  Ok(report) → report=Some, screen=Report, сброс фильтров
  Err(e) → error=Some(e), running=None
```

- Сетевые запросы и парсинг ответа AI выполняются только в фоновом потоке.
- UI-поток не блокируется и не показывает фиктивный прогресс: отображаются
  выбранный режим и реальное прошедшее время.
- Задача защищена от повторного запуска (`if self.running.is_some() { return; }`).
- `Disconnected` канала обрабатывается как ошибка.
- `run_analysis` использует те же правила выбора режима, что и CLI.
- Файловые диалоги (`rfd`) вызываются из UI-потока (модальные): на Linux
  используется GTK3-диалог, на Windows/macOS — нативный.

### 6.3. Работа с файлами

- Разрешены `.md`, `.txt`, `.json`.
- Проверяются расширение, размер (≤ 512 КиБ), UTF-8, непустое содержимое,
  дубликаты имён, общий лимит 64 материала.
- Папка сканируется рекурсивно до двух уровней вложенности
  (`MAX_SCAN_DEPTH = 2`), файлы сортируются по пути; скрытые каталоги
  (начинающиеся с точки) и служебные/тяжёлые каталоги (`target`,
  `node_modules`, `.git`, `vendor`, `dist`, `build`, `.venv`, `venv`,
  `__pycache__`) пропускаются.
- Нечитаемые вложенные каталоги (например, `EACCES`) не прерывают импорт:
  они пропускаются, попадают в список предупреждений, который выводится в
  уведомлении вместе с числом добавленных документов. Ошибка чтения самой
  выбранной папки по-прежнему показывается как ошибка.
- Имена материалов, добавленных вручную («Текст N.txt»), подбираются без
  коллизий даже после удаления документов.
- Импорт из папки и ручное добавление не перезаписывают существующие
  материалы: дубликаты по имени пропускаются с сообщением, в котором указан
  путь к конфликтующему файлу.
- В отчёте доступен выбор формата экспорта (Markdown / JSON / TXT): он
  задаёт имя файла и первый фильтр в диалоге; формат определяется
  расширением сохранённого файла (`.json` → `render_json`, `.md`/`.markdown`
  → `render_markdown`, `.txt`/`.text` → `render_text`), а при отсутствии
  расширения — выбранным форматом с автоматическим добавлением расширения.
  Неподдерживаемое расширение — ошибка без записи файла.
- Содержимое материалов не исполняется и не интерпретируется как код.

### 6.4. Установка и встроенная инструкция

- `install.sh` (Linux/macOS): проверяет/устанавливает Rust через rustup,
  проверяет системные библиотеки (`pkg-config`: `gtk+-3.0`, `xkbcommon`,
  `x11`, `wayland-client`, `xcb`) и при необходимости ставит пакеты через
  `apt-get`/`dnf`/`pacman` (с `sudo`), собирает
  `cargo build --release --locked -p handover-cli -p handover-desktop`,
  устанавливает бинарники в `$PREFIX/bin` (по умолчанию `~/.local/bin`),
  на Linux создаёт `.desktop`-ярлык и иконку (`assets/icon.svg`), проверяет
  `handover --version`, затем автоматически запускает Desktop, если задан
  `DISPLAY`/`WAYLAND_DISPLAY` (`--no-launch` отключает, `--launch` форсирует).
  Флаги: `--no-deps`, `--skip-build`, `--prefix DIR`, `--no-launch`,
  `--launch`, `--help`. Скрипт не читает и не копирует `.env`/ключи.
- `install.ps1` (Windows, **UTF-8 с BOM** — иначе Windows PowerShell 5.1
  читает кириллицу как ANSI и ломает строки): при отсутствии Rust скачивает и
  запускает `rustup-init.exe`, собирает те же release-бинарники, копирует их
  и `assets/icon.ico` в `%LOCALAPPDATA%\HandoverAI\bin`, добавляет каталог в
  пользовательский `PATH` и отправляет `WM_SETTINGCHANGE` через
  `SendMessageTimeout`, чтобы Explorer обновил окружение для новых
  терминалов; создаёт ярлыки «Handover AI» **на рабочем столе** и в меню
  «Пуск»; проверяет CLI (`handover.exe --version`) и наличие Desktop-файла;
  запускает Desktop (`-NoLaunch` отключает). Параметры: `-SkipBuild`,
  `-Prefix`, `-NoLaunch`. `install.cmd` (ASCII-only, чтобы cmd.exe не зависел
  от кодовой страницы) запускает PowerShell-скрипт двойным щелчком.
- Экран «Инструкция» (`views/help.rs`) содержит пошаговую памятку: выбор
  AI-провайдера и сохранение ключа, подготовка материалов, запуск анализа,
  разбор отчёта, экспорт (включая HTML), установка и краткое объяснение
  статического анализа; кнопки «Открыть TaskFlow API», «Настройки AI»,
  «Новый анализ» функциональны.
- **Экспорт HTML:** `core::report::render_html` формирует самодостаточный
  документ (встроенный CSS, без скриптов и внешних ресурсов), все данные
  экранируются. Доступен в CLI (`--format html`, `--output report.html`,
  `handover checklist --format html`) и Desktop (формат «HTML (.html)»).
- **Скрипты:** `scripts/analyze-repo.py` собирает `.md/.markdown/.txt/.json`
  из любого репозитория (до 3 уровней, без служебных каталогов, lock-файлов и
  секретов), формирует входной JSON и вызывает `handover analyze`; для
  исходного кода строит `STATIC_CODE_AUDIT.md` (Next.js App Router: карта
  маршрутов, route groups/слоты/legacy, SEO-метаданные, sitemap/robots,
  next.config/middleware; C++/CMake: цели, find_package/FetchContent, CTest;
  общие метрики комментариев и TODO, список тестовых файлов).
  `scripts/demo.sh` прогоняет демо кейса 02; `scripts/check-secrets.sh`
  проверяет утечки.
- **Демо-проекты:** `examples/projects/` (Next.js `nextjs-nebula-board` и
  C++/Dear ImGui `cpp-imgui-pulsedeck`) и готовые отчёты в
  `examples/reports/` (детерминированные и AI-прогоны DeepSeek).
- **Демо-проекты для показа:** `examples/projects/nextjs-nebula-board`
  (Next.js: запутанный роутинг, слабое SEO, код без комментариев) и
  `examples/projects/cpp-imgui-pulsedeck` (C++/Dear ImGui: нативный системный
  монитор); отчёты по ним — в `examples/reports/`.

## 7. Platform (`crates/platform`)

| ОС | Каталог конфигурации | Каталог данных |
|---|---|---|
| Linux/Unix | `$XDG_CONFIG_HOME/handover-ai` (если абсолютный), иначе `$HOME/.config/handover-ai` | `$XDG_DATA_HOME/handover-ai`, иначе `$HOME/.local/share/handover-ai` |
| Windows | `%APPDATA%\HandoverAI`, иначе `%USERPROFILE%\AppData\Roaming\HandoverAI` | `%LOCALAPPDATA%\HandoverAI`, иначе `%USERPROFILE%\AppData\Local\HandoverAI` |
| macOS | `~/Library/Application Support/HandoverAI` | то же |

- Если переменные окружения недоступны, используется относительный
  `.handover-ai`.
- Файл настроек: `<config_dir>/settings.json`:
  `{ "default_mode": "auto" | "deterministic" | "ai" }`.
- `load_settings_from`: отсутствующий/пустой файл → значения по умолчанию;
  некорректный JSON → `PlatformError::Serde`.
- `save_settings_to`: создаёт каталоги, пишет через временный файл
  `settings.json.tmp` и переименовывает; при ошибке удаляет временный файл.
- Чистые функции `*_from(...)` в `linux.rs`, `windows.rs`, `macos.rs`
  компилируются на всех платформах и покрыты тестами; выбор активного
  модуля — через `#[cfg(target_os = ...)]`.
- **Хранилище API-ключа:** `<config_dir>/credentials.json`
  (`{ "api_key": "..." }`) — отдельный от `settings.json` файл.
  - `save_stored_api_key(_to)`: проверяет ключ (не пустой, без пробелов и
    управляющих символов), создаёт каталоги, пишет временный файл
    `.credentials.json.tmp` через `OpenOptionsExt::mode(0o600)` на Unix (на
    остальных ОС — обычная запись) и атомарно переименовывает поверх
    целевого; при ошибке удаляет временный файл. Права `0600` сохраняются и
    при перезаписи.
  - `load_stored_api_key(_from)`: отсутствующий/пустой файл → `Ok(None)`;
    некорректный JSON → `PlatformError::Serde`.
  - `delete_stored_api_key(_at)`: возвращает `true`, если файл был удалён.
  - `StoredCredentials` реализует `Debug` с `api_key: "<redacted>"`.
- API-ключи в `settings.json` не хранятся; `settings.json` не содержит
  секретов.

## 8. Безопасность

| Требование | Реализация |
|---|---|
| Секреты не в репозитории | `.env` в `.gitignore`, есть только `.env.example` с пустым ключом; в коде ключей нет; `credentials.json` хранится вне репозитория в каталоге конфигурации пользователя |
| Ключ не в отчётах | в `AnalysisReport` нет полей ключа/запроса/сырого ответа; тесты проверяют отсутствие сохранённого ключа в выводе CLI |
| Ключ не в UI | ключ вводится в поле `TextEdit::password(true)`, после сохранения поле очищается; в интерфейсе видны только источник ключа (`Environment`/`Stored`), модель и URL |
| Локальное хранение ключа | `credentials.json`: права `0600` на Unix, атомарная запись через временный файл, валидация ключа, `Debug` с `<redacted>`; кнопка удаления в настройках |
| Ключ не в логах | `Debug` конфига, клиента и `StoredCredentials` маскирует ключ; ошибки и `tracing` не содержат заголовков; тесты проверяют отсутствие ключа в ошибках |
| Пользовательский код не выполняется | материалы только читаются как текст и анализируются |
| Ограничение размера файлов | 512 КиБ на материал, 64 материала, 8 МиБ на входной JSON, 512 КиБ на ответ API |
| Валидация входных данных | serde-схема + `validate_project` (поля, пустые значения, дубликаты, лимиты) |
| Обработка сетевых ошибок | тайм-ауты, ограниченные повторы (с учётом `Retry-After` ≤ 30 с), классификация ошибок, резервный режим |
| Сетевая граница AI-клиента | только `https` (или `http` к localhost/loopback), запрет логина/пароля/query/fragment в URL, редиректы отключены (`Policy::none()`), тела ответов читаются потоково с лимитом 512 КиБ / 8 КиБ для ошибок |
| Утечка ключа через ответ | имя модели из ответа обрезается до 100 символов; сырой ответ и заголовки не логируются |
| Prompt injection | системные правила, недоверенные данные в JSON, лимиты контекста, валидация и нормализация ответа AI |
| Отсутствие паник в пользовательских сценариях | ошибки возвращаются через `Result`/`anyhow`, в UI — карточки ошибок; `unwrap/expect` в production-коде отсутствуют (только в тестах) |

## 9. Обработка ошибок

- Core: `ValidationError` (список сообщений), `AnalysisError::InvalidProject`,
  `AiError` (ошибки провайдера); `analyze` не паникует на ошибках AI — они
  превращаются в `ai_fallback` отчёт.
- AI: ошибки транспорта, HTTP, парсинга и конфигурации разделены; сообщения
  безопасны для показа пользователю.
- CLI: `anyhow` с контекстом; пользователю выводится причина и код выхода 1.
- Desktop: ошибки чтения файлов, валидации, фоновой задачи и экспорта
  показываются в карточке `state`/строке уведомления.
- Platform: `PlatformError::{Io, Serde, InvalidInput}`; Desktop при ошибке
  загрузки настроек откатывается к значениям по умолчанию, а ошибки
  сохранения/удаления ключа показывает в уведомлении настроек.

## 10. Демонстрационные сценарии

| Пример | Файл | Ожидаемый результат (детерминированный режим) |
|---|---|---|
| Полный комплект «Atlas CRM API» | `assets/examples/full.json` | 9/9 `present`, 100%, вердикт «Комплект готов к передаче» |
| Неполный комплект «QuickNotes CLI» | `assets/examples/incomplete.json` | 1 `present` (цель), 8 `missing`, 11.111…%, «Требуется существенная доработка» |
| Неоднозначный комплект «PixelBoard» | `assets/examples/unclear.json` (и папка `assets/demo-vague/`) | 0 `present`, 9 `unclear`, 0%, «Нужны уточнения» |
| Неполный комплект кейса 02 (без инструкции и тестов) | `assets/examples/partial-no-install-tests.json` (и папка `assets/demo-project/`) | 7 `present`, 2 `missing` (`install_run`, `testing`), 77.78%, «Нужна доработка» |
| + добавлена инструкция запуска | `assets/examples/partial-with-install.json` (`assets/demo-add/INSTALL.md`) | 8 `present`, 1 `missing` (`testing`), 88.89% |
| + добавлена инструкция и тесты | `assets/examples/partial-with-install-and-tests.json` (`assets/demo-add/TESTING.md`) | 9 `present`, 100%, «Комплект готов к передаче» |
| Демо из дизайна «TaskFlow API» | кнопка «Открыть TaskFlow API» в Desktop | 1 `present` (установка/запуск), 1 `unclear` (цель), 7 `missing`, 11.111…% |

Примеры `full/incomplete/unclear` генерируются кодом `handover_core::demo` и
командой `handover example`, а файлы в `assets/examples/` проверяются тестами
на совпадение с Core. Комплекты `partial-*` и папки `demo-project/`,
`demo-add/`, `demo-vague/` предназначены для демонстрации кейса 02;
изменение отчёта «до/после добавления инструкции и тестов» проверяется тестом
`case_demo_shows_progress_after_adding_install_and_tests`.

## 11. Тестирование

`cargo test --workspace` — 119 тестов, реальные платные API не вызываются.

| Крейт | Тестов | Что покрыто |
|---|---|---|
| `handover-core` | 53 | **Проверка синтаксиса, сборки и компиляции** (`build_check`): JSON/JS/Python/shell-синтаксис, Cargo/CMake/Node/Go, тайм-ауты, ограничение вывода, классификация ошибок и агрегация статусов; рендер блока проверки в JSON/Markdown/TXT/HTML; **Markdown-парсер и HTML-рендерер** (определение `.md`, заголовки ATX/setext, абзацы и переносы, вложенные/нумерованные списки и чек-листы, блоки кода, цитаты, таблицы, разделители, инлайн-стили и ссылки, экранирование и безопасные URL, рендер Markdown в HTML-отчёте); чек-лист и уникальность правил; валидация (пустые значения, дубликаты, лимиты); полный/неполный/неоднозначный примеры; TaskFlow; проверка содержимого, а не имён; раздело-зависимая проверка; игнорирование заголовков внутри ```-блоков; setext-заголовки Markdown (`===`/`---`); противоречия и оговорки (включая `known_issues`); версии зависимостей; стабильность и отсутствие округления (включая нормализацию `-0.0`); формула готовности и веса; сортировка/группировка; JSON round-trip и экспорт; **HTML-отчёт** (самодостаточность, экранирование пользовательских данных, отсутствие скриптов/внешних ресурсов, раскрытые карточки проблем); `explainer` (этапы статического анализа); ограничения AI-контекста; приём/отклонение ответа AI; значения по умолчанию для `present` с пустыми `impact`/`recommendation`; частичный резерв; fallback при ошибке/отсутствии провайдера/полностью невалидном ответе; детерминированный режим не вызывает провайдера; сериализация enum'ов; сценарий кейса 02 «без инструкции и тестов → +инструкция → +тесты» (77.78% → 88.89% → 100%) и совпадение папки `demo-project` с JSON |
| `handover-ai` | 30 | маскирование ключа в `Debug`; пустой/невалидный ключ; выбор ключа (`from_sources`: приоритет переменной окружения, fallback на сохранённый ключ, отсутствие ключа, маскирование обоих ключей); подписи `ApiKeySource`; метаданные 8 провайдеров (id/env/model/base URL/serde); OpenAI-совместимый клиент сообщает id своего провайдера (OpenAI на mock-сервере); **Anthropic Messages API**: заголовки `x-api-key`/`anthropic-version`, system + messages, разбор `content[].text`, 401 без повторов, запрет небезопасного URL, маскирование ключа; локальный mock HTTP-сервер: повтор после 500, отсутствие повтора после 401, исчерпание повторов, отсутствие повтора при невалидном JSON, fenced JSON, тайм-аут, сетевая ошибка; отсутствие ключа в текстах ошибок; состав запроса; защита от prompt injection в промптах; парсер JSON (валидный, fenced, обёрнутый, пустой, невалидный, неизвестный статус, `null` в текстовых полях/`issue`/`evidence`, пропуск некорректного пункта при сохранении валидных, лимит 64 валидных пунктов); **сетевая граница:** валидация базового URL (https / loopback http, запрет query/fragment/userinfo), отключение редиректов, потоковое чтение с лимитом, разбор и ограничение `Retry-After`, нормализация имени модели |
| `handover-cli` | 21 | `--help`/`--version`; `verify` (ошибка синтаксиса → JSON, код выхода 1; успех → 0); `analyze --project-dir` добавляет `build_check` в JSON и HTML; `--provider` принимает все 8 документированных id; `checklist` в text/markdown/json/html; `example` и совпадение с `assets/examples`; полный пример и совпадение отчёта CLI с Core Engine; неполный/неоднозначный примеры; экспорт `.json`/`.md`/`.txt`/`.html` (включая `--format html` в stdout) и совпадение с рендерерами Core; приоритет `--format`; ошибка неизвестного расширения; `--mode ai` без ключа → `ai_fallback`; чистый JSON в stdout; ошибки входных данных; отсутствие дублирования текста ошибки валидации; `handover explain`; настройки по умолчанию; использование сохранённого `credentials.json` без переменной окружения (DeepSeek); автоопределение сохранённого ключа OpenAI и явные `--provider openai --model gpt-test` (провайдер и модель в отчёте, ключ не утекает) |
| `handover-desktop` | 5 | вспомогательные функции без GUI: уникальные имена ручных материалов после удаления; рекурсивный сбор файлов папки (граница глубины, скрытые и служебные каталоги; нечитаемый подкаталог пропускается с предупреждением, остальные файлы импортируются); экспорт отчёта (формат по расширению/выбранному формату, дописывание расширения, HTML-экспорт, ошибка неподдерживаемого расширения); HTML — формат экспорта по умолчанию |
| `handover-platform` | 10 | пути XDG/Windows/macOS; round-trip настроек (включая `ai_provider`, `ai_models`); значения по умолчанию; ошибка некорректного файла настроек; round-trip сохранённого API-ключа и удаление; права `0600` на Unix; валидация ключа; маскирование `StoredCredentials` в `Debug` и ошибка битого файла; **несколько провайдеров:** независимое сохранение/удаление ключей, список `provider_ids`, валидация id провайдера, удаление файла после последнего ключа; обратная совместимость старого формата `{ "api_key": ... }` (DeepSeek) |

Дополнительно Desktop проверен вручную под Xvfb на Linux (см.
DESIGN_INTEGRATION.md §7): запуск, загрузка демо, просмотр, анализ, отчёт,
раскрытие, фильтр, настройки, экспорт в файл, повтор, загрузка из папки,
удаление, экран «Инструкция», ввод/сохранение/удаление API-ключа в
«Настройках» (файл `credentials.json` создаётся с правами `600`, ключ после
сохранения не отображается). `./install.sh` проверен полностью: release-сборка,
установка в `~/.local/bin`, `.desktop`-ярлык и иконка, `handover --version`;
также проверены флаги `--no-deps --skip-build --prefix`. Автоматических
UI-тестов Desktop в MVP нет (есть 3 unit-теста вспомогательных функций).

Ручная проверка реального DeepSeek API (ключ передавался только через
переменную окружения, в репозиторий и `.env` не записывался): для
`full.json`, `incomplete.json` и `unclear.json` получены отчёты с
`mode = "ai"`, `mode_details.fallback_used = false`, `warnings = []` и
`source = "ai"` у всех 9 результатов; API вернул модель `deepseek-flash`
(сохранена в `mode_details.model`). Для `full.json` — 9 `present` (100%),
для `incomplete.json` — 1 `present`, 8 `missing` (11.111…%), для
`unclear.json` — 7 `unclear`, 2 `missing` (0%). Ключ отсутствует в отчётах
и stderr. Эти прогоны были разовыми и в автоматические тесты не входят.

## 12. CI и кроссплатформенность

`.github/workflows/ci.yml`:

- job `lint` (ubuntu-latest): `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `bash -n install.sh`
  и `./install.sh --help`;
- job `test` (matrix: ubuntu-latest, windows-latest, macos-latest):
  проверка синтаксиса `install.sh` (Unix) / `install.ps1` под **Windows
  PowerShell 5.1** (`shell: powershell`: Parser + обязательный UTF-8 BOM;
  в lint-джобе BOM дополнительно проверяется на Linux),
  `cargo build --workspace --all-targets`, `cargo test --workspace`;
- все GitHub Actions (`actions/checkout`, `dtolnay/rust-toolchain`,
  `Swatinem/rust-cache`) закреплены по полному SHA коммита; при обновлении
  stable-тулчейна SHA `dtolnay/rust-toolchain` нужно поднять вручную (в
  шапке workflow указан список);
- на Linux ставятся системные зависимости (`libgtk-3-dev`, `libxkbcommon-dev`,
  `libx11-dev`, `libxcb-render0-dev`, `libxcb-shape0-dev`,
  `libxcb-xfixes0-dev`, `libwayland-dev`, `pkg-config`);
- `DEEPSEEK_API_KEY` в CI пустой — реальные запросы не выполняются;
- кэш Cargo через `Swatinem/rust-cache`.

Фактически локально проверено: **Linux (Kali, rustc 1.100.1)** — сборка,
119 тестов, clippy, fmt, запуск Desktop под Xvfb, реальный вызов DeepSeek API,
полный прогон `./install.sh` и управление ключом в «Настройках».
**Windows и macOS** локально не запускались; для них подготовлены
CI-сборка, тесты, платформенные пути/диалоги и скрипты установки (для
`install.ps1` в CI проверяется только синтаксис). Утверждать проверку на этих
ОС без результатов CI было бы неверно.

## 13. Известные ограничения и развитие

- Детерминированные правила — эвристические (ключевые фразы + структура
  разделов); возможны ложные срабатывания на нестандартных формулировках.
  AI-режим снимает это ограничение, но требует ключ и сеть.
- Глубина сканирования папки — два уровня вложенности.
- Поддерживаются только текстовые материалы `.md`, `.txt`, `.json`.
- Веса пунктов поддержаны в модели и формуле, но не редактируются из UI.
- Desktop-тесты автоматизированы на уровне Core/CLI и unit-тестов
  вспомогательных функций; UI проверяется вручную под Xvfb.
- `install.ps1` и `install.cmd` локально на Windows не запускались (в CI —
  проверка синтаксиса PowerShell и сборка/тесты проекта).
- Desktop читает симлинк, выбранный пользователем через диалог/папку (граница
  доверия локального GUI; осознанно не ограничивается).
- Реальный сетевой вызов проверен вручную только для DeepSeek; остальные 7
  провайдеров (OpenAI, Anthropic, Gemini, OpenRouter, Groq, Mistral, xAI)
  проверены через локальные mock-серверы (формат запросов/ответов, ошибки,
  сетевая граница) — без платных ключей этих провайдеров.
- Правила детерминированного анализа остаются эвристическими; AI-режим
  снимает часть ограничений, но не является обязательным для работы продукта.
- SHA `dtolnay/rust-toolchain` в CI соответствует ветке `stable` на момент
  обновления workflow и требует ручного обновления при выходе нового stable.
- В будущем: настраиваемые веса, история отчётов, сравнение версий,
  английская локализация, дополнительные форматы документов, подписанные
  сборки для трёх ОС.
