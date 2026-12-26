//! The command line.

use tete_core::Lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Run,
    Help,
    Version,
    ResetTerminal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Pictures,
    Characters,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Args {
    pub mode: Mode,
    pub demo: bool,
    pub still: bool,
    pub timings: bool,
    pub lang: Option<Lang>,
    pub look: Option<Look>,
}

pub const HELP: &str = "\
Tê Tê, a calm caretaker for your PC.

Usage: tete [options]

  --demo              look around with an invented PC, nothing real is touched
  --lang <vi|en>      language for this run
  --still             keep the scenery still
  --look <pixels|blocks>
                      how to draw the scenery; found out by itself if left out
  --timings           print how fast it drew after closing
  --reset-terminal    repair the terminal after a crash
  --version           print the version
  --help              print this text

Press ? inside Tê Tê for all keys.
";

impl Args {
    pub fn parse(words: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut args = Self::default();
        let mut words = words.into_iter();
        while let Some(word) = words.next() {
            let (name, attached) = match word.split_once('=') {
                Some((name, value)) => (name.to_owned(), Some(value.to_owned())),
                None => (word, None),
            };
            let mut value = |expected: &str| {
                attached.clone().or_else(|| words.next()).ok_or(format!("{name} needs one of: {expected}"))
            };
            match name.as_str() {
                "--demo" => args.demo = true,
                "--still" => args.still = true,
                "--timings" => args.timings = true,
                "--lang" => {
                    args.lang = Some(match value("vi, en")?.as_str() {
                        "vi" => Lang::Vi,
                        "en" => Lang::En,
                        other => return Err(format!("unknown language: {other}")),
                    });
                }
                "--look" => {
                    args.look = Some(match value("pixels, blocks")?.as_str() {
                        "pixels" => Look::Pictures,
                        "blocks" => Look::Characters,
                        other => return Err(format!("unknown look: {other}")),
                    });
                }
                "--reset-terminal" => args.mode = Mode::ResetTerminal,
                "--version" | "-V" => args.mode = Mode::Version,
                "--help" | "-h" => args.mode = Mode::Help,
                other => return Err(format!("unknown option: {other}")),
            }
        }
        Ok(args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Args, String> {
        Args::parse(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn options_can_be_combined() {
        let args = parse("--demo --lang en --look=blocks --still").unwrap();
        assert!(args.demo && args.still && !args.timings);
        assert_eq!(args.lang, Some(Lang::En));
        assert_eq!(args.look, Some(Look::Characters));
        assert_eq!(args.mode, Mode::Run);
    }

    #[test]
    fn mistakes_are_named() {
        assert!(parse("--dmeo").unwrap_err().contains("--dmeo"));
        assert!(parse("--lang").unwrap_err().contains("vi, en"));
        assert!(parse("--lang fr").unwrap_err().contains("fr"));
    }
}
