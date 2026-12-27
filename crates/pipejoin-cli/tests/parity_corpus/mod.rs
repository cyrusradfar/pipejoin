//! Upstream parity corpus adaptors.
//!
//! Snapshots are fetched into `target/corpus/` by `scripts/fetch-parity-corpus.sh`.
//! These adaptors only extract in-scope input bytes plus supported pipeline forms;
//! expected outputs from upstream tests are never used as oracles.

use std::path::{Path, PathBuf};

/// One adapted upstream case.
#[derive(Debug, Clone)]
pub struct CorpusCase {
    /// Upstream suite name (`coreutils`, `grep`, `gawk`, `jq`, `jsonsuite`).
    pub suite: &'static str,
    /// Upstream snapshot reference (tag/commit).
    pub reference: String,
    /// Upstream file relative to the snapshot.
    pub file: String,
    /// Case identifier within the upstream file.
    pub case_id: String,
    /// Supported shell pipeline (arguments already single-quoted).
    pub pipeline: String,
    /// Raw input bytes from the upstream snapshot.
    pub input: Vec<u8>,
}

/// Per-suite adaptation totals.
#[derive(Debug, Clone)]
pub struct SuiteReport {
    /// Suite name.
    pub suite: &'static str,
    /// Adapted cases.
    pub cases: usize,
    /// Skipped upstream entries/files.
    pub skipped: usize,
    /// Documented skip notes.
    pub notes: Vec<String>,
}

struct SuiteBuilder {
    report: SuiteReport,
    cases: Vec<CorpusCase>,
}

impl SuiteBuilder {
    fn new(suite: &'static str) -> Self {
        Self {
            report: SuiteReport {
                suite,
                cases: 0,
                skipped: 0,
                notes: Vec::new(),
            },
            cases: Vec::new(),
        }
    }

    fn push(&mut self, case: CorpusCase) {
        self.report.cases += 1;
        self.cases.push(case);
    }

    fn skip(&mut self, count: usize) {
        self.report.skipped += count;
    }

    fn note(&mut self, note: &str) {
        self.report.notes.push(note.to_owned());
    }
}

fn shell_quote(text: &str) -> String {
    pipejoin_cli::shell_single_quote(text)
}

fn command_pipeline(command: &str, args: &[String]) -> String {
    if args.is_empty() {
        return command.to_owned();
    }
    let quoted: Vec<String> = args.iter().map(|arg| shell_quote(arg)).collect();
    format!("{command} {}", quoted.join(" "))
}

fn supported_stage(command: &str, args: &[String]) -> Option<String> {
    let pipeline = command_pipeline(command, args);
    let probe = format!("cat | {pipeline}");
    pipejoin_cli::eligible_stage_commands(&probe).map(|_| pipeline)
}

fn find_prefixed_dir(root: &Path, prefix: &str) -> Result<PathBuf, String> {
    let entries = std::fs::read_dir(root)
        .map_err(|error| format!("corpus: cannot read {}: {error}", root.display()))?;
    let mut matches = Vec::new();
    for entry in entries {
        let path = entry
            .map_err(|error| format!("corpus: read dir error: {error}"))?
            .path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if path.is_dir() && name.starts_with(prefix) {
            matches.push(path);
        }
    }
    matches.sort();
    matches.into_iter().next().ok_or_else(|| {
        format!(
            "corpus: missing snapshot directory {prefix}* under {}",
            root.display()
        )
    })
}

/// Adapt all pinned snapshots under `corpus_dir` (`target/corpus`).
pub fn adapt_corpus(corpus_dir: &Path) -> Result<(Vec<CorpusCase>, Vec<SuiteReport>), String> {
    let src = corpus_dir.join("src");
    let mut cases = Vec::new();
    let mut reports = Vec::new();
    for builder in [
        adapt_coreutils(&src)?,
        adapt_grep(&src)?,
        adapt_gawk(&src)?,
        adapt_jq(&src)?,
        adapt_jsonsuite(corpus_dir)?,
    ] {
        cases.extend(builder.cases);
        reports.push(builder.report);
    }
    Ok((cases, reports))
}

