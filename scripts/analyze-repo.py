#!/usr/bin/env python3
"""Handover AI: статический анализ документации любого репозитория.

Скрипт собирает текстовые материалы проекта (.md, .markdown, .txt, .json) в
JSON-файл формата Handover AI и запускает `handover analyze`. Полезен, чтобы
проверить реальный репозиторий одной командой, не собирая материалы вручную.

Примеры:
    python3 scripts/analyze-repo.py .
    python3 scripts/analyze-repo.py /path/to/repo --mode deterministic
    python3 scripts/analyze-repo.py /path/to/repo --output report.html
    python3 scripts/analyze-repo.py . --provider openai --model gpt-4o-mini

Все дополнительные аргументы после пути передаются команде `handover analyze`
(--mode, --provider, --model, --format, --output и т. д.).
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ALLOWED_EXTENSIONS = {".md", ".markdown", ".txt", ".json"}
SKIPPED_DIRS = {
    ".git",
    ".hg",
    ".svn",
    "target",
    "node_modules",
    "vendor",
    "dist",
    "build",
    ".venv",
    "venv",
    "__pycache__",
    ".idea",
    ".vscode",
}
SKIPPED_FILES = {
    "credentials.json",
    "package-lock.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "cargo.lock",
    "composer.lock",
    "poetry.lock",
}
MAX_FILE_BYTES = 512 * 1024
MAX_MATERIALS = 64


def find_handover(explicit: str | None, repo: Path) -> str:
    candidates = []
    if explicit:
        candidates.append(explicit)
    env_bin = os.environ.get("HANDOVER_BIN")
    if env_bin:
        candidates.append(env_bin)
    found = shutil.which("handover")
    if found:
        candidates.append(found)
    script_root = Path(__file__).resolve().parent.parent
    for root in (repo, script_root):
        candidates.extend(
            [
                str(root / "target" / "debug" / "handover"),
                str(root / "target" / "release" / "handover"),
            ]
        )
    candidates.append(str(Path.home() / ".local" / "bin" / "handover"))
    if os.name == "nt":
        for root in (repo, script_root):
            candidates.extend(
                [
                    str(root / "target" / "debug" / "handover.exe"),
                    str(root / "target" / "release" / "handover.exe"),
                ]
            )
    for candidate in candidates:
        path = Path(candidate).expanduser()
        if path.is_file() and os.access(path, os.X_OK):
            return str(path)
    sys.stderr.write(
        "Не найден бинарник handover. Соберите проект (cargo build -p handover-cli), "
        "установите его (./install.sh) или укажите --handover PATH.\n"
    )
    raise SystemExit(2)


def collect_materials(
    repo: Path, max_depth: int, max_files: int, excludes: list[str]
) -> tuple[list[dict], list[str]]:
    materials: list[dict] = []
    notes: list[str] = []
    used_names: set[str] = set()
    excluded_prefixes = [item.strip().strip("/") for item in excludes if item.strip()]

    try:
        all_paths = sorted(repo.rglob("*"), key=lambda p: p.relative_to(repo).as_posix().lower())
    except OSError as error:
        sys.stderr.write(f"Не удалось прочитать каталог {repo}: {error}\n")
        raise SystemExit(2)

    for path in all_paths:
        if not path.is_file():
            continue
        try:
            relative = path.relative_to(repo)
        except ValueError:
            continue
        parts = relative.parts
        relative_posix = relative.as_posix()
        if any(
            relative_posix == prefix or relative_posix.startswith(prefix + "/")
            for prefix in excluded_prefixes
        ):
            continue
        if any(part in SKIPPED_DIRS or part.startswith(".") for part in parts[:-1]):
            continue
        if len(parts) - 1 > max_depth:
            continue
        name_lower = parts[-1].lower()
        if name_lower in SKIPPED_FILES or name_lower.startswith(".env"):
            continue
        if path.suffix.lower() not in ALLOWED_EXTENSIONS:
            continue
        if len(materials) >= min(max_files, MAX_MATERIALS):
            notes.append(f"достигнут лимит материалов ({min(max_files, MAX_MATERIALS)})")
            break
        try:
            if path.stat().st_size > MAX_FILE_BYTES:
                notes.append(f"{relative.as_posix()}: больше 512 КиБ — пропущен")
                continue
            content = path.read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError) as error:
            notes.append(f"{relative.as_posix()}: не прочитан ({error})")
            continue
        if not content.strip():
            notes.append(f"{relative.as_posix()}: пустой — пропущен")
            continue
        # Корневые файлы — по имени, вложенные — по относительному пути
        # (это избегает конфликтов одинаковых имён и делает evidence понятнее).
        material_name = parts[-1] if len(parts) == 1 else relative.as_posix()
        if len(material_name) > 200:
            material_name = parts[-1]
        unique_name = material_name
        counter = 2
        while unique_name.lower() in used_names:
            stem = Path(material_name).stem
            suffix = Path(material_name).suffix
            unique_name = f"{stem}-{counter}{suffix}"
            counter += 1
        used_names.add(unique_name.lower())
        materials.append({"name": unique_name, "content": content})
    return materials, notes


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Собрать документацию репозитория и запустить handover analyze.",
        epilog="Дополнительные аргументы передаются в `handover analyze` (например: --mode deterministic --output report.html).",
    )
    parser.add_argument("repo", help="каталог репозитория для анализа")
    parser.add_argument("--name", help="название проекта (по умолчанию — имя каталога)")
    parser.add_argument("--handover", help="путь к бинарнику handover")
    parser.add_argument("--max-files", type=int, default=MAX_MATERIALS, help="максимум материалов (до 64)")
    parser.add_argument("--max-depth", type=int, default=3, help="глубина обхода подпапок (по умолчанию 3)")
    parser.add_argument(
        "--exclude",
        action="append",
        default=[],
        metavar="PATH",
        help="исключить файл/каталог (относительный путь; можно повторять, например --exclude assets)",
    )
    args, extra = parser.parse_known_args()

    if "--input" in extra:
        sys.stderr.write("Не передавайте --input: скрипт сам формирует входной JSON.\n")
        return 2

    repo = Path(args.repo).expanduser().resolve()
    if not repo.is_dir():
        sys.stderr.write(f"Каталог не найден: {repo}\n")
        return 2

    handover = find_handover(args.handover, repo)
    materials, notes = collect_materials(
        repo,
        max_depth=max(0, args.max_depth),
        max_files=args.max_files,
        excludes=args.exclude,
    )
    if not materials:
        sys.stderr.write(
            "В репозитории не найдено подходящих материалов (.md, .markdown, .txt, .json).\n"
        )
        return 1

    project = {
        "name": args.name or repo.name or "Project",
        "description": f"Материалы автоматически собраны из репозитория {repo} скриптом scripts/analyze-repo.py.",
        "materials": materials,
    }

    sys.stderr.write(
        f"[analyze-repo] Собрано материалов: {len(materials)} из {repo} "
        f"(глубина до {args.max_depth}).\n"
    )
    for note in notes[:10]:
        sys.stderr.write(f"[analyze-repo] {note}\n")
    if len(notes) > 10:
        sys.stderr.write(f"[analyze-repo] ... и ещё {len(notes) - 10} замечаний.\n")

    temp_path: Path | None = None
    try:
        with tempfile.NamedTemporaryFile(
            "w", encoding="utf-8", suffix=".json", delete=False
        ) as handle:
            temp_path = Path(handle.name)
            json.dump(project, handle, ensure_ascii=False, indent=2)
            handle.write("\n")
        command = [handover, "analyze", "--input", str(temp_path), *extra]
        completed = subprocess.run(command, check=False)
        return completed.returncode
    finally:
        if temp_path is not None:
            try:
                temp_path.unlink()
            except OSError:
                pass


if __name__ == "__main__":
    raise SystemExit(main())
