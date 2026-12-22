//! Ограничения на входные данные и AI-контекст.
//!
//! Значения подобраны так, чтобы обычный комплект документации проекта
//! помещался целиком, а некорректно большие файлы не могли перегрузить
//! приложение или AI-запрос.

/// Максимальное количество материалов в одном проекте.
pub const MAX_MATERIALS: usize = 64;
/// Максимальный размер содержимого одного материала (байты UTF-8).
pub const MAX_MATERIAL_BYTES: usize = 512 * 1024;
/// Максимальный размер JSON-файла проекта, читаемого CLI с диска.
pub const MAX_INPUT_FILE_BYTES: u64 = 8 * 1024 * 1024;
/// Максимальная длина названия проекта (символы).
pub const MAX_PROJECT_NAME_CHARS: usize = 200;
/// Максимальная длина описания проекта (символы).
pub const MAX_DESCRIPTION_CHARS: usize = 4_000;
/// Максимальная длина имени материала (символы).
pub const MAX_MATERIAL_NAME_CHARS: usize = 255;
/// Сколько символов одного материала передаётся в AI.
pub const MAX_AI_MATERIAL_CHARS: usize = 12_000;
/// Сколько символов всех материалов суммарно передаётся в AI.
pub const MAX_AI_TOTAL_CHARS: usize = 60_000;
/// Максимальная длина текстового поля, полученного от AI.
pub const MAX_AI_FIELD_CHARS: usize = 2_000;
/// Максимальная длина одной строки evidence, полученной от AI.
pub const MAX_AI_EVIDENCE_CHARS: usize = 400;
/// Максимальное количество строк evidence в одном результате.
pub const MAX_EVIDENCE_ITEMS: usize = 4;