// ---------------------------------------------------------------------------
// GNU coreutils (Perl test tables)
// ---------------------------------------------------------------------------

fn skip_perl_string(bytes: &[u8], start: usize, quote: u8) -> Option<usize> {
    let mut index = start + 1;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\\' {
            index += 2;
            continue;
        }
        if byte == quote {
            return Some(index + 1);
        }
        index += 1;
    }
    None
}

fn skip_perl_comment(bytes: &[u8], start: usize) -> usize {
    let mut index = start;
    while index < bytes.len() && bytes[index] != b'\n' {
        index += 1;
    }
    index
}

fn find_matching_paren(bytes: &[u8], open: usize) -> Option<usize> {
    let mut depth = 1_usize;
    let mut index = open + 1;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\'' || byte == b'"' {
            index = skip_perl_string(bytes, index, byte)?;
            continue;
        }
        if byte == b'#' {
            index = skip_perl_comment(bytes, index);
            continue;
        }
        if byte == b'(' {
            depth += 1;
        } else if byte == b')' {
            depth -= 1;
            if depth == 0 {
                return Some(index);
            }
        }
        index += 1;
    }
    None
}

fn find_matching_bracket(bytes: &[u8], open: usize) -> Option<usize> {
    let mut depth = 1_usize;
    let mut index = open + 1;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\'' || byte == b'"' {
            index = skip_perl_string(bytes, index, byte)?;
            continue;
        }
        if byte == b'#' {
            index = skip_perl_comment(bytes, index);
            continue;
        }
        if byte == b'[' {
            depth += 1;
        } else if byte == b']' {
            depth -= 1;
            if depth == 0 {
                return Some(index);
            }
        }
        index += 1;
    }
    None
}

fn perl_array_blocks(text: &str, variable: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let needle = format!("@{variable}");
    let mut blocks = Vec::new();
    let mut search = 0_usize;
    while let Some(relative) = text[search..].find(&needle) {
        let start = search + relative;
        let line_start = text[..start].rfind('\n').map_or(0, |index| index + 1);
        if text[line_start..start].contains('#') {
            search = start + needle.len();
            continue;
        }
        let after_name = start + needle.len();
        let trimmed_offset = text[after_name..]
            .find(|ch: char| !ch.is_whitespace())
            .map_or(text.len(), |offset| after_name + offset);
        if bytes.get(trimmed_offset) != Some(&b'=') {
            search = after_name;
            continue;
        }
        let mut cursor = trimmed_offset + 1;
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if bytes.get(cursor) != Some(&b'(') {
            search = after_name;
            continue;
        }
        let Some(close) = find_matching_paren(bytes, cursor) else {
            break;
        };
        blocks.push(text[cursor + 1..close].to_owned());
        search = close + 1;
    }
    blocks
}

fn split_top_level(text: &str, delimiter: u8) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut parts = Vec::new();
    let mut start = 0_usize;
    let mut index = 0_usize;
    let mut curly = 0_i32;
    let mut bracket = 0_i32;
    let mut paren = 0_i32;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\'' || byte == b'"' {
            if let Some(next) = skip_perl_string(bytes, index, byte) {
                index = next;
                continue;
            }
            break;
        }
        if byte == b'#' {
            index = skip_perl_comment(bytes, index);
            continue;
        }
        match byte {
            b'{' => curly += 1,
            b'}' => curly -= 1,
            b'[' => bracket += 1,
            b']' => bracket -= 1,
            b'(' => paren += 1,
            b')' => paren -= 1,
            other if other == delimiter && curly == 0 && bracket == 0 && paren == 0 => {
                parts.push(text[start..index].trim().to_owned());
                start = index + 1;
            }
            _ => {}
        }
        index += 1;
    }
    parts.push(text[start..].trim().to_owned());
    parts.into_iter().filter(|part| !part.is_empty()).collect()
}

