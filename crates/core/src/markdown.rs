//! Markdown-парсер и HTML-рендерер Handover AI.
//!
//! Единый парсер используется в трёх местах: предпросмотр материалов в
//! Desktop (через egui-рендерер в `handover-desktop`), экран отчёта Desktop и
//! самодостаточный HTML-отчёт (`render_html`). Парсер не зависит от GUI и
//! покрыт модульными тестами.
//!
//! Поддерживаются заголовки ATX и setext, абзацы и жёсткие переносы,
//! вложенные и нумерованные списки, чек-листы, блоки кода, цитаты, таблицы,
//! горизонтальные линии, инлайн-стили (`**жирный**`, `*курсив*`, `` `код` ``,
//! `~~зачёркнутый~~`), ссылки и автоссылки, экранирование и простые HTML-теги.

/// Является ли имя материала Markdown-документом.
pub fn is_markdown_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".md") || lower.ends_with(".markdown")
}

/// Фрагмент инлайн-текста с оформлением.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub strike: bool,
    pub link: Option<String>,
}

impl Span {
    fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    fn styled(text: impl Into<String>, style: &Style) -> Self {
        Self {
            text: text.into(),
            bold: style.bold,
            italic: style.italic,
            code: style.code,
            strike: style.strike,
            link: style.link.clone(),
        }
    }
}

/// Элемент списка (плоский список с уровнем вложенности).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListItem {
    pub level: usize,
    pub marker: String,
    pub checked: Option<bool>,
    pub spans: Vec<Span>,
}

/// Блок Markdown-документа.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Heading {
        level: u8,
        spans: Vec<Span>,
    },
    Paragraph(Vec<Span>),
    List {
        items: Vec<ListItem>,
    },
    Code {
        language: Option<String>,
        code: String,
    },
    Quote {
        blocks: Vec<Block>,
    },
    Table {
        headers: Vec<Vec<Span>>,
        rows: Vec<Vec<Vec<Span>>>,
    },
    Rule,
}

#[derive(Debug, Clone, Default)]
struct Style {
    bold: bool,
    italic: bool,
    code: bool,
    strike: bool,
    link: Option<String>,
}

/// Разобрать Markdown-документ в последовательность блоков.
pub fn parse_markdown(source: &str) -> Vec<Block> {
    let normalized = source.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.lines().collect();
    parse_lines(&lines)
}

fn parse_lines(lines: &[&str]) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut index = 0usize;

    while index < lines.len() {
        let line = lines[index];
        if line.trim().is_empty() {
            index += 1;
            continue;
        }

        if let Some((fence_char, fence_len, language)) = fence_start(line) {
            index += 1;
            let mut code_lines: Vec<&str> = Vec::new();
            while index < lines.len() && !is_fence_close(lines[index], fence_char, fence_len) {
                code_lines.push(lines[index]);
                index += 1;
            }
            if index < lines.len() {
                index += 1;
            }
            blocks.push(Block::Code {
                language,
                code: code_lines.join("\n"),
            });
            continue;
        }

        if let Some((level, text)) = parse_atx_heading(line) {
            blocks.push(Block::Heading {
                level,
                spans: parse_inline(text),
            });
            index += 1;
            continue;
        }

        if let Some(level) = setext_level(lines, index) {
            blocks.push(Block::Heading {
                level,
                spans: parse_inline(line.trim()),
            });
            index += 2;
            continue;
        }

        if is_horizontal_rule(line) {
            blocks.push(Block::Rule);
            index += 1;
            continue;
        }

        if is_quote_line(line) {
            let mut inner: Vec<&str> = Vec::new();
            while index < lines.len() && is_quote_line(lines[index]) {
                inner.push(strip_quote(lines[index]));
                index += 1;
            }
            let quote_blocks = parse_lines(&inner);
            blocks.push(Block::Quote {
                blocks: quote_blocks,
            });
            continue;
        }

        if is_table_start(lines, index) {
            let (table, next) = parse_table(lines, index);
            blocks.push(table);
            index = next;
            continue;
        }

        if parse_list_marker(line).is_some() {
            let (list, next) = parse_list(lines, index);
            blocks.push(list);
            index = next;
            continue;
        }

        let mut paragraph_lines: Vec<&str> = Vec::new();
        while index < lines.len() {
            let current = lines[index];
            if current.trim().is_empty() {
                break;
            }
            if !paragraph_lines.is_empty() && starts_new_block(lines, index) {
                break;
            }
            paragraph_lines.push(current);
            index += 1;
        }
        let text = join_paragraph(&paragraph_lines);
        let spans = parse_inline(&text);
        if !spans.is_empty() {
            blocks.push(Block::Paragraph(spans));
        }
    }

    blocks
}

fn join_paragraph(lines: &[&str]) -> String {
    let mut out = String::new();
    let mut hard_break = false;
    for (position, raw) in lines.iter().enumerate() {
        let line = raw.trim_start();
        let hard = line.ends_with("  ") || line.ends_with('\\');
        let mut content = line.trim_end();
        if content.ends_with('\\') {
            content = content[..content.len() - 1].trim_end();
        }
        if position > 0 {
            out.push(if hard_break { '\n' } else { ' ' });
        }
        out.push_str(content);
        hard_break = hard;
    }
    out
}

