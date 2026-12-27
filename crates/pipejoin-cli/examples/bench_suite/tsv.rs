//! TSV parsing, serialization, and field escaping.
//!
//! Fields are separated by tabs. Backslash, tab, newline, and carriage return
//! are escaped so multi-line values (such as raw `--explain` output) round-trip.

/// Escape one field for TSV output.
pub(crate) fn escape_field(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

/// Unescape one TSV field.
pub(crate) fn unescape_field(value: &str) -> Result<String, String> {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        let Some(next) = chars.next() else {
            return Err("dangling escape in TSV field".to_owned());
        };
        match next {
            '\\' => out.push('\\'),
            't' => out.push('\t'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            other => return Err(format!("unknown TSV escape \\{other}")),
        }
    }
    Ok(out)
}

/// Render one row (including trailing newline).
pub(crate) fn render_row(fields: &[String]) -> String {
    let escaped: Vec<String> = fields.iter().map(|field| escape_field(field)).collect();
    let mut line = escaped.join("\t");
    line.push('\n');
    line
}

/// Render a table with headers and rows.
pub(crate) fn render_table(headers: &[String], rows: &[Vec<String>]) -> String {
    let mut out = render_row(headers);
    for row in rows {
        out.push_str(&render_row(row));
    }
    out
}

/// A parsed TSV table with named headers.
#[derive(Debug, Clone)]
pub(crate) struct Table {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl Table {
    /// Parse TSV text. Empty lines are rejected unless they are the final
    /// newline; rows must match the header column count.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let mut lines = text.lines();
        let Some(header_line) = lines.next() else {
            return Err("empty TSV input".to_owned());
        };
        let headers = parse_line(header_line)?;
        let mut rows = Vec::new();
        for (index, line) in lines.enumerate() {
            if line.is_empty() {
                continue;
            }
            let fields = parse_line(line)?;
            if fields.len() != headers.len() {
                return Err(format!(
                    "TSV row {}: expected {} fields, found {}",
                    index + 2,
                    headers.len(),
                    fields.len()
                ));
            }
            rows.push(fields);
        }
        Ok(Self { headers, rows })
    }

    /// Find a column index by name.
    pub(crate) fn column(&self, name: &str) -> Result<usize, String> {
        self.headers
            .iter()
            .position(|header| header == name)
            .ok_or_else(|| format!("missing TSV column: {name}"))
    }

    /// Verify that the headers match the expected column list exactly.
    pub(crate) fn require_headers(&self, expected: &[&str]) -> Result<(), String> {
        if self.headers.len() != expected.len()
            || self
                .headers
                .iter()
                .zip(expected)
                .any(|(actual, want)| actual != want)
        {
            return Err(format!("unexpected TSV headers: {:?}", self.headers));
        }
        Ok(())
    }
}

fn parse_line(line: &str) -> Result<Vec<String>, String> {
    line.split('\t').map(unescape_field).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_escapes_tabs_newlines_and_backslashes() {
        let headers = vec!["a".to_owned(), "b".to_owned()];
        let rows = vec![vec![
            "plain".to_owned(),
            "tab\there\nnew line\\end\r".to_owned(),
        ]];
        let text = render_table(&headers, &rows);
        let table = match Table::parse(&text) {
            Ok(table) => table,
            Err(error) => panic!("parse failed: {error}"),
        };
        assert_eq!(table.headers, headers);
        assert_eq!(table.rows, rows);
        assert_eq!(render_table(&table.headers, &table.rows), text);
    }

    #[test]
    fn rejects_bad_field_counts_and_escapes() {
        let table = Table::parse("a\tb\n1\n");
        assert!(table.is_err());
        assert!(unescape_field("bad\\q").is_err());
        assert!(unescape_field("dangling\\").is_err());
        assert!(Table::parse("").is_err());
    }

    #[test]
    fn require_headers_checks_exact_order() {
        let table = match Table::parse("a\tb\n") {
            Ok(table) => table,
            Err(error) => panic!("parse failed: {error}"),
        };
        assert!(table.require_headers(&["a", "b"]).is_ok());
        assert!(table.require_headers(&["b", "a"]).is_err());
        assert!(table.column("a").is_ok());
        assert!(table.column("missing").is_err());
    }
}