fn trim_perl_comments(text: &str) -> &str {
    let bytes = text.as_bytes();
    let mut index = 0_usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\'' || byte == b'"' {
            if let Some(next) = skip_perl_string(bytes, index, byte) {
                index = next;
                continue;
            }
            return text;
        }
        if byte == b'#' {
            return text[..index].trim();
        }
        index += 1;
    }
    text.trim()
}

fn simple_escape(byte: u8) -> Option<u8> {
    match byte {
        b'n' => Some(b'\n'),
        b't' => Some(b'\t'),
        b'r' => Some(b'\r'),
        b'f' => Some(0x0c),
        b'b' => Some(0x08),
        b'a' => Some(0x07),
        b'e' => Some(0x1b),
        b'\\' | b'"' | b'\'' | b'$' | b'@' => Some(byte),
        _ => None,
    }
}

fn parse_octal_escape(bytes: &[u8], start: usize) -> Option<(u8, usize)> {
    let mut value = 0_u32;
    let mut index = start;
    let mut digits = 0;
    while index < bytes.len() && digits < 3 && (b'0'..=b'7').contains(&bytes[index]) {
        value = value * 8 + u32::from(bytes[index] - b'0');
        index += 1;
        digits += 1;
    }
    if digits == 0 {
        return None;
    }
    Some((u8::try_from(value).ok()?, index))
}

fn parse_hex_escape(bytes: &[u8], start: usize) -> Option<(Vec<u8>, usize)> {
    if bytes.get(start) == Some(&b'{') {
        let mut value = 0_u32;
        let mut index = start + 1;
        let mut digits = 0;
        while index < bytes.len() && bytes[index] != b'}' {
            let digit = (bytes[index] as char).to_digit(16)?;
            value = value.checked_mul(16)?.checked_add(digit)?;
            index += 1;
            digits += 1;
        }
        if bytes.get(index) != Some(&b'}') || digits == 0 {
            return None;
        }
        let ch = char::from_u32(value)?;
        let mut buffer = [0_u8; 4];
        let encoded = ch.encode_utf8(&mut buffer).as_bytes().to_vec();
        return Some((encoded, index + 1));
    }
    let mut value = 0_u32;
    let mut index = start;
    let mut digits = 0;
    while index < bytes.len() && digits < 2 && bytes[index].is_ascii_hexdigit() {
        let digit = (bytes[index] as char).to_digit(16)?;
        value = value * 16 + digit;
        index += 1;
        digits += 1;
    }
    if digits == 0 {
        return None;
    }
    Some((vec![u8::try_from(value).ok()?], index))
}

fn parse_double_escape(bytes: &[u8], index: usize, out: &mut Vec<u8>) -> Option<usize> {
    let escaped = *bytes.get(index)?;
    if let Some(simple) = simple_escape(escaped) {
        out.push(simple);
        return Some(index + 1);
    }
    if (b'0'..=b'7').contains(&escaped) {
        let (byte, next) = parse_octal_escape(bytes, index)?;
        out.push(byte);
        return Some(next);
    }
    if escaped == b'x' {
        let (encoded, next) = parse_hex_escape(bytes, index + 1)?;
        out.extend_from_slice(&encoded);
        return Some(next);
    }
    out.push(escaped);
    Some(index + 1)
}

fn parse_perl_quoted(bytes: &[u8], start: usize) -> Option<(Vec<u8>, usize)> {
    let quote = *bytes.get(start)?;
    if quote != b'\'' && quote != b'"' {
        return None;
    }
    let mut out = Vec::new();
    let mut index = start + 1;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == quote {
            return Some((out, index + 1));
        }
        if byte != b'\\' {
            out.push(byte);
            index += 1;
            continue;
        }
        index += 1;
        if index >= bytes.len() {
            return None;
        }
        if quote == b'\'' {
            let escaped = bytes[index];
            if escaped == b'\\' || escaped == b'\'' {
                out.push(escaped);
            } else {
                out.push(b'\\');
                out.push(escaped);
            }
            index += 1;
        } else {
            index = parse_double_escape(bytes, index, &mut out)?;
        }
    }
    None
}