fn starts_new_block(lines: &[&str], index: usize) -> bool {
    let line = lines[index];
    line.trim().is_empty()
        || fence_start(line).is_some()
        || parse_atx_heading(line).is_some()
        || is_horizontal_rule(line)
        || is_quote_line(line)
        || parse_list_marker(line).is_some()
        || is_table_start(lines, index)
}

fn fence_start(line: &str) -> Option<(char, usize, Option<String>)> {
    let trimmed = line.trim_start();
    let ch = trimmed.chars().next()?;
    if ch != '`' && ch != '~' {
        return None;
    }
    let run = trimmed.chars().take_while(|&c| c == ch).count();
    if run < 3 {
        return None;
    }
    let info = trimmed[run..].trim();
    let language = if info.is_empty() {
        None
    } else {
        Some(info.split_whitespace().next().unwrap_or(info).to_string())
    };
    Some((ch, run, language))
}

fn is_fence_close(line: &str, ch: char, min_len: usize) -> bool {
    let trimmed = line.trim();
    let run = trimmed.chars().take_while(|&c| c == ch).count();
    run >= min_len && trimmed[run..].trim().is_empty()
}

fn parse_atx_heading(line: &str) -> Option<(u8, &str)> {
    let trimmed = line.trim_start();
    let hashes = trimmed.chars().take_while(|&c| c == '#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let rest = &trimmed[hashes..];
    if !rest.is_empty() && !rest.starts_with(' ') && !rest.starts_with('\t') {
        return None;
    }
    let mut content = rest.trim();
    let trailing_hashes = content.chars().rev().take_while(|&c| c == '#').count();
    if trailing_hashes > 0 {
        let before = content[..content.len() - trailing_hashes].trim_end();
        if before.is_empty() || content[..content.len() - trailing_hashes].ends_with(' ') {
            content = before;
        }
    }
    Some((hashes as u8, content.trim()))
}

fn setext_level(lines: &[&str], index: usize) -> Option<u8> {
    if index + 1 >= lines.len() {
        return None;
    }
    let current = lines[index];
    if current.trim().is_empty()
        || fence_start(current).is_some()
        || parse_atx_heading(current).is_some()
        || is_horizontal_rule(current)
        || is_quote_line(current)
        || parse_list_marker(current).is_some()
    {
        return None;
    }
    let underline = lines[index + 1].trim();
    if underline.is_empty() {
        return None;
    }
    if underline.chars().all(|c| c == '=') {
        Some(1)
    } else if underline.chars().all(|c| c == '-') {
        Some(2)
    } else {
        None
    }
}

fn is_horizontal_rule(line: &str) -> bool {
    let compact: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.len() < 3 {
        return false;
    }
    let first = compact.chars().next().unwrap_or(' ');
    if first != '-' && first != '*' && first != '_' {
        return false;
    }
    compact.chars().all(|c| c == first)
}

fn is_quote_line(line: &str) -> bool {
    line.trim_start().starts_with('>')
}

fn strip_quote(line: &str) -> &str {
    let trimmed = line.trim_start();
    let rest = trimmed.strip_prefix('>').unwrap_or(trimmed);
    rest.strip_prefix(' ').unwrap_or(rest)
}

fn indent_info(line: &str) -> (usize, usize) {
    let mut columns = 0usize;
    let mut offset = 0usize;
    for ch in line.chars() {
        match ch {
            ' ' => {
                columns += 1;
                offset += 1;
            }
            '\t' => {
                columns += 4;
                offset += 1;
            }
            _ => break,
        }
    }
    (columns, offset)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MarkerKind {
    Bullet,
    Ordered(u64),
    Task(bool),
}

fn parse_list_marker(line: &str) -> Option<(usize, MarkerKind, &str)> {
    let (indent, offset) = indent_info(line);
    let rest = &line[offset..];
    if rest.is_empty() {
        return None;
    }

    let mut chars = rest.chars();
    let first = chars.next()?;

    let (kind, content) = if first == '-' || first == '*' || first == '+' {
        let next = chars.next();
        if next.is_some() && !next.map(|c| c.is_whitespace()).unwrap_or(false) {
            return None;
        }
        let after = &rest[first.len_utf8()..];
        (MarkerKind::Bullet, after.trim_start())
    } else if first.is_ascii_digit() {
        let digit_len = rest.chars().take_while(|c| c.is_ascii_digit()).count();
        let after_digits = &rest[digit_len..];
        let delimiter = after_digits.chars().next()?;
        if delimiter != '.' && delimiter != ')' {
            return None;
        }
        let after_delimiter = &after_digits[delimiter.len_utf8()..];
        if !after_delimiter.is_empty()
            && !after_delimiter.starts_with(' ')
            && !after_delimiter.starts_with('\t')
        {
            return None;
        }
        let number = rest[..digit_len].parse::<u64>().unwrap_or(1);
        (MarkerKind::Ordered(number), after_delimiter.trim_start())
    } else {
        return None;
    };

    if let Some(rest_task) = content.strip_prefix("[ ]") {
        if rest_task.is_empty() || rest_task.starts_with(char::is_whitespace) {
            return Some((indent, MarkerKind::Task(false), rest_task.trim_start()));
        }
    }
    if let Some(rest_task) = content
        .strip_prefix("[x]")
        .or_else(|| content.strip_prefix("[X]"))
    {
        if rest_task.is_empty() || rest_task.starts_with(char::is_whitespace) {
            return Some((indent, MarkerKind::Task(true), rest_task.trim_start()));
        }
    }

    Some((indent, kind, content))
}

fn parse_list(lines: &[&str], start: usize) -> (Block, usize) {
    let mut items: Vec<ListItem> = Vec::new();
    let mut stack: Vec<(usize, u64)> = Vec::new();
    let mut index = start;

    while index < lines.len() {
        let line = lines[index];
        if line.trim().is_empty() {
            break;
        }

        let Some((indent, kind, content)) = parse_list_marker(line) else {
            break;
        };

        while stack
            .last()
            .map(|(value, _)| *value > indent)
            .unwrap_or(false)
        {
            stack.pop();
        }
        if stack
            .last()
            .map(|(value, _)| *value < indent)
            .unwrap_or(true)
        {
            let start_number = match kind {
                MarkerKind::Ordered(number) => number,
                _ => 1,
            };
            stack.push((indent, start_number));
        }
        let level = stack.len().saturating_sub(1);

        let marker = match kind {
            MarkerKind::Bullet => "•".to_string(),
            MarkerKind::Ordered(number) => {
                let counter = if let Some((_, next)) = stack.last_mut() {
                    let current = *next;
                    *next += 1;
                    if current == 0 {
                        number
                    } else {
                        current
                    }
                } else {
                    number
                };
                format!("{counter}.")
            }
            MarkerKind::Task(checked) => {
                if checked {
                    "☑".to_string()
                } else {
                    "☐".to_string()
                }
            }
        };
        let checked = match kind {
            MarkerKind::Task(flag) => Some(flag),
            _ => None,
        };

        let mut spans = parse_inline(content);
        let mut next_index = index + 1;
        while next_index < lines.len() {
            let continuation = lines[next_index];
            if continuation.trim().is_empty() {
                break;
            }
            if starts_new_block(lines, next_index) {
                break;
            }
            let more = parse_inline(continuation.trim());
            push_span(&mut spans, Span::plain(" "));
            for span in more {
                push_span(&mut spans, span);
            }
            next_index += 1;
        }

        items.push(ListItem {
            level,
            marker,
            checked,
            spans,
        });
        index = next_index;
    }

    (Block::List { items }, index)
}

fn split_table_row(line: &str) -> Vec<String> {
    let trimmed = line.trim().trim_start_matches('|').trim_end_matches('|');
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut chars = trimmed.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' && chars.peek() == Some(&'|') {
            current.push('|');
            chars.next();
        } else if ch == '|' {
            cells.push(current.trim().to_string());
            current.clear();
        } else {
            current.push(ch);
        }
    }
    cells.push(current.trim().to_string());
    cells
}

