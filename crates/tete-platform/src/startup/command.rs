//! Takes a startup command line apart to see which program it is really about.

/// Programs that run something else, so their own name says nothing.
const HOSTS: [&str; 9] = [
    "cmd.exe",
    "conhost.exe",
    "cscript.exe",
    "explorer.exe",
    "msiexec.exe",
    "mshta.exe",
    "powershell.exe",
    "pwsh.exe",
    "wscript.exe",
];

/// What an entry starts.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Target<'a> {
    /// File name of the program, for looking it up. Empty when the command
    /// only names something that runs other things.
    pub exe: &'a str,
    /// The file that can say who made it.
    pub file: Option<&'a str>,
}

/// Splits a command line into the program and what follows it.
pub fn split(line: &str) -> (&str, &str) {
    let line = line.trim();
    if let Some(quoted) = line.strip_prefix('"') {
        let (program, rest) = quoted.split_once('"').unwrap_or((quoted, ""));
        return (program, rest.trim());
    }
    // Paths with spaces are often written without quotes, so the end of the
    // program's name is a better mark than the first space.
    let lower = line.to_ascii_lowercase();
    let end = lower
        .match_indices(".exe")
        .map(|(at, found)| at + found.len())
        .find(|&end| {
            lower[end..]
                .chars()
                .next()
                .is_none_or(char::is_whitespace)
        })
        .or_else(|| line.find(char::is_whitespace))
        .unwrap_or(line.len());
    (&line[..end], line[end..].trim())
}

pub fn target<'a>(program: &'a str, arguments: &'a str) -> Target<'a> {
    let exe = file_name(program);
    let is = |name: &str| exe.eq_ignore_ascii_case(name);
    if is("update.exe")
        && let Some(started) = argument_of(arguments, "--processStart")
    {
        // The updater that many programs start through. What it says about
        // itself is not about them.
        return Target {
            exe: file_name(started),
            file: None,
        };
    }
    if is("rundll32.exe") {
        let library = library(arguments);
        return Target {
            exe: library.map_or("", file_name),
            file: library,
        };
    }
    if HOSTS.iter().any(|host| is(host)) {
        return Target::default();
    }
    Target {
        exe,
        file: Some(program),
    }
}

/// The word, possibly quoted, that follows `flag`.
fn argument_of<'a>(arguments: &'a str, flag: &str) -> Option<&'a str> {
    let at = arguments.find(flag)? + flag.len();
    let rest = arguments[at..].trim_start_matches(['=', ' ']);
    let value = match rest.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next(),
        None => rest.split(' ').next(),
    };
    value.filter(|value| !value.is_empty())
}

/// The DLL in `rundll32 "x.dll",Entry arguments`.
fn library(arguments: &str) -> Option<&str> {
    let path = match arguments.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next(),
        None => arguments.split(',').next(),
    };
    path.map(str::trim).filter(|path| !path.is_empty())
}

pub fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// Replaces `%NAME%` the way Windows does: an unknown name stays as written.
pub fn expand(line: &str, lookup: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some((before, after)) = rest.split_once('%') {
        out.push_str(before);
        match after
            .split_once('%')
            .and_then(|(name, tail)| Some((lookup(name)?, tail)))
        {
            Some((value, tail)) => {
                out.push_str(&value);
                rest = tail;
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quoted_program_ends_at_the_quote() {
        assert_eq!(
            split(r#""C:\Program Files\A\a.exe" /background"#),
            (r"C:\Program Files\A\a.exe", "/background")
        );
    }

    #[test]
    fn an_unquoted_path_with_spaces_ends_at_exe() {
        assert_eq!(
            split(r"C:\Program Files\A B\a.EXE -min"),
            (r"C:\Program Files\A B\a.EXE", "-min")
        );
        assert_eq!(split("a.executor -x"), ("a.executor", "-x"));
        assert_eq!(split("tool"), ("tool", ""));
        assert_eq!(split(""), ("", ""));
    }

    #[test]
    fn launchers_are_looked_through() {
        let updated = target(r"C:\x\Update.exe", r#"--processStart "Chat.exe" -s"#);
        assert_eq!(
            updated,
            Target {
                exe: "Chat.exe",
                file: None
            }
        );
        let library = target("rundll32.exe", r"C:\x\Helper.dll,Start");
        assert_eq!(
            library,
            Target {
                exe: "Helper.dll",
                file: Some(r"C:\x\Helper.dll")
            }
        );
        assert_eq!(target("cmd.exe", "/c start thing"), Target::default());
        assert_eq!(
            target(r"C:\x\Update.exe", "/silent"),
            Target {
                exe: "Update.exe",
                file: Some(r"C:\x\Update.exe")
            }
        );
    }

    #[test]
    fn variables_are_replaced_when_known() {
        let lookup = |name: &str| (name == "windir").then(|| r"C:\Windows".to_owned());
        assert_eq!(
            expand(r"%windir%\a.exe %other% 100%", lookup),
            r"C:\Windows\a.exe %other% 100%"
        );
    }
}