fn skip_perl_ws(bytes: &[u8], mut index: usize) -> usize {
    loop {
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index < bytes.len() && bytes[index] == b'#' {
            index = skip_perl_comment(bytes, index);
            continue;
        }
        return index;
    }
}

fn parse_term_base(bytes: &[u8], start: usize) -> Option<(Vec<u8>, usize)> {
    let index = skip_perl_ws(bytes, start);
    match bytes.get(index)? {
        b'\'' | b'"' => parse_perl_quoted(bytes, index),
        b'(' => {
            let close = find_matching_paren(bytes, index)?;
            let inner = std::str::from_utf8(&bytes[index + 1..close]).ok()?;
            Some((parse_perl_scalar(inner)?, close + 1))
        }
        _ => None,
    }
}

fn apply_perl_repeat(bytes: &[u8], index: usize, value: Vec<u8>) -> Option<(Vec<u8>, usize)> {
    let index = skip_perl_ws(bytes, index);
    if bytes.get(index) != Some(&b'x') {
        return Some((value, index));
    }
    let following = bytes.get(index + 1).copied();
    if !following.is_some_and(|byte| byte.is_ascii_whitespace() || byte.is_ascii_digit()) {
        return Some((value, index));
    }
    let index = skip_perl_ws(bytes, index + 1);
    let digits_start = index;
    let mut end = index;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if end == digits_start {
        return None;
    }
    let count_text = std::str::from_utf8(&bytes[digits_start..end]).ok()?;
    let count: usize = count_text.parse().ok()?;
    if count > 100_000 {
        return None;
    }
    let mut repeated = value.clone();
    for _ in 1..count {
        repeated.extend_from_slice(&value);
    }
    Some((repeated, end))
}

fn parse_perl_term(bytes: &[u8], start: usize) -> Option<(Vec<u8>, usize)> {
    let (value, index) = parse_term_base(bytes, start)?;
    apply_perl_repeat(bytes, index, value)
}

fn parse_perl_scalar(expression: &str) -> Option<Vec<u8>> {
    let bytes = trim_perl_comments(expression).as_bytes();
    let mut index = 0_usize;
    let mut out = Vec::new();
    let mut saw_term = false;
    loop {
        index = skip_perl_ws(bytes, index);
        if index >= bytes.len() {
            break;
        }
        let (term, next) = parse_perl_term(bytes, index)?;
        out.extend_from_slice(&term);
        saw_term = true;
        index = skip_perl_ws(bytes, next);
        if index >= bytes.len() {
            break;
        }
        if bytes[index] != b'.' {
            return None;
        }
        index += 1;
    }
    saw_term.then_some(out)
}

fn perl_scalar_string(expression: &str) -> Option<String> {
    String::from_utf8(parse_perl_scalar(expression)?).ok()
}

fn parse_qw(element: &str) -> Option<Vec<String>> {
    let trimmed = element.trim();
    let rest = trimmed.strip_prefix("qw")?.trim_start();
    if !rest.starts_with('(') {
        return None;
    }
    let close = find_matching_paren(rest.as_bytes(), 0)?;
    if close != rest.len() - 1 {
        return None;
    }
    let inner = &rest[1..close];
    Some(inner.split_whitespace().map(str::to_owned).collect())
}

fn parse_perl_args(elements: &[String]) -> Option<(Vec<String>, Vec<String>)> {
    let mut direct = Vec::new();
    for element in elements {
        let trimmed = trim_perl_comments(element);
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("qw") {
            let tokens = parse_qw(trimmed)?;
            direct.extend(tokens);
        } else {
            direct.push(perl_scalar_string(trimmed)?);
        }
    }
    let mut split = Vec::new();
    for arg in &direct {
        let pieces: Vec<&str> = arg.split_whitespace().collect();
        if pieces.is_empty() {
            split.push(arg.clone());
        } else {
            split.extend(pieces.into_iter().map(str::to_owned));
        }
    }
    Some((direct, split))
}