fn is_table_separator(line: &str) -> Option<usize> {
    if !line.contains('|') {
        return None;
    }
    let cells = split_table_row(line);
    if cells.is_empty() {
        return None;
    }
    for cell in &cells {
        let mut value = cell.trim();
        if let Some(rest) = value.strip_prefix(':') {
            value = rest;
        }
        if let Some(rest) = value.strip_suffix(':') {
            value = rest;
        }
        if value.len() < 3 || !value.chars().all(|c| c == '-') {
            return None;
        }
    }
    Some(cells.len())
}

fn is_table_start(lines: &[&str], index: usize) -> bool {
    if index + 1 >= lines.len() || !lines[index].contains('|') {
        return false;
    }
    match is_table_separator(lines[index + 1]) {
        Some(columns) => split_table_row(lines[index]).len() == columns,
        None => false,
    }
}

fn parse_table(lines: &[&str], start: usize) -> (Block, usize) {
    let header_cells = split_table_row(lines[start]);
    let columns = header_cells.len();
    let headers = header_cells
        .iter()
        .map(|cell| parse_inline(cell))
        .collect::<Vec<_>>();

    let mut rows: Vec<Vec<Vec<Span>>> = Vec::new();
    let mut index = start + 2;
    while index < lines.len() {
        let line = lines[index];
        if line.trim().is_empty() || !line.contains('|') || fence_start(line).is_some() {
            break;
        }
        let mut cells = split_table_row(line);
        cells.resize(columns, String::new());
        cells.truncate(columns);
        rows.push(cells.iter().map(|cell| parse_inline(cell)).collect());
        index += 1;
    }

    (Block::Table { headers, rows }, index)
}

