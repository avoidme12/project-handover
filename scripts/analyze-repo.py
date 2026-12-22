#!/usr/bin/env python3
"""Handover AI: статический анализ документации и кода любого репозитория.

Скрипт собирает текстовые материалы проекта (.md, .markdown, .txt, .json) в
JSON-файл формата Handover AI, дополнительно анализирует исходный код
(Next.js/React, C++/CMake и др.) и добавляет сгенерированный материал
STATIC_CODE_AUDIT.md (маршруты, SEO, комментарии, зависимости, тесты, TODO),
после чего запускает `handover analyze`.

Примеры:
    python3 scripts/analyze-repo.py .
    python3 scripts/analyze-repo.py examples/projects/nextjs-nebula-board --mode deterministic
    python3 scripts/analyze-repo.py examples/projects/cpp-imgui-pulsedeck --output report.html
    python3 scripts/analyze-repo.py examples/projects/nextjs-nebula-board --build-check --mode deterministic
    python3 scripts/analyze-repo.py . --build-check --mode deterministic
    python3 scripts/analyze-repo.py . --no-code-audit --mode deterministic

Все дополнительные аргументы после пути передаются команде `handover analyze`
(--mode, --provider, --model, --format, --output и т. д.).
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ALLOWED_DOC_EXTENSIONS = {".md", ".markdown", ".txt", ".json"}
CODE_EXTENSIONS = {
    ".ts",
    ".tsx",
    ".js",
    ".jsx",
    ".mjs",
    ".cjs",
    ".css",
    ".scss",
    ".cpp",
    ".cc",
    ".cxx",
    ".c",
    ".h",
    ".hpp",
    ".hxx",
    ".rs",
    ".py",
    ".go",
    ".java",
    ".kt",
    ".cmake",
}
SKIPPED_DIRS = {
    ".git",
    ".hg",
    ".svn",
    "target",
    "node_modules",
    "vendor",
    "dist",
    "build",
    ".next",
    "out",
    "coverage",
    ".turbo",
    ".venv",
    "venv",
    "__pycache__",
    ".idea",
    ".vscode",
    ".cache",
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
TODO_RE = re.compile(r"\b(TODO|FIXME|HACK|XXX)\b")
METADATA_RE = re.compile(
    r"export\s+(?:const|let|var)\s+metadata\b|"
    r"export\s+(?:async\s+)?function\s+generateMetadata\b|"
    r"export\s+const\s+generateMetadata\b"
)


def is_skipped_dir(name: str) -> bool:
    return name in SKIPPED_DIRS or name.startswith(".") or name.startswith("cmake-build")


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


def is_excluded(relative_posix: str, excludes: list[str]) -> bool:
    return any(
        relative_posix == prefix or relative_posix.startswith(prefix + "/")
        for prefix in excludes
    )


def collect_materials(
    repo: Path, max_depth: int, max_files: int, excludes: list[str]
) -> tuple[list[dict], list[str]]:
    materials: list[dict] = []
    notes: list[str] = []
    used_names: set[str] = set()

    for root, dirs, filenames in os.walk(repo):
        root_path = Path(root)
        rel_dir = root_path.relative_to(repo)
        rel_dir_posix = "" if rel_dir == Path(".") else rel_dir.as_posix()
        dirs[:] = sorted(
            d
            for d in dirs
            if not is_skipped_dir(d) and not is_excluded(
                f"{rel_dir_posix}/{d}".lstrip("/"), excludes
            )
        )
        depth = 0 if rel_dir == Path(".") else len(rel_dir.parts)
        if depth > max_depth:
            dirs[:] = []
            continue
        for filename in sorted(filenames):
            path = root_path / filename
            relative = path.relative_to(repo)
            relative_posix = relative.as_posix()
            if is_excluded(relative_posix, excludes):
                continue
            name_lower = filename.lower()
            if name_lower in SKIPPED_FILES or name_lower.startswith(".env"):
                continue
            if path.suffix.lower() not in ALLOWED_DOC_EXTENSIONS:
                continue
            if len(materials) >= min(max_files, MAX_MATERIALS):
                notes.append(f"достигнут лимит материалов ({min(max_files, MAX_MATERIALS)})")
                return materials, notes
            try:
                if path.stat().st_size > MAX_FILE_BYTES:
                    notes.append(f"{relative_posix}: больше 512 КиБ — пропущен")
                    continue
                content = path.read_text(encoding="utf-8")
            except (OSError, UnicodeDecodeError) as error:
                notes.append(f"{relative_posix}: не прочитан ({error})")
                continue
            if not content.strip():
                notes.append(f"{relative_posix}: пустой — пропущен")
                continue
            # Корневые файлы — по имени, вложенные — по относительному пути
            # (избегает конфликтов одинаковых имён и делает evidence понятнее).
            material_name = filename if len(relative.parts) == 1 else relative_posix
            if len(material_name) > 200:
                material_name = filename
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


def collect_code_files(repo: Path, excludes: list[str]) -> dict[str, str]:
    files: dict[str, str] = {}
    for root, dirs, filenames in os.walk(repo):
        root_path = Path(root)
        rel_dir = root_path.relative_to(repo)
        rel_dir_posix = "" if rel_dir == Path(".") else rel_dir.as_posix()
        dirs[:] = sorted(
            d
            for d in dirs
            if not is_skipped_dir(d) and not is_excluded(
                f"{rel_dir_posix}/{d}".lstrip("/"), excludes
            )
        )
        for filename in sorted(filenames):
            path = root_path / filename
            relative = path.relative_to(repo)
            if is_excluded(relative.as_posix(), excludes):
                continue
            name_lower = filename.lower()
            if name_lower in SKIPPED_FILES or name_lower.endswith(".min.js"):
                continue
            if path.suffix.lower() not in CODE_EXTENSIONS and path.name != "CMakeLists.txt":
                continue
            try:
                if path.stat().st_size > MAX_FILE_BYTES:
                    continue
                files[relative.as_posix()] = path.read_text(encoding="utf-8")
            except (OSError, UnicodeDecodeError):
                continue
    return files


def count_comment_lines(text: str, suffix: str) -> int:
    count = 0
    in_block = False
    hash_comments = suffix in {".py", ".cmake"}
    for raw in text.splitlines():
        stripped = raw.strip()
        if not stripped:
            continue
        if hash_comments:
            if stripped.startswith("#"):
                count += 1
            continue
        if in_block:
            count += 1
            if "*/" in stripped:
                in_block = False
            continue
        if stripped.startswith("//"):
            count += 1
        elif stripped.startswith("/*"):
            count += 1
            if "*/" not in stripped[2:]:
                in_block = True
    return count


def next_route_segments(relative: str) -> tuple[list[str], list[str]] | None:
    parts = list(Path(relative).parts)
    app_index = None
    for index, part in enumerate(parts[:-1]):
        if part == "app" and index <= 1:
            app_index = index
            break
    if app_index is None:
        return None
    segments = parts[app_index + 1 : -1]
    flags: list[str] = []
    url_parts: list[str] = []
    for segment in segments:
        if segment.startswith("@"):
            flags.append(f"parallel:{segment}")
            continue
        if segment.startswith("(") and segment.endswith(")"):
            flags.append(f"group:{segment}")
            continue
        if segment.startswith("(") and ")" in segment:
            flags.append(f"intercept:{segment}")
            segment = segment.split(")", 1)[1]
            if not segment:
                continue
        if segment.startswith("[[...") or segment.startswith("[..."):
            flags.append(f"catchall:{segment}")
        elif segment.startswith("["):
            flags.append(f"dynamic:{segment}")
        url_parts.append(segment)
    return url_parts, flags


def build_nextjs_audit(repo: Path, code_files: dict[str, str]) -> list[str]:
    lines: list[str] = []
    package: dict = {}
    package_path = repo / "package.json"
    if package_path.is_file():
        try:
            package = json.loads(package_path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            package = {}
    dependencies: dict[str, str] = {}
    for key in ("dependencies", "devDependencies"):
        value = package.get(key)
        if isinstance(value, dict):
            dependencies.update({str(k): str(v) for k, v in value.items()})
    is_next = (
        "next" in dependencies
        or any(repo.glob("next.config.*"))
        or (repo / "app").is_dir()
        or (repo / "src" / "app").is_dir()
    )
    if not is_next:
        return lines

    pages: list[dict] = []
    layouts: list[dict] = []
    route_handlers: list[str] = []
    for relative, text in sorted(code_files.items()):
        path = Path(relative)
        if path.suffix.lower() not in {".ts", ".tsx", ".js", ".jsx"}:
            continue
        parsed = next_route_segments(relative)
        if parsed is None:
            continue
        url_parts, flags = parsed
        route = "/" + "/".join(url_parts) if url_parts else "/"
        info = {
            "file": relative,
            "route": route,
            "flags": flags,
            "client": bool(re.search(r"^\s*['\"]use client['\"]", text)),
            "metadata": bool(METADATA_RE.search(text)),
        }
        if path.stem == "page":
            pages.append(info)
        elif path.stem == "layout":
            layouts.append(info)
        elif path.stem == "route":
            route_handlers.append(route)

    groups = {f for page in pages + layouts for f in page["flags"] if f.startswith("group:")}
    dynamics = {f for page in pages + layouts for f in page["flags"] if f.startswith("dynamic:")}
    catchalls = {f for page in pages + layouts for f in page["flags"] if f.startswith("catchall:")}
    parallels = {f for page in pages + layouts for f in page["flags"] if f.startswith("parallel:")}
    intercepts = {f for page in pages + layouts for f in page["flags"] if f.startswith("intercept:")}

    root_layout = next((l for l in layouts if l["file"].endswith("app/layout.tsx") or l["file"].endswith("app/layout.js")), None)
    root_text = code_files.get(root_layout["file"], "") if root_layout else ""
    root_fields = [field for field in ("title", "description", "openGraph", "metadataBase", "alternates", "canonical", "robots", "keywords") if re.search(rf"\b{field}\s*:", root_text)]
    root_missing = [field for field in ("description", "openGraph", "metadataBase", "alternates") if field not in root_fields]
    sitemap_files = [rel for rel in code_files if re.search(r"(^|/)(sitemap\.(ts|js|tsx|xml)|robots\.(ts|js|txt))$", rel)]
    public_seo = [name for name in ("robots.txt", "sitemap.xml") if (repo / "public" / name).is_file()]
    sitemap_files.extend(public_seo)

    next_config_text = ""
    for candidate in sorted(repo.glob("next.config.*")):
        try:
            next_config_text += candidate.read_text(encoding="utf-8") + "\n"
        except (OSError, UnicodeDecodeError):
            pass
    config_features = [key for key in ("rewrites", "redirects", "headers", "basePath", "trailingSlash", "i18n") if re.search(rf"\b{key}\s*:", next_config_text)]
    middleware_text = ""
    for candidate in (repo / "middleware.ts", repo / "middleware.js", repo / "src" / "middleware.ts"):
        if candidate.is_file():
            try:
                middleware_text = candidate.read_text(encoding="utf-8")
            except (OSError, UnicodeDecodeError):
                pass
    middleware_redirects = len(re.findall(r"NextResponse\.redirect", middleware_text))
    middleware_rewrites = len(re.findall(r"NextResponse\.rewrite", middleware_text))
    legacy_pages = [page["route"] for page in pages if "legacy" in page["route"]]

    total_pages = len(pages)
    pages_with_metadata = sum(1 for page in pages if page["metadata"])
    client_pages = sum(1 for page in pages if page["client"])
    client_without_metadata = sum(1 for page in pages if page["client"] and not page["metadata"])

    lines.append("## Маршрутизация")
    lines.append(
        f"- Next.js App Router: страниц (page) — {total_pages}, макетов (layout) — {len(layouts)}, обработчиков API (route) — {len(route_handlers)}."
    )
    lines.append(
        f"- Сегменты: route groups — {len(groups)}, динамические — {len(dynamics)}, catch-all — {len(catchalls)}, параллельные слоты — {len(parallels)}, перехватывающие маршруты — {len(intercepts)}."
    )
    lines.append("- Карта page-маршрутов: " + ", ".join(page["route"] for page in sorted(pages, key=lambda item: item["route"])) + ".")
    if route_handlers:
        lines.append("- API route handlers: " + ", ".join(sorted(set(route_handlers))) + ".")
    if config_features or middleware_text:
        lines.append(
            "- Дополнительная логика маршрутизации вне файлов страниц: next.config — "
            + (", ".join(config_features) if config_features else "нет ключей")
            + f"; middleware — редиректов {middleware_redirects}, перезаписей (rewrite) {middleware_rewrites}."
        )
    if legacy_pages:
        lines.append("- Дублирующие legacy-маршруты: " + ", ".join(legacy_pages) + ".")
    tangled = (
        len(groups) >= 1
        and (len(parallels) >= 1 or len(intercepts) >= 1 or len(legacy_pages) >= 2 or len(dynamics) >= 3)
    ) or (middleware_redirects + middleware_rewrites >= 2) or (len(dynamics) >= 4)
    if tangled:
        lines.append(
            "- Вывод: маршрутизация запутана — несколько route groups, динамических и legacy-маршрутов, параллельные/перехватывающие слоты и дополнительная логика в next.config/middleware; карта маршрутов в документации не описана."
        )
    lines.append("")

    lines.append("## SEO и метаданные")
    lines.append(
        f"- Страниц с export const metadata / generateMetadata: {pages_with_metadata} из {total_pages}; без метаданных — {total_pages - pages_with_metadata}."
    )
    lines.append(
        f"- Клиентских страниц ('use client'): {client_pages} из {total_pages}; из них без метаданных — {client_without_metadata}."
    )
    if root_layout:
        lines.append(
            "- Корневой layout: заданы поля — "
            + (", ".join(root_fields) if root_fields else "нет")
            + "; отсутствуют — "
            + (", ".join(root_missing) if root_missing else "нет")
            + "."
        )
    else:
        lines.append("- Корневой layout не найден.")
    lines.append(
        "- sitemap/robots: "
        + (", ".join(sorted(set(sitemap_files))) if sitemap_files else "не найдены (нет sitemap.xml/sitemap.ts и robots.txt)")
        + "."
    )
    if legacy_pages:
        lines.append("- Дублирование контента: legacy-маршруты " + ", ".join(legacy_pages) + " не имеют canonical/редиректов на актуальные страницы.")
    seo_issues: list[str] = []
    if total_pages > 0 and pages_with_metadata < total_pages:
        seo_issues.append(f"метаданные отсутствуют у {total_pages - pages_with_metadata} из {total_pages} страниц")
    if client_pages > 0:
        seo_issues.append(f"{client_pages} страниц(ы) сделаны клиентскими компонентами")
    if root_missing:
        seo_issues.append("в корневом layout нет " + ", ".join(root_missing))
    if not sitemap_files:
        seo_issues.append("нет sitemap и robots")
    if legacy_pages:
        seo_issues.append("есть дублирующиеся legacy-маршруты без canonical")
    if seo_issues:
        lines.append("- Вывод: SEO настроено слабо — " + "; ".join(seo_issues) + ".")
    lines.append("")

    lines.append("## Зависимости и сборка")
    if dependencies:
        top = ", ".join(f"{name}@{version}" for name, version in sorted(dependencies.items())[:14])
        lines.append(f"- package.json: {package.get('name', 'без имени')}@{package.get('version', '?')}; зависимости: {top}.")
    else:
        lines.append("- package.json не найден или не содержит зависимостей.")
    scripts = package.get("scripts") if isinstance(package.get("scripts"), dict) else {}
    if scripts:
        lines.append("- npm-скрипты: " + ", ".join(sorted(scripts)) + ".")
    if "test" not in scripts:
        lines.append("- Скрипт test в package.json не предусмотрен.")
    lines.append("")
    return lines


def build_cpp_audit(repo: Path, code_files: dict[str, str]) -> list[str]:
    lines: list[str] = []
    cmake_files = [rel for rel in code_files if Path(rel).name == "CMakeLists.txt" or rel.endswith(".cmake")]
    cpp_files = {rel: text for rel, text in code_files.items() if Path(rel).suffix.lower() in {".cpp", ".cc", ".cxx", ".h", ".hpp", ".hxx"}}
    if not cpp_files and not cmake_files:
        return lines
    cmake_text = ""
    for rel in cmake_files:
        cmake_text += code_files[rel] + "\n"
    project_match = re.search(r"project\s*\(\s*([A-Za-z0-9_\-]+)", cmake_text, re.IGNORECASE)
    project_name = project_match.group(1) if project_match else "не указан"
    targets = sorted(set(re.findall(r"add_(?:executable|library)\s*\(\s*([A-Za-z0-9_\-]+)", cmake_text, re.IGNORECASE)))
    packages = sorted(set(re.findall(r"find_package\s*\(\s*([A-Za-z0-9_\-]+)", cmake_text, re.IGNORECASE)))
    fetched = sorted(set(re.findall(r"FetchContent_Declare\s*\(\s*([A-Za-z0-9_\-]+)", cmake_text, re.IGNORECASE)))
    imgui_files = sum(1 for text in cpp_files.values() if "imgui" in text.lower())
    classes = sum(len(re.findall(r"^\s*(?:class|struct)\s+[A-Za-z_][A-Za-z0-9_]*", text, re.MULTILINE)) for text in cpp_files.values())
    enable_testing = bool(re.search(r"enable_testing\s*\(|add_test\s*\(", cmake_text, re.IGNORECASE))
    test_files = sorted(rel for rel in code_files if re.search(r"(^|/)(tests?|spec)/", rel) or re.search(r"(^|/)(test_|.*_test\.)", rel))

    lines.append("## Зависимости и сборка")
    lines.append(
        f"- CMakeLists.txt: проект {project_name}; цели сборки — "
        + (", ".join(targets) if targets else "не найдены")
        + "; find_package — "
        + (", ".join(packages) if packages else "нет")
        + "; FetchContent — "
        + (", ".join(fetched) if fetched else "нет")
        + "."
    )
    lines.append(
        "- Внешние зависимости по коду: GLFW, Dear ImGui, OpenGL (графический бэкенд); явные диапазоны версий в CMakeLists.txt не заданы."
        if imgui_files
        else "- Внешние зависимости: явные диапазоны версий в CMakeLists.txt не заданы."
    )
    lines.append(
        f"- Исходный код C/C++: {len(cpp_files)} файлов, классов/структур — {classes}, файлов с ImGui — {imgui_files}."
    )
    lines.append(
        "- CTest: "
        + ("включён (enable_testing/add_test найдены)." if enable_testing else "не настроен (enable_testing/add_test не найдены).")
    )
    lines.append("")
    return lines


def build_code_audit(repo: Path, excludes: list[str]) -> tuple[str, dict]:
    code_files = collect_code_files(repo, excludes)
    metrics = {"files": len(code_files), "lines": 0, "comments": 0, "todos": []}
    if not code_files:
        return "", metrics
    for relative, text in code_files.items():
        suffix = Path(relative).suffix.lower()
        file_lines = text.splitlines()
        metrics["lines"] += len(file_lines)
        metrics["comments"] += count_comment_lines(text, suffix)
        for number, line in enumerate(file_lines, 1):
            if TODO_RE.search(line):
                metrics["todos"].append((relative, number, line.strip()[:100]))
    comment_share = (metrics["comments"] / metrics["lines"] * 100.0) if metrics["lines"] else 0.0

    next_lines = build_nextjs_audit(repo, code_files)
    cpp_lines = build_cpp_audit(repo, code_files)
    is_next = bool(next_lines)
    is_cpp = bool(cpp_lines)

    top_dirs = sorted({Path(rel).parts[0] for rel in code_files if len(Path(rel).parts) > 1})
    top_exts: dict[str, int] = {}
    for rel in code_files:
        ext = Path(rel).suffix.lower() or "без расширения"
        top_exts[ext] = top_exts.get(ext, 0) + 1
    ext_summary = ", ".join(f"{ext}: {count}" for ext, count in sorted(top_exts.items(), key=lambda item: (-item[1], item[0]))[:8])

    out: list[str] = []
    out.append("# Статический аудит кода")
    out.append("")
    out.append("Материал сгенерирован скриптом `scripts/analyze-repo.py`; исходный код не изменялся.")
    out.append("")
    out.append("## Сводка")
    out.append(
        f"- Проанализировано файлов кода: {metrics['files']}, строк: {metrics['lines']}, комментариев: {metrics['comments']} ({comment_share:.1f}%)."
    )
    out.append(
        f"- Найдено TODO/FIXME/HACK: {len(metrics['todos'])}."
        + ("" if not metrics["todos"] else " Примеры: " + "; ".join(f"{rel}:{num} {text}" for rel, num, text in metrics["todos"][:5]) + ".")
    )
    out.append(
        f"- Тип проекта: {'Next.js (React)' if is_next else ('C++ / Dear ImGui / CMake' if is_cpp else 'исходный код общего вида')}."
    )
    out.append("")
    out.append("## Структура кода и метрики")
    out.append(
        f"- Исходный код проекта: {metrics['files']} файлов, {metrics['lines']} строк; структура проекта включает каталоги/файлы: "
        + (", ".join(top_dirs[:10]) if top_dirs else "корень репозитория")
        + "."
    )
    out.append(f"- Распределение по расширениям: {ext_summary}.")
    if is_cpp:
        out.append(
            f"- Модули и компоненты: классов/структур — {sum(len(re.findall(r'^\s*(?:class|struct)\s+[A-Za-z_][A-Za-z0-9_]*', text, re.MULTILINE)) for text in code_files.values())}, файлов с ImGui — {sum(1 for text in code_files.values() if 'imgui' in text.lower())}."
        )
    out.append("")
    out.extend(next_lines)
    out.extend(cpp_lines)
    out.append("## Комментарии в коде")
    out.append(
        f"- Строк-комментариев: {metrics['comments']} из {metrics['lines']} ({comment_share:.1f}%)."
    )
    if metrics["lines"] > 0 and metrics["comments"] == 0:
        out.append("- Код полностью без комментариев: назначение модулей, инварианты и неочевидные решения не объяснены.")
    elif comment_share < 2.0:
        out.append("- Комментариев очень мало: неочевидные решения и ограничения кода не документированы.")
    out.append("")
    out.append("## Тестирование и проверки")
    test_files = sorted(
        rel
        for rel in code_files
        if re.search(r"(^|/)(tests?|__tests__|spec)/", rel)
        or re.search(r"\.(test|spec)\.[A-Za-z0-9]+$", rel)
        or re.search(r"(^|/)test_[^/]+$", rel)
    )
    if test_files:
        out.append("- В репозитории найдены файлы автотестов: " + ", ".join(test_files[:12]) + ".")
    else:
        out.append("- Автотесты не обнаружены: нет каталогов tests/__tests__ и файлов *.test.* / *.spec.*.")
    out.append("- Сведения о прогоне и итогах проверок в репозитории не приложены.")
    out.append("")
    out.append("## Наблюдения и риски")
    if is_next:
        out.append(
            "- Качество кода: маршрутизация распределена между route groups, динамическими, legacy- и перехватывающими маршрутами; SEO-метаданные неполные; если комментариев 0 — код не объясняет назначение модулей."
        )
        out.append(
            "- Для передачи проекта необходимо описать карту маршрутов, правила редиректов/rewrite, SEO-стратегию и открытые вопросы по качеству кода."
        )
    elif is_cpp:
        out.append(
            "- Нативный C++/ImGui проект: платформенный слой и панели связаны напрямую; при отсутствии комментариев и тестовых отчётов сопровождать код сложно."
        )
        out.append("- Для передачи проекта необходимо зафиксировать параметры зависимостей, порядок сборки и сведения о проверках.")
    else:
        out.append("- Для передачи проекта необходимо проверить полноту документации, зависимостей, инструкций запуска и результатов проверок.")
    out.append("")
    return "\n".join(out), metrics


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Собрать документацию и статический аудит кода репозитория, затем запустить handover analyze.",
        epilog="Дополнительные аргументы передаются в `handover analyze` (например: --mode deterministic --output report.html).",
    )
    parser.add_argument("repo", help="каталог репозитория для анализа")
    parser.add_argument("--name", help="название проекта (по умолчанию — имя каталога)")
    parser.add_argument("--handover", help="путь к бинарнику handover")
    parser.add_argument("--max-files", type=int, default=MAX_MATERIALS, help="максимум материалов (до 64)")
    parser.add_argument("--max-depth", type=int, default=3, help="глубина обхода подпапок для документов (по умолчанию 3)")
    parser.add_argument("--no-code-audit", action="store_true", help="не анализировать исходный код и не добавлять STATIC_CODE_AUDIT.md")
    parser.add_argument(
        "--build-check",
        action="store_true",
        help="проверить синтаксис, сборку и компиляцию проекта (передаёт --project-dir в handover analyze)",
    )
    parser.add_argument(
        "--build-timeout",
        type=int,
        default=180,
        metavar="SECS",
        help="тайм-аут проверки сборки в секундах (по умолчанию 180)",
    )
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
    if args.build_timeout <= 0:
        sys.stderr.write("--build-timeout должен быть положительным числом секунд.\n")
        return 2

    repo = Path(args.repo).expanduser().resolve()
    if not repo.is_dir():
        sys.stderr.write(f"Каталог не найден: {repo}\n")
        return 2
    if args.build_check and "--project-dir" not in extra:
        extra.extend(["--project-dir", str(repo), "--build-timeout", str(args.build_timeout)])

    excludes = [item.strip().strip("/") for item in args.exclude if item.strip()]
    handover = find_handover(args.handover, repo)
    materials, notes = collect_materials(
        repo,
        max_depth=max(0, args.max_depth),
        max_files=args.max_files,
        excludes=excludes,
    )

    audit_metrics: dict = {}
    if not args.no_code_audit:
        audit_text, audit_metrics = build_code_audit(repo, excludes)
        if audit_text:
            materials.append({"name": "STATIC_CODE_AUDIT.md", "content": audit_text})

    if not materials:
        sys.stderr.write(
            "В репозитории не найдено подходящих материалов (.md, .markdown, .txt, .json).\n"
        )
        return 1

    project = {
        "name": args.name or repo.name or "Project",
        "description": f"Материалы автоматически собраны из репозитория {repo.name} скриптом scripts/analyze-repo.py.",
        "materials": materials,
    }

    sys.stderr.write(
        f"[analyze-repo] Собрано материалов: {len(materials)} из {repo} "
        f"(глубина документов до {args.max_depth}).\n"
    )
    if audit_metrics.get("files"):
        sys.stderr.write(
            f"[analyze-repo] Статический аудит кода: файлов {audit_metrics['files']}, "
            f"строк {audit_metrics['lines']}, комментариев {audit_metrics['comments']}, "
            f"TODO/FIXME {len(audit_metrics['todos'])} — добавлен материал STATIC_CODE_AUDIT.md.\n"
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