fn parse_hash_element(element: &str) -> Option<(String, String)> {
    let trimmed = trim_perl_comments(element);
    if !trimmed.starts_with('{') || !trimmed.ends_with('}') {
        return None;
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    let pieces = split_top_level(inner, b',');
    if pieces.len() != 1 {
        return None;
    }
    let part = pieces.first()?;
    let bytes = part.as_bytes();
    let mut index = 0_usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\'' || byte == b'"' {
            index = skip_perl_string(bytes, index, byte)?;
            continue;
        }
        if byte == b'=' && bytes.get(index + 1) == Some(&b'>') {
            let key_text = part[..index].trim();
            let key = if key_text.starts_with(['\'', '"']) {
                perl_scalar_string(key_text)?
            } else {
                key_text.to_owned()
            };
            let value = part[index + 2..].trim().to_owned();
            return Some((key, value));
        }
        index += 1;
    }
    None
}

fn extract_perl_entries(block: &str) -> Vec<String> {
    let bytes = block.as_bytes();
    let mut entries = Vec::new();
    let mut index = 0_usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\'' || byte == b'"' {
            if let Some(next) = skip_perl_string(bytes, index, byte) {
                index = next;
                continue;
            }
            break;
        }
        if byte == b'#' {
            index = skip_perl_comment(bytes, index);
            continue;
        }
        if byte == b'[' {
            let Some(close) = find_matching_bracket(bytes, index) else {
                break;
            };
            entries.push(block[index + 1..close].to_owned());
            index = close + 1;
            continue;
        }
        index += 1;
    }
    entries
}

fn parse_coreutils_entry(
    entry: &str,
    command: &str,
    file: &str,
    reference: &str,
    builder: &mut SuiteBuilder,
) {
    let elements = split_top_level(entry, b',');
    let Some(name_expr) = elements.first() else {
        builder.skip(1);
        return;
    };
    let Some(name) = perl_scalar_string(name_expr) else {
        builder.skip(1);
        return;
    };
    let hash_index = elements
        .iter()
        .position(|element| element.trim().starts_with('{'));
    let (candidates, input) = if let Some(hash_index) = hash_index {
        let args_elements: Vec<String> = elements[1..]
            .iter()
            .filter(|element| !element.trim().starts_with('{'))
            .cloned()
            .collect();
        let mut input: Option<Vec<u8>> = None;
        let mut invalid = false;
        for element in &elements[hash_index..] {
            let Some((key, value)) = parse_hash_element(element) else {
                if element.trim().starts_with('{') {
                    invalid = true;
                }
                continue;
            };
            if key == "ENV" {
                invalid = true;
            }
            if key == "IN" || key == "IN_PIPE" {
                let trimmed = value.trim();
                if trimmed.starts_with('{') {
                    invalid = true;
                    continue;
                }
                let Some(bytes) = parse_perl_scalar(&value) else {
                    invalid = true;
                    continue;
                };
                input = Some(bytes);
            }
        }
        if invalid {
            builder.skip(1);
            return;
        }
        let Some(input) = input else {
            builder.skip(1);
            return;
        };
        let Some((direct, split)) = parse_perl_args(&args_elements) else {
            builder.skip(1);
            return;
        };
        (vec![direct, split], input)
    } else {
        // Tail's @tv table: [name, flags, input, expected, ...].
        if elements.len() < 3 {
            builder.skip(1);
            return;
        }
        let Some(flags) = perl_scalar_string(&elements[1]) else {
            builder.skip(1);
            return;
        };
        let Some(input) = parse_perl_scalar(&elements[2]) else {
            builder.skip(1);
            return;
        };
        let split: Vec<String> = flags.split_whitespace().map(str::to_owned).collect();
        let direct = if flags.trim().is_empty() {
            Vec::new()
        } else {
            vec![flags]
        };
        (vec![direct, split], input)
    };
    let mut pipeline = None;
    for args in candidates {
        if let Some(found) = supported_stage(command, &args) {
            pipeline = Some(found);
            break;
        }
    }
    let Some(pipeline) = pipeline else {
        builder.skip(1);
        return;
    };
    builder.push(CorpusCase {
        suite: "coreutils",
        reference: reference.to_owned(),
        file: file.to_owned(),
        case_id: name,
        pipeline,
        input,
    });
}