/// Разобрать инлайн-разметку абзаца/заголовка/ячейки.
pub fn parse_inline(text: &str) -> Vec<Span> {
    let mut spans = Vec::new();
    parse_inline_into(text, &Style::default(), &mut spans);
    spans
}

fn parse_inline_into(text: &str, style: &Style, out: &mut Vec<Span>) {
    let mut buffer = String::new();
    let mut index = 0usize;

    while index < text.len() {
        let rest = &text[index..];
        let ch = rest.chars().next().unwrap_or('\0');
        let ch_len = ch.len_utf8();

        match ch {
            '\\' => {
                if let Some(next) = rest[ch_len..].chars().next() {
                    if next.is_ascii_punctuation() {
                        buffer.push(next);
                        index += ch_len + next.len_utf8();
                        continue;
                    }
                }
                buffer.push('\\');
                index += ch_len;
            }
            '`' => {
                let ticks = rest.chars().take_while(|&c| c == '`').count();
                let after = &rest[ticks..];
                if let Some(close) = find_backtick_close(after, ticks) {
                    flush_buffer(&mut buffer, style, out);
                    let raw = &after[..close];
                    let mut code = raw;
                    if code.len() >= 2
                        && code.starts_with(' ')
                        && code.ends_with(' ')
                        && code.chars().any(|c| c != ' ')
                    {
                        code = &code[1..code.len() - 1];
                    }
                    let mut code_style = style.clone();
                    code_style.code = true;
                    push_span(out, Span::styled(code, &code_style));
                    index += ticks + close + ticks;
                    continue;
                }
                buffer.extend(std::iter::repeat('`').take(ticks));
                index += ticks;
            }
            '!' if rest.starts_with("![") => {
                if let Some((label, url, consumed)) = parse_link_like(rest, 1) {
                    flush_buffer(&mut buffer, style, out);
                    let mut image_style = style.clone();
                    image_style.link = Some(url);
                    image_style.italic = true;
                    let alt = if label.trim().is_empty() {
                        "изображение".to_string()
                    } else {
                        format!("[изображение: {}]", label.trim())
                    };
                    push_span(out, Span::styled(alt, &image_style));
                    index += consumed;
                    continue;
                }
                buffer.push('!');
                index += ch_len;
            }
            '[' => {
                if let Some((label, url, consumed)) = parse_link_like(rest, 0) {
                    flush_buffer(&mut buffer, style, out);
                    let mut link_style = style.clone();
                    link_style.link = Some(url);
                    parse_inline_into(label, &link_style, out);
                    index += consumed;
                    continue;
                }
                buffer.push('[');
                index += ch_len;
            }
            '~' if rest.starts_with("~~") => {
                let after = &rest[2..];
                if let Some(close) = find_closing_delimiter(after, "~~", '~') {
                    flush_buffer(&mut buffer, style, out);
                    let mut inner = style.clone();
                    inner.strike = true;
                    parse_inline_into(&after[..close], &inner, out);
                    index += 2 + close + 2;
                    continue;
                }
                buffer.push('~');
                index += ch_len;
            }
            '*' | '_' => {
                let run = rest.chars().take_while(|&c| c == ch).count();
                let prev = text[..index].chars().next_back();
                let prev_alnum = prev.map(|c| c.is_alphanumeric()).unwrap_or(false);
                let next_after_run = rest[run..].chars().next();
                let next_is_space = next_after_run.map(|c| c.is_whitespace()).unwrap_or(true);
                let intraword_underscore = ch == '_' && prev_alnum;
                if next_is_space || intraword_underscore {
                    buffer.extend(std::iter::repeat(ch).take(run));
                    index += run;
                    continue;
                }
                let delim_len = if run >= 3 { 3 } else { run };
                let delimiter: String = std::iter::repeat(ch).take(delim_len).collect();
                let after = &rest[delim_len..];
                if let Some(close) = find_closing_delimiter(after, &delimiter, ch) {
                    flush_buffer(&mut buffer, style, out);
                    let mut inner = style.clone();
                    if delim_len >= 2 {
                        inner.bold = true;
                    }
                    if delim_len == 1 || delim_len >= 3 {
                        inner.italic = true;
                    }
                    parse_inline_into(&after[..close], &inner, out);
                    index += delim_len + close + delim_len;
                    continue;
                }
                buffer.extend(std::iter::repeat(ch).take(run));
                index += run;
            }
            '<' => {
                if let Some(close) = rest.find('>') {
                    let inner = rest[1..close].trim();
                    if inner.starts_with("http://")
                        || inner.starts_with("https://")
                        || inner.starts_with("mailto:")
                    {
                        flush_buffer(&mut buffer, style, out);
                        let mut link_style = style.clone();
                        link_style.link = Some(inner.to_string());
                        push_span(out, Span::styled(inner, &link_style));
                        index += close + 1;
                        continue;
                    }
                    if inner.contains('@') && !inner.contains(' ') {
                        flush_buffer(&mut buffer, style, out);
                        let mut link_style = style.clone();
                        link_style.link = Some(format!("mailto:{inner}"));
                        push_span(out, Span::styled(inner, &link_style));
                        index += close + 1;
                        continue;
                    }
                    let is_tag = inner.starts_with('/')
                        || inner.starts_with('!')
                        || inner
                            .chars()
                            .next()
                            .map(|c| c.is_ascii_alphabetic())
                            .unwrap_or(false);
                    if is_tag {
                        flush_buffer(&mut buffer, style, out);
                        let lower = inner.to_ascii_lowercase();
                        if lower == "br" || lower == "br/" || lower == "br /" {
                            push_span(out, Span::styled("\n", style));
                        }
                        index += close + 1;
                        continue;
                    }
                }
                buffer.push('<');
                index += ch_len;
            }
            '&' => {
                let mut decoded = None;
                for (entity, value) in [
                    ("&amp;", "&"),
                    ("&lt;", "<"),
                    ("&gt;", ">"),
                    ("&quot;", "\""),
                    ("&#39;", "'"),
                    ("&nbsp;", " "),
                ] {
                    if rest.starts_with(entity) {
                        decoded = Some((entity.len(), value));
                        break;
                    }
                }
                if let Some((len, value)) = decoded {
                    buffer.push_str(value);
                    index += len;
                } else {
                    buffer.push('&');
                    index += ch_len;
                }
            }
            '\n' => {
                buffer.push('\n');
                index += ch_len;
            }
            _ => {
                buffer.push(ch);
                index += ch_len;
            }
        }
    }

    flush_buffer(&mut buffer, style, out);
}

