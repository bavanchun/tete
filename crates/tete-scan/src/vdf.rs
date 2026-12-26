//! The text format Steam keeps its lists in: names in quotes, each followed by
//! a value in quotes or by a block in braces.

use std::fs::File;
use std::io::Read;
use std::iter::Peekable;
use std::path::Path;
use std::str::Chars;

const MOST_BYTES: u64 = 32 << 20;
const DEEPEST: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Text(String),
    Block(Block),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Block(Vec<(String, Value)>);

impl Block {
    /// `None` if the file is missing, too large or does not follow the format
    /// to the end.
    pub fn read(path: &Path) -> Option<Self> {
        let mut text = String::new();
        let mut file = File::open(path).ok()?.take(MOST_BYTES + 1);
        file.read_to_string(&mut text).ok()?;
        (text.len() as u64 <= MOST_BYTES).then(|| Self::parse(&text))?
    }

    fn parse(text: &str) -> Option<Self> {
        block(&mut text.trim_start_matches('\u{feff}').chars().peekable(), 0)
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        self.0.iter().find_map(|(key, value)| match value {
            Value::Text(text) if key.eq_ignore_ascii_case(name) => Some(text.as_str()),
            _ => None,
        })
    }

    pub fn number(&self, name: &str) -> Option<u64> {
        self.text(name)?.parse().ok()
    }

    pub fn block(&self, name: &str) -> Option<&Self> {
        self.blocks().find_map(|(key, block)| key.eq_ignore_ascii_case(name).then_some(block))
    }

    pub fn blocks(&self) -> impl Iterator<Item = (&str, &Self)> {
        self.0.iter().filter_map(|(key, value)| match value {
            Value::Block(block) => Some((key.as_str(), block)),
            Value::Text(_) => None,
        })
    }
}

enum Token {
    Text(String),
    Open,
    Close,
}

/// `Some(None)` is the end of the text, `None` something that does not belong.
fn token(chars: &mut Peekable<Chars>) -> Option<Option<Token>> {
    loop {
        match chars.next() {
            None => return Some(None),
            Some(c) if c.is_whitespace() => {}
            Some('{') => return Some(Some(Token::Open)),
            Some('}') => return Some(Some(Token::Close)),
            Some('"') => return Some(Some(Token::Text(quoted(chars)?))),
            Some('/') if chars.peek() == Some(&'/') => {
                chars.by_ref().find(|c| *c == '\n');
            }
            Some(_) => return None,
        }
    }
}

fn quoted(chars: &mut Peekable<Chars>) -> Option<String> {
    let mut text = String::new();
    loop {
        match chars.next()? {
            '"' => return Some(text),
            '\\' => text.push(match chars.next()? {
                'n' => '\n',
                't' => '\t',
                other => other,
            }),
            c => text.push(c),
        }
    }
}

fn block(chars: &mut Peekable<Chars>, depth: usize) -> Option<Block> {
    if depth > DEEPEST {
        return None;
    }
    let mut entries = Vec::new();
    loop {
        let name = match token(chars)? {
            Some(Token::Text(name)) => name,
            Some(Token::Close) if depth > 0 => break,
            None if depth == 0 => break,
            _ => return None,
        };
        let value = match token(chars)?? {
            Token::Text(text) => Value::Text(text),
            Token::Open => Value::Block(block(chars, depth + 1)?),
            Token::Close => return None,
        };
        entries.push((name, value));
    }
    Some(Block(entries))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_blocks_and_escapes_are_read() {
        let text = "// made by hand\n\"AppState\"\n{\n\t\"name\"\t\t\"Trò \\\"chơi\\\"\"\n\t\"UserConfig\" { \"path\" \"D:\\\\Game\" }\n\t\"LastPlayed\" \"1700000000\"\n}\n";
        let file = Block::parse(text).unwrap();
        let app = file.block("appstate").unwrap();
        assert_eq!(app.text("name"), Some("Trò \"chơi\""));
        assert_eq!(app.number("lastplayed"), Some(1_700_000_000));
        let path = app.block("UserConfig").and_then(|block| block.text("path"));
        assert_eq!(path, Some(r"D:\Game"));
    }

    #[test]
    fn a_damaged_list_is_no_list() {
        for text in ["\"a\" {", "\"a\"", "\"a\" \"b", "}", "\"a\" { \"b\" } }", "a b"] {
            assert_eq!(Block::parse(text), None, "{text}");
        }
        assert_eq!(Block::parse(&"\"a\" {".repeat(100_000)), None);
        assert_eq!(Block::parse(""), Some(Block::default()));
    }
}