fn adapt_coreutils(src: &Path) -> Result<SuiteBuilder, String> {
    let root = find_prefixed_dir(src, "coreutils-")?;
    let reference = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("coreutils")
        .to_owned();
    let mut builder = SuiteBuilder::new("coreutils");
    let tables: &[(&str, &str, &str)] = &[
        ("tests/cut/cut.pl", "cut", "Tests"),
        ("tests/tr/tr.pl", "tr", "Tests"),
        ("tests/sort/sort.pl", "sort", "Tests"),
        ("tests/head/head.pl", "head", "Tests"),
        ("tests/tail/tail.pl", "tail", "tv"),
        ("tests/uniq/uniq.pl", "uniq", "Tests"),
        ("tests/wc/wc.pl", "wc", "Tests"),
    ];
    for (relative, command, variable) in tables {
        let path = root.join(relative);
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("corpus: cannot read {}: {error}", path.display()))?;
        let blocks = perl_array_blocks(&text, variable);
        if blocks.is_empty() {
            return Err(format!("corpus: no @{variable} table found in {relative}"));
        }
        let before = builder.cases.len();
        let mut entries = 0_usize;
        for block in blocks {
            for entry in extract_perl_entries(&block) {
                entries += 1;
                parse_coreutils_entry(&entry, command, relative, &reference, &mut builder);
            }
        }
        let adapted = builder.cases.len() - before;
        builder.note(&format!("{relative}: adapted {adapted} of {entries} rows"));
        if entries == 0 {
            builder.skip(1);
        }
    }
    let cat_dir = root.join("tests/cat");
    if let Ok(entries) = std::fs::read_dir(&cat_dir) {
        let mut files = 0_usize;
        for entry in entries.flatten() {
            if entry.path().extension().and_then(|ext| ext.to_str()) == Some("sh") {
                files += 1;
            }
        }
        builder.skip(files);
        builder
            .note("cat shell tests use flags/fifos/self-overwrite outside stdin-only cat surface");
    }
    builder.note(
        "Perl table rows skipped when flags/programs are unsupported or inputs are non-literal",
    );
    Ok(builder)
}

// ---------------------------------------------------------------------------
// GNU grep (BRE test tables)
// ---------------------------------------------------------------------------

fn adapt_grep_table(
    root: &Path,
    relative: &str,
    reference: &str,
    builder: &mut SuiteBuilder,
) -> Result<(), String> {
    let path = root.join(relative);
    let text = std::fs::read_to_string(&path)
        .map_err(|error| format!("corpus: cannot read {}: {error}", path.display()))?;
    for (line_index, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut fields = trimmed.splitn(3, '@');
        let status = fields.next().unwrap_or_default();
        let pattern = fields.next();
        let subject = fields.next();
        let (Some(pattern), Some(subject)) = (pattern, subject) else {
            builder.skip(1);
            continue;
        };
        let status_ok = status == "0" || status == "1";
        let pattern_has_bad = pattern.starts_with('-') || pattern.contains('\0');
        if !status_ok || pattern_has_bad {
            builder.skip(1);
            continue;
        }
        let args = vec!["-F".to_owned(), pattern.to_owned()];
        let Some(pipeline) = supported_stage("grep", &args) else {
            builder.skip(1);
            continue;
        };
        let mut input = subject.as_bytes().to_vec();
        input.push(b'\n');
        builder.push(CorpusCase {
            suite: "grep",
            reference: reference.to_owned(),
            file: relative.to_owned(),
            case_id: format!("line{}:{pattern}", line_index + 1),
            pipeline,
            input,
        });
    }
    Ok(())
}

