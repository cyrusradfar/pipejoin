//! Shell pipeline lexer: literal words, raw spans, and unsupported-syntax detection.

/// One raw stage span from the pipeline input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawStage {
    /// Original stage substring (without the unquoted `|` separator).
    pub raw: String,
    /// Decoded shell words of the stage.
    pub words: Vec<String>,
}

/// Result of lexing a pipeline string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LexOutcome {
    /// A simple pipeline with at least one stage.
    Parsed(Vec<RawStage>),
    /// Unsupported or malformed shell syntax; hand the whole input to `/bin/sh`.
    WholeFallback,
    /// Input is empty or whitespace only.
    Empty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quote {
    None,
    Single,
    Double,
}

const RESERVED: &[&str] = &[
    "!", "{", "}", "case", "do", "done", "elif", "else", "esac", "fi", "for", "if", "in", "then",
    "until", "while", "select", "time", "coproc", "function", "[[", "]]",
];

struct Lexer<'a> {
    src: &'a [u8],
    pos: usize,
    stage_start: usize,
    quote: Quote,
    words: Vec<String>,
    word: Vec<u8>,
    in_word: bool,
    stages: Vec<RawStage>,
}

fn fallback<T>() -> Result<T, ()> {
    Err(())
}

fn is_blank(byte: u8) -> bool {
    byte == b' ' || byte == b'\t'
}

fn is_meta(byte: u8) -> bool {
    matches!(
        byte,
        b'$' | b'`' | b'&' | b';' | b'<' | b'>' | b'(' | b')' | b'*' | b'?' | b'['
    )
}

fn is_reserved(word: &str) -> bool {
    RESERVED.contains(&word)
}

impl<'a> Lexer<'a> {
    fn new(src: &'a [u8]) -> Self {
        Self {
            src,
            pos: 0,
            stage_start: 0,
            quote: Quote::None,
            words: Vec::new(),
            word: Vec::new(),
            in_word: false,
            stages: Vec::new(),
        }
    }

    fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let byte = self.peek()?;
        self.pos += 1;
        Some(byte)
    }

    fn start_word(&mut self) {
        self.in_word = true;
        self.word.clear();
    }

    fn push_byte(&mut self, byte: u8) {
        if !self.in_word {
            self.start_word();
        }
        self.word.push(byte);
    }

    fn finish_word(&mut self) -> Result<(), ()> {
        if !self.in_word {
            return Ok(());
        }
        let decoded = std::str::from_utf8(&self.word).map_err(|_| ())?.to_owned();
        self.words.push(decoded);
        self.word.clear();
        self.in_word = false;
        Ok(())
    }

    fn finish_stage(&mut self) -> Result<(), ()> {
        self.finish_word()?;
        if self.words.is_empty() {
            return fallback();
        }
        if !self.words[0].is_empty() && is_reserved(&self.words[0]) {
            return fallback();
        }
        let raw = std::str::from_utf8(&self.src[self.stage_start..self.pos]).map_err(|_| ())?;
        let words = std::mem::take(&mut self.words);
        self.stages.push(RawStage {
            raw: raw.to_owned(),
            words,
        });
        Ok(())
    }

    fn step_single(&mut self) -> Result<(), ()> {
        let byte = self.bump().ok_or(())?;
        if byte == b'\'' {
            self.quote = Quote::None;
            return Ok(());
        }
        self.word.push(byte);
        Ok(())
    }

    fn step_double_escape(&mut self) -> Result<(), ()> {
        let next = self.bump().ok_or(())?;
        if next == b'\n' {
            return Ok(());
        }
        if matches!(next, b'$' | b'`' | b'"' | b'\\') {
            self.word.push(next);
            return Ok(());
        }
        self.word.push(b'\\');
        self.word.push(next);
        Ok(())
    }

    fn step_double(&mut self) -> Result<(), ()> {
        let byte = self.bump().ok_or(())?;
        match byte {
            b'"' => self.quote = Quote::None,
            b'\\' => self.step_double_escape()?,
            b'$' | b'`' => return fallback(),
            _ => self.word.push(byte),
        }
        Ok(())
    }

    fn step_unquoted_escape(&mut self) -> Result<(), ()> {
        let next = self.bump().ok_or(())?;
        if next == b'\n' {
            return fallback();
        }
        self.push_byte(next);
        Ok(())
    }

    fn step_pipe(&mut self) -> Result<(), ()> {
        let pipe_pos = self.pos.saturating_sub(1);
        self.pos = pipe_pos;
        self.finish_stage()?;
        self.pos = pipe_pos + 1;
        self.quote = Quote::None;
        self.stage_start = self.pos;
        Ok(())
    }

    fn step_unquoted(&mut self) -> Result<(), ()> {
        let byte = self.bump().ok_or(())?;
        if is_blank(byte) {
            self.finish_word()?;
            return Ok(());
        }
        let at_start = !self.in_word;
        match byte {
            b'|' => self.step_pipe(),
            b'\n' => fallback(),
            b'\'' => {
                self.push_byte_empty();
                self.quote = Quote::Single;
                Ok(())
            }
            b'"' => {
                self.push_byte_empty();
                self.quote = Quote::Double;
                Ok(())
            }
            b'\\' => self.step_unquoted_escape(),
            b'#' | b'~' if at_start => fallback(),
            b if is_meta(b) => fallback(),
            b => {
                self.push_byte(b);
                Ok(())
            }
        }
    }

    fn push_byte_empty(&mut self) {
        if !self.in_word {
            self.start_word();
        }
    }

    fn run(mut self) -> Result<Vec<RawStage>, ()> {
        while let Some(byte) = self.peek() {
            match self.quote {
                Quote::Single => self.step_single()?,
                Quote::Double => self.step_double()?,
                Quote::None => {
                    let _ = byte;
                    self.step_unquoted()?;
                }
            }
        }
        if self.quote != Quote::None {
            return fallback();
        }
        self.finish_stage()?;
        Ok(self.stages)
    }
}

