# Тесты Handover AI

Интеграционные и модульные тесты расположены в крейтах Cargo (стандартная
структура Rust-проекта):

| Путь | Что проверяет |
|---|---|
| `crates/core/tests/core_tests.rs` | чек-лист, валидация, детерминированная проверка (полный/неполный/неоднозначный примеры, содержимое, разделы, противоречия), формула готовности и веса, отчёты и экспорт, AI-контракт, валидация и объединение ответа AI, резервные режимы |
| `crates/ai/src/deepseek.rs` (модуль `tests`) | конфигурация и маскирование ключа, mock HTTP-сервер, повторы, тайм-ауты, ошибки HTTP/сети/JSON, отсутствие ключа в ошибках, состав запроса |
| `crates/ai/src/prompt.rs` (модуль `tests`) | системный промпт и защита от prompt injection, парсер JSON-ответа (fenced/обёрнутый/невалидный/пустой) |
| `crates/cli/tests/cli.rs` | запуск бинарника `handover`: `--help`, `--version`, `checklist`, `example`, `analyze`, экспорт `.json/.md/.txt`, совпадение с Core Engine, `ai_fallback` без ключа, ошибки входных данных, настройки |
| `crates/desktop/src/views/upload.rs`, `report.rs` (модули `tests`) | вспомогательные функции без GUI: уникальные имена ручных материалов, рекурсивный сбор файлов папки с ограничением глубины, экспорт отчёта в выбранном формате |
| `crates/platform/src/lib.rs` (модуль `tests`) | пути XDG/Windows/macOS, сохранение и загрузка `settings.json`, ошибки формата |

Запуск всех тестов (реальные запросы к DeepSeek не выполняются):

```bash
cargo test --workspace
```

Демонстрационные проекты для ручной проверки: `assets/examples/full.json`,
`assets/examples/incomplete.json`, `assets/examples/unclear.json`.