fn adapt_grep(src: &Path) -> Result<SuiteBuilder, String> {
    let root = find_prefixed_dir(src, "grep-")?;
    let reference = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("grep")
        .to_owned();
    let mut builder = SuiteBuilder::new("grep");
    adapt_grep_table(&root, "tests/bre.tests", &reference, &mut builder)?;
    adapt_grep_table(&root, "tests/spencer1.tests", &reference, &mut builder)?;
    builder.note("BRE/ERE rows adapted only for status 0/1 as `grep -F` literal pipelines using upstream pattern/subject bytes");
    builder.note(
        "shell regression tests for regex/options/files/locales are out of scope and not adapted",
    );
    Ok(builder)
}

// ---------------------------------------------------------------------------
// GNU awk (test/*.awk + matching *.in)
// ---------------------------------------------------------------------------

fn strip_awk_comments(text: &str) -> String {
    let mut lines = Vec::new();
    for line in text.lines() {
        let bytes = line.as_bytes();
        let mut end = bytes.len();
        let mut index = 0_usize;
        let mut quote: Option<u8> = None;
        while index < bytes.len() {
            let byte = bytes[index];
            if let Some(active) = quote {
                if byte == b'\\' {
                    index += 2;
                    continue;
                }
                if byte == active {
                    quote = None;
                }
            } else if byte == b'"' || byte == b'\'' {
                quote = Some(byte);
            } else if byte == b'#' {
                end = index;
                break;
            }
            index += 1;
        }
        let stripped = line[..end].trim();
        if !stripped.is_empty() {
            lines.push(stripped);
        }
    }
    lines.join(" ")
}

fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn adapt_gawk(src: &Path) -> Result<SuiteBuilder, String> {
    let root = find_prefixed_dir(src, "gawk-")?;
    let reference = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("gawk")
        .to_owned();
    let test_dir = root.join("test");
    let mut builder = SuiteBuilder::new("gawk");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&test_dir)
        .map_err(|error| format!("corpus: cannot read {}: {error}", test_dir.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("awk"))
        .collect();
    files.sort();
    for path in files {
        let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
            builder.skip(1);
            continue;
        };
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let program = collapse_whitespace(&strip_awk_comments(&text));
        let args = vec![program.clone()];
        let Some(pipeline) = supported_stage("awk", &args) else {
            builder.skip(1);
            continue;
        };
        let input_path = test_dir.join(format!("{stem}.in"));
        let Ok(input) = std::fs::read(&input_path) else {
            builder.skip(1);
            continue;
        };
        builder.push(CorpusCase {
            suite: "gawk",
            reference: reference.clone(),
            file: format!("test/{stem}.awk"),
            case_id: stem.to_owned(),
            pipeline,
            input,
        });
    }
    builder.note("only awk programs reducing to supported print-field/sum forms with a matching .in fixture are adapted");
    Ok(builder)
}

// ---------------------------------------------------------------------------
// jq 1.7.1 (tests/jq.test simple paths)
// ---------------------------------------------------------------------------

fn valid_jq_path(filter: &str) -> bool {
    let Some(rest) = filter.strip_prefix('.') else {
        return false;
    };
    if rest.is_empty() {
        return false;
    }
    rest.split('.').all(|segment| {
        let mut bytes = segment.bytes();
        let Some(first) = bytes.next() else {
            return false;
        };
        (first.is_ascii_alphabetic() || first == b'_')
            && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    })
}