fn flush_buffer(buffer: &mut String, style: &Style, out: &mut Vec<Span>) {
    if buffer.is_empty() {
        return;
    }
    let text = std::mem::take(buffer);
    push_span(out, Span::styled(text, style));
}

fn push_span(out: &mut Vec<Span>, span: Span) {
    if span.text.is_empty() {
        return;
    }
    if let Some(last) = out.last_mut() {
        if last.bold == span.bold
            && last.italic == span.italic
            && last.code == span.code
            && last.strike == span.strike
            && last.link == span.link
        {
            last.text.push_str(&span.text);
            return;
        }
    }
    out.push(span);
}

fn find_backtick_close(after: &str, ticks: usize) -> Option<usize> {
    let needle = "`".repeat(ticks);
    let mut from = 0usize;
    while let Some(relative) = after[from..].find(&needle) {
        let position = from + relative;
        let next_is_tick = after[position + ticks..].starts_with('`');
        let prev_is_tick = after[..position].ends_with('`');
        if !next_is_tick && !prev_is_tick {
            return Some(position);
        }
        from = position + 1;
    }
    None
}

fn is_escaped(text: &str, position: usize) -> bool {
    let mut backslashes = 0usize;
    for ch in text[..position].chars().rev() {
        if ch == '\\' {
            backslashes += 1;
        } else {
            break;
        }
    }
    backslashes % 2 == 1
}

fn find_closing_delimiter(after: &str, delimiter: &str, ch: char) -> Option<usize> {
    let delimiter_chars = delimiter.chars().count();
    let mut from = 0usize;
    while let Some(relative) = after[from..].find(delimiter) {
        let position = from + relative;
        if is_escaped(after, position) {
            from = position + delimiter.len();
            continue;
        }
        let prev_same = after[..position].ends_with(ch);
        let next_char = after[position + delimiter.len()..].chars().next();
        let next_same = next_char == Some(ch);
        let adjacent_ok = match delimiter_chars {
            1 | 2 => !prev_same && !next_same,
            _ => !prev_same,
        };
        let underscore_ok = ch != '_'
            || !next_char
                .map(|value| value.is_alphanumeric())
                .unwrap_or(false);
        if adjacent_ok && underscore_ok {
            return Some(position);
        }
        from = position + delimiter.len();
    }
    None
}

fn parse_link_like(text: &str, bracket_offset: usize) -> Option<(&str, String, usize)> {
    let bracket_start = bracket_offset;
    let close_bracket = text[bracket_start..].find(']')? + bracket_start;
    if text.as_bytes().get(close_bracket + 1) != Some(&b'(') {
        return None;
    }
    let paren_start = close_bracket + 1;
    let mut depth = 0usize;
    let mut close_paren = None;
    for (offset, ch) in text[paren_start..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    close_paren = Some(paren_start + offset);
                    break;
                }
            }
            _ => {}
        }
    }
    let close_paren = close_paren?;
    let label = &text[bracket_start + 1..close_bracket];
    let raw_target = text[paren_start + 1..close_paren].trim();
    let url = if raw_target.starts_with('<') {
        raw_target
            .trim_start_matches('<')
            .split('>')
            .next()
            .unwrap_or("")
            .to_string()
    } else {
        raw_target
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    };
    if url.is_empty() {
        return None;
    }
    Some((label, url, close_paren + 1))
}

// ---------------------------------------------------------------------------
// HTML-рендерер (для отчёта CLI/Desktop и самостоятельного HTML-отчёта)
// ---------------------------------------------------------------------------