/// Lex a shell pipeline string.
#[must_use]
pub fn lex(input: &str) -> LexOutcome {
    if input.trim().is_empty() {
        return LexOutcome::Empty;
    }
    if input.trim_start().starts_with('#') {
        return LexOutcome::WholeFallback;
    }
    match Lexer::new(input.as_bytes()).run() {
        Ok(stages) if !stages.is_empty() => LexOutcome::Parsed(stages),
        Ok(_) | Err(()) => LexOutcome::WholeFallback,
    }
}

#[cfg(test)]
mod tests {
    use super::{LexOutcome, lex};

    fn words(input: &str) -> Vec<Vec<String>> {
        match lex(input) {
            LexOutcome::Parsed(stages) => stages.into_iter().map(|s| s.words).collect(),
            other => panic!("expected parsed, got {other:?}"),
        }
    }

    fn assert_fallback(input: &str) {
        assert_eq!(lex(input), LexOutcome::WholeFallback, "input {input:?}");
    }

    #[test]
    fn empty_and_whitespace() {
        assert_eq!(lex(""), LexOutcome::Empty);
        assert_eq!(lex(" \t \n"), LexOutcome::Empty);
    }

    #[test]
    fn splits_pipes_and_preserves_raw_spans() {
        let LexOutcome::Parsed(stages) = lex("cat in | grep 'a b' | wc -l") else {
            panic!("expected parsed");
        };
        assert_eq!(stages.len(), 3);
        assert_eq!(stages[0].raw, "cat in ");
        assert_eq!(stages[1].raw, " grep 'a b' ");
        assert_eq!(stages[2].raw, " wc -l");
        assert_eq!(stages[1].words, vec!["grep", "a b"]);
        assert_eq!(
            stages
                .iter()
                .map(|s| s.raw.as_str())
                .collect::<Vec<_>>()
                .join("|"),
            "cat in | grep 'a b' | wc -l"
        );
    }

    #[test]
    fn posix_quotes_and_escapes() {
        assert_eq!(
            words(r"awk '{print $1}'"),
            vec![vec!["awk".to_owned(), "{print $1}".to_owned()]]
        );
        assert_eq!(
            words(r#"grep "a\$b" | cat"#),
            vec![
                vec!["grep".to_owned(), "a$b".to_owned()],
                vec!["cat".to_owned()]
            ]
        );
        assert_eq!(
            words(r#"grep "\q" | cat"#),
            vec![
                vec!["grep".to_owned(), "\\q".to_owned()],
                vec!["cat".to_owned()]
            ]
        );
        assert_eq!(
            words(r"grep a\ b | cat"),
            vec![
                vec!["grep".to_owned(), "a b".to_owned()],
                vec!["cat".to_owned()]
            ]
        );
    }

    #[test]
    fn adjacent_quotes_join_words() {
        assert_eq!(
            words("gre''p 'x'\"y\" | cat"),
            vec![
                vec!["grep".to_owned(), "xy".to_owned()],
                vec!["cat".to_owned()]
            ]
        );
        assert_eq!(
            words("cat '' | wc -l"),
            vec![
                vec!["cat".to_owned(), String::new()],
                vec!["wc".to_owned(), "-l".to_owned()]
            ]
        );
    }

    #[test]
    fn double_quote_backslash_rules() {
        assert_eq!(
            words("cat \"a\\\"b\\\\c\\$d\\`e\" | cat"),
            vec![
                vec!["cat".to_owned(), "a\"b\\c$d`e".to_owned()],
                vec!["cat".to_owned()]
            ]
        );
        assert_eq!(words("cat \"a\\nb\" | cat")[0][1], "a\\nb");
    }

    #[test]
    fn quoted_dollar_and_pipe_are_data() {
        assert_eq!(
            words("cat 'a|b' | cat"),
            vec![
                vec!["cat".to_owned(), "a|b".to_owned()],
                vec!["cat".to_owned()]
            ]
        );
        assert_eq!(words("grep '$1' | cat")[0][1], "$1");
    }

    #[test]
    fn unsupported_constructs_fall_back() {
        for bad in [
            "cat a && grep b",
            "cat a || grep b",
            "cat a; grep b",
            "cat a & grep b",
            "cat a > out",
            "cat a < in",
            "cat $(echo a)",
            "cat `echo a`",
            "cat $VAR",
            "cat $1",
            "grep *.rs",
            "grep ?",
            "grep [ab]",
            "cat ~/x",
            "cat f # comment",
            "(cat a)",
            "cat a\n| grep b",
            "cat \\\n a",
            "if true; then cat; fi",
            "! grep x",
            "{ cat a; }",
            "time cat",
            "case x",
            "function f",
            "[[ x ]]",
            "cat a |",
            "| cat a",
            "cat a ||| grep b",
            "cat 'unterminated",
            "cat \"unterminated",
            "cat \\",
            "cat a || grep b",
        ] {
            assert_fallback(bad);
        }
    }

    #[test]
    fn quoted_reserved_or_meta_words_are_data() {
        assert_eq!(words("grep 'if' | cat")[0][1], "if");
        assert_eq!(words("grep '*' | cat")[0][1], "*");
        assert_eq!(words("grep '#' | cat")[0][1], "#");
        assert_eq!(words("grep '~' | cat")[0][1], "~");
    }

    #[test]
    fn comments_only_at_word_start() {
        assert_eq!(words("grep a#b | cat")[0][1], "a#b");
    }
}