fn adapt_jq(src: &Path) -> Result<SuiteBuilder, String> {
    let root = find_prefixed_dir(src, "jq-")?;
    let reference = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("jq")
        .to_owned();
    let mut builder = SuiteBuilder::new("jq");
    let path = root.join("tests/jq.test");
    let text = std::fs::read_to_string(&path)
        .map_err(|error| format!("corpus: cannot read {}: {error}", path.display()))?;
    let lines: Vec<&str> = text.lines().collect();
    for (index, line) in lines.iter().enumerate() {
        let filter = line.trim();
        if !filter.starts_with('.') {
            continue;
        }
        if !valid_jq_path(filter) {
            builder.skip(1);
            continue;
        }
        let Some(input_line) = lines.get(index + 1) else {
            builder.skip(1);
            continue;
        };
        if input_line.trim().is_empty() || input_line.trim_start().starts_with('#') {
            builder.skip(1);
            continue;
        }
        let args = vec!["-r".to_owned(), filter.to_owned()];
        let Some(pipeline) = supported_stage("jq", &args) else {
            builder.skip(1);
            continue;
        };
        let mut input = input_line.as_bytes().to_vec();
        input.push(b'\n');
        builder.push(CorpusCase {
            suite: "jq",
            reference: reference.clone(),
            file: "tests/jq.test".to_owned(),
            case_id: format!("line{}:{filter}", index + 1),
            pipeline,
            input,
        });
    }
    if root.join("tests/shtest").is_file() {
        builder.skip(1);
    }
    builder.note(
        "jq.test adapted only for simple .identifier paths; shtest CLI/flag tests are out of scope",
    );
    Ok(builder)
}

// ---------------------------------------------------------------------------
// JSONTestSuite (pinned test_parsing files)
// ---------------------------------------------------------------------------

fn adapt_jsonsuite(corpus_dir: &Path) -> Result<SuiteBuilder, String> {
    let root = corpus_dir.join("raw/JSONTestSuite/test_parsing");
    let mut builder = SuiteBuilder::new("jsonsuite");
    let args = vec!["-r".to_owned(), ".a".to_owned()];
    let Some(pipeline) = supported_stage("jq", &args) else {
        return Err("corpus: jq -r '.a' adapter unexpectedly unsupported".to_owned());
    };
    let mut files: Vec<PathBuf> = std::fs::read_dir(&root)
        .map_err(|error| format!("corpus: cannot read {}: {error}", root.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("json"))
        .collect();
    files.sort();
    for path in files {
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            builder.skip(1);
            continue;
        };
        let input = std::fs::read(&path)
            .map_err(|error| format!("corpus: cannot read {}: {error}", path.display()))?;
        builder.push(CorpusCase {
            suite: "jsonsuite",
            reference: "JSONTestSuite commit 1ef36fa01286".to_owned(),
            file: format!("test_parsing/{name}"),
            case_id: name.trim_end_matches(".json").to_owned(),
            pipeline: pipeline.clone(),
            input,
        });
    }
    builder
        .note("selected y/n test_parsing fixtures adapted to supported jq -r '.a' path pipeline");
    Ok(builder)
}

#[cfg(test)]
mod tests {
    use super::{parse_perl_scalar, valid_jq_path};

    #[test]
    fn perl_scalar_handles_quotes_escapes_and_concat() {
        assert_eq!(parse_perl_scalar("'a'"), Some(b"a".to_vec()));
        assert_eq!(parse_perl_scalar("\"a\\nb\""), Some(b"a\nb".to_vec()));
        assert_eq!(parse_perl_scalar("\"x\" . 'y'"), Some(b"xy".to_vec()));
        assert_eq!(parse_perl_scalar("\"\\0\""), Some(vec![0]));
        assert_eq!(parse_perl_scalar("$in"), None);
    }

    #[test]
    fn jq_path_validation_matches_adapter() {
        assert!(valid_jq_path(".foo"));
        assert!(valid_jq_path(".foo.bar_1"));
        assert!(!valid_jq_path("."));
        assert!(!valid_jq_path(".foo[]"));
        assert!(!valid_jq_path("true"));
    }
}