/// Экранировать текст для вставки в HTML (текст и значения атрибутов).
fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Разрешённые схемы ссылок: http(s), mailto, якоря и относительные пути.
fn safe_url(url: &str) -> Option<&str> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let allowed = lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("mailto:")
        || trimmed.starts_with('#')
        || (trimmed.starts_with('/') && !trimmed.starts_with("//"));
    allowed.then_some(trimmed)
}

fn render_spans_html(spans: &[Span]) -> String {
    let mut out = String::new();
    for span in spans {
        let mut html = escape_html(&span.text);
        if span.text.contains('\n') {
            html = html.replace('\n', "<br>");
        }
        if span.code {
            html = format!("<code>{html}</code>");
        }
        if span.italic {
            html = format!("<em>{html}</em>");
        }
        if span.bold {
            html = format!("<strong>{html}</strong>");
        }
        if span.strike {
            html = format!("<del>{html}</del>");
        }
        if let Some(link) = &span.link {
            if let Some(url) = safe_url(link) {
                html = format!(
                    "<a href=\"{}\" rel=\"noopener noreferrer\">{html}</a>",
                    escape_html(url)
                );
            }
        }
        out.push_str(&html);
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HtmlListKind {
    Unordered,
    Ordered,
    Tasks,
}

fn list_kind(item: &ListItem) -> HtmlListKind {
    if item.checked.is_some() {
        return HtmlListKind::Tasks;
    }
    let trimmed = item.marker.trim_end_matches('.');
    if !trimmed.is_empty() && trimmed.chars().all(|c| c.is_ascii_digit()) {
        HtmlListKind::Ordered
    } else {
        HtmlListKind::Unordered
    }
}

fn open_list_html(kind: HtmlListKind) -> &'static str {
    match kind {
        HtmlListKind::Unordered => "<ul>",
        HtmlListKind::Ordered => "<ol>",
        HtmlListKind::Tasks => "<ul class=\"task-list\">",
    }
}

fn close_list_html(kind: HtmlListKind) -> &'static str {
    match kind {
        HtmlListKind::Ordered => "</ol>",
        HtmlListKind::Unordered | HtmlListKind::Tasks => "</ul>",
    }
}

fn render_list_level_html(items: &[ListItem], index: &mut usize, level: usize, out: &mut String) {
    while *index < items.len() && items[*index].level == level {
        let kind = list_kind(&items[*index]);
        out.push_str(open_list_html(kind));
        while *index < items.len()
            && items[*index].level == level
            && list_kind(&items[*index]) == kind
        {
            let item = &items[*index];
            match item.checked {
                Some(true) => {
                    out.push_str("<li class=\"task done\"><span class=\"task-box\">☑</span> ");
                }
                Some(false) => {
                    out.push_str("<li class=\"task\"><span class=\"task-box\">☐</span> ");
                }
                None => out.push_str("<li>"),
            }
            out.push_str(&render_spans_html(&item.spans));
            *index += 1;
            if *index < items.len() && items[*index].level > level {
                let child_level = items[*index].level;
                render_list_level_html(items, index, child_level, out);
            }
            out.push_str("</li>");
        }
        out.push_str(close_list_html(kind));
    }
}

fn render_blocks_html(blocks: &[Block]) -> String {
    let mut out = String::new();
    for block in blocks {
        match block {
            Block::Heading { level, spans } => {
                let level = (*level).clamp(1, 6);
                out.push_str(&format!(
                    "<h{level}>{}</h{level}>",
                    render_spans_html(spans)
                ));
            }
            Block::Paragraph(spans) => {
                out.push_str(&format!("<p>{}</p>", render_spans_html(spans)));
            }
            Block::List { items } => {
                let mut index = 0usize;
                if !items.is_empty() {
                    let first_level = items[0].level;
                    render_list_level_html(items, &mut index, first_level, &mut out);
                }
            }
            Block::Code { language, code } => {
                let class = language
                    .as_deref()
                    .map(|value| {
                        let safe: String = value
                            .chars()
                            .filter(|c| {
                                c.is_ascii_alphanumeric() || matches!(c, '+' | '#' | '-' | '_')
                            })
                            .collect();
                        if safe.is_empty() {
                            String::new()
                        } else {
                            format!(" class=\"language-{}\"", escape_html(&safe))
                        }
                    })
                    .unwrap_or_default();
                out.push_str(&format!(
                    "<pre><code{class}>{}</code></pre>",
                    escape_html(code)
                ));
            }
            Block::Quote { blocks } => {
                out.push_str(&format!(
                    "<blockquote>{}</blockquote>",
                    render_blocks_html(blocks)
                ));
            }
            Block::Table { headers, rows } => {
                out.push_str("<div class=\"table-wrap\"><table><thead><tr>");
                for header in headers {
                    out.push_str(&format!("<th>{}</th>", render_spans_html(header)));
                }
                out.push_str("</tr></thead>");
                if !rows.is_empty() {
                    out.push_str("<tbody>");
                    for row in rows {
                        out.push_str("<tr>");
                        for cell in row {
                            out.push_str(&format!("<td>{}</td>", render_spans_html(cell)));
                        }
                        out.push_str("</tr>");
                    }
                    out.push_str("</tbody>");
                }
                out.push_str("</table></div>");
            }
            Block::Rule => out.push_str("<hr>"),
        }
    }
    out
}

/// Отрендерить Markdown в безопасный HTML-фрагмент (блоки).
///
/// Весь пользовательский текст экранируется; небезопасные ссылки
/// (`javascript:`, `data:` и т. п.) остаются текстом без `<a href>`.
pub fn render_markdown_html(source: &str) -> String {
    let blocks = parse_markdown(source);
    if blocks.is_empty() {
        return String::new();
    }
    render_blocks_html(&blocks)
}

/// Отрендерить только инлайн-разметку Markdown в HTML (без `<p>`).
pub fn render_inline_html(text: &str) -> String {
    render_spans_html(&parse_inline(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_of(spans: &[Span]) -> String {
        spans.iter().map(|span| span.text.as_str()).collect()
    }

    #[test]
    fn markdown_names_are_detected() {
        assert!(is_markdown_name("README.md"));
        assert!(is_markdown_name("docs/Guide.MD"));
        assert!(is_markdown_name("notes.markdown"));
        assert!(!is_markdown_name("notes.txt"));
        assert!(!is_markdown_name("package.json"));
    }

    #[test]
    fn headings_and_setext_are_parsed() {
        let blocks =
            parse_markdown("# Заголовок\n\n## Раздел ##\n\nПодзаголовок\n===\n\nЕщё один\n---\n");
        assert!(matches!(
            &blocks[0],
            Block::Heading { level: 1, spans } if text_of(spans) == "Заголовок"
        ));
        assert!(matches!(
            &blocks[1],
            Block::Heading { level: 2, spans } if text_of(spans) == "Раздел"
        ));
        assert!(matches!(
            &blocks[2],
            Block::Heading { level: 1, spans } if text_of(spans) == "Подзаголовок"
        ));
        assert!(matches!(
            &blocks[3],
            Block::Heading { level: 2, spans } if text_of(spans) == "Ещё один"
        ));
    }

    #[test]
    fn inline_formatting_and_links_are_parsed() {
        let spans = parse_inline(
            "Обычный **жирный** и *курсив*, `код`, ~~удалить~~, [сайт](https://example.com) и <https://rust-lang.org>.",
        );
        assert_eq!(
            text_of(&spans),
            "Обычный жирный и курсив, код, удалить, сайт и https://rust-lang.org."
        );
        assert!(spans
            .iter()
            .any(|span| span.text == "жирный" && span.bold && !span.italic));
        assert!(spans
            .iter()
            .any(|span| span.text == "курсив" && span.italic && !span.bold));
        assert!(spans.iter().any(|span| span.text == "код" && span.code));
        assert!(spans
            .iter()
            .any(|span| span.text == "удалить" && span.strike));
        assert!(
            spans
                .iter()
                .any(|span| span.text == "сайт"
                    && span.link.as_deref() == Some("https://example.com"))
        );
        assert!(spans.iter().any(|span| {
            span.text == "https://rust-lang.org"
                && span.link.as_deref() == Some("https://rust-lang.org")
        }));
    }

    #[test]
    fn underscores_inside_words_are_not_italic() {
        let spans = parse_inline("snake_case_name и _курсив_ и __жирный__");
        let text = text_of(&spans);
        assert_eq!(text, "snake_case_name и курсив и жирный");
        assert!(spans
            .iter()
            .any(|span| span.text.contains("snake_case_name") && !span.italic));
        assert!(spans
            .iter()
            .any(|span| span.text == "курсив" && span.italic));
        assert!(spans.iter().any(|span| span.text == "жирный" && span.bold));
    }

    #[test]
    fn lists_are_nested_and_ordered() {
        let source =
            "- Первый\n  - Вложенный\n- Второй\n\n1. Один\n2. Два\n\n- [ ] Сделать\n- [x] Готово\n";
        let blocks = parse_markdown(source);
        let Block::List { items } = &blocks[0] else {
            panic!("ожидался список: {blocks:?}");
        };
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].marker, "•");
        assert_eq!(items[0].level, 0);
        assert_eq!(items[1].marker, "•");
        assert_eq!(items[1].level, 1);
        assert_eq!(items[2].level, 0);

        let Block::List { items: ordered } = &blocks[1] else {
            panic!("ожидался нумерованный список: {blocks:?}");
        };
        assert_eq!(ordered[0].marker, "1.");
        assert_eq!(ordered[1].marker, "2.");

        let Block::List { items: tasks } = &blocks[2] else {
            panic!("ожидался список задач: {blocks:?}");
        };
        assert_eq!(tasks[0].checked, Some(false));
        assert_eq!(tasks[0].marker, "☐");
        assert_eq!(tasks[1].checked, Some(true));
        assert_eq!(tasks[1].marker, "☑");
    }

    #[test]
    fn code_blocks_keep_content_and_language() {
        let source = "До\n\n```rust\nfn main() {\n    // *не курсив*\n}\n```\n\nПосле\n";
        let blocks = parse_markdown(source);
        assert_eq!(blocks.len(), 3);
        let Block::Code { language, code } = &blocks[1] else {
            panic!("ожидался блок кода: {blocks:?}");
        };
        assert_eq!(language.as_deref(), Some("rust"));
        assert_eq!(code, "fn main() {\n    // *не курсив*\n}");
        assert!(matches!(&blocks[2], Block::Paragraph(spans) if text_of(spans) == "После"));
    }

    #[test]
    fn quotes_tables_and_rules_are_parsed() {
        let source = "> Цитата **важная**\n> вторая строка\n\n| Поле | Значение |\n|---|---|\n| A | 1 |\n| B | 2 |\n\n---\n";
        let blocks = parse_markdown(source);
        let Block::Quote { blocks: inner } = &blocks[0] else {
            panic!("ожидалась цитата: {blocks:?}");
        };
        assert!(
            matches!(&inner[0], Block::Paragraph(spans) if text_of(spans) == "Цитата важная вторая строка")
        );

        let Block::Table { headers, rows } = &blocks[1] else {
            panic!("ожидалась таблица: {blocks:?}");
        };
        assert_eq!(headers.len(), 2);
        assert_eq!(text_of(&headers[0]), "Поле");
        assert_eq!(text_of(&headers[1]), "Значение");
        assert_eq!(rows.len(), 2);
        assert_eq!(text_of(&rows[1][0]), "B");
        assert_eq!(text_of(&rows[1][1]), "2");
        assert!(matches!(blocks[2], Block::Rule));
    }

    #[test]
    fn paragraphs_join_lines_and_keep_hard_breaks() {
        let blocks =
            parse_markdown("Первая строка\nвторая строка\n\nСтрока с переносом  \nпродолжение\n");
        assert!(matches!(
            &blocks[0],
            Block::Paragraph(spans) if text_of(spans) == "Первая строка вторая строка"
        ));
        assert!(matches!(
            &blocks[1],
            Block::Paragraph(spans) if text_of(spans) == "Строка с переносом\nпродолжение"
        ));
    }

    #[test]
    fn escaped_markers_and_html_tags_are_handled() {
        let spans = parse_inline("\\*не курсив\\*, <b>жирный</b> и &amp; <br> перенос");
        assert_eq!(text_of(&spans), "*не курсив*, жирный и & \n перенос");
        assert!(spans.iter().all(|span| !span.italic));
    }
    #[test]
    fn html_renderer_handles_blocks_inlines_and_links() {
        let source = "# Заголовок\n\nТекст **жирный** и *курсив*, `код`, ~~удалить~~, [сайт](https://example.com).\n\n- Пункт\n  - Вложенный\n\n1. Один\n2. Два\n\n- [x] Готово\n- [ ] Нет\n\n> Цитата\n\n```rust\nfn main() {}\n```\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n---\n";
        let html = render_markdown_html(source);
        assert!(html.contains("<h1>Заголовок</h1>"));
        assert!(html.contains("<strong>жирный</strong>"));
        assert!(html.contains("<em>курсив</em>"));
        assert!(html.contains("<code>код</code>"));
        assert!(html.contains("<del>удалить</del>"));
        assert!(
            html.contains("<a href=\"https://example.com\" rel=\"noopener noreferrer\">сайт</a>")
        );
        assert!(html.contains("<ul><li>Пункт<ul><li>Вложенный</li></ul></li></ul>"));
        assert!(html.contains("<ol><li>Один</li><li>Два</li></ol>"));
        assert!(html.contains("<ul class=\"task-list\"><li class=\"task done\">"));
        assert!(html.contains("<li class=\"task\"><span class=\"task-box\">☐</span> Нет</li>"));
        assert!(html.contains("<blockquote><p>Цитата</p></blockquote>"));
        assert!(html.contains("<pre><code class=\"language-rust\">fn main() {}</code></pre>"));
        assert!(html.contains("<table><thead><tr><th>A</th><th>B</th></tr></thead>"));
        assert!(html.contains("<td>1</td>"));
        assert!(html.contains("<hr>"));
    }

    #[test]
    fn html_renderer_escapes_markup_and_blocks_unsafe_links() {
        let html = render_markdown_html(
            "<script>alert(1)</script> и <b>жирный</b> и [клик](javascript:alert(1)) и [ok](https://example.com/?a=1&b=\"2\")",
        );
        assert!(!html.contains("<script"));
        assert!(!html.contains("<b>"));
        assert!(html.contains("alert(1)"));
        assert!(html.contains("жирный"));
        assert!(!html.to_lowercase().contains("href=\"javascript:"));
        assert!(html.contains("клик"));
        assert!(html.contains("href=\"https://example.com/?a=1&amp;b=&quot;2&quot;\""));
        assert_eq!(render_inline_html("**x** <i>"), "<strong>x</strong> ");
        assert_eq!(render_markdown_html(""), "");
    }
}
