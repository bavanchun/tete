//! Picks what is needed out of the XML that describes a scheduled task.

/// A task that starts a program when somebody signs in.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct LogonTask {
    /// Every sign-in trigger names one user.
    pub one_user: bool,
    pub author: String,
    pub program: String,
    pub arguments: String,
}

/// `None` unless the task starts a program at sign-in.
pub fn read(xml: &str) -> Option<LogonTask> {
    let triggers: Vec<&str> = elements(xml, "LogonTrigger")
        .into_iter()
        .filter(|trigger| element(trigger, "Enabled") != Some("false"))
        .collect();
    if triggers.is_empty() {
        return None;
    }
    let action = element(xml, "Exec")?;
    Some(LogonTask {
        one_user: triggers
            .iter()
            .all(|trigger| element(trigger, "UserId").is_some()),
        author: element(xml, "Author").map(decode).unwrap_or_default(),
        program: decode(element(action, "Command")?),
        arguments: element(action, "Arguments")
            .map(decode)
            .unwrap_or_default(),
    })
}

fn element<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    elements(xml, name).into_iter().next()
}

/// The inside of every `<name …>…</name>`; empty for `<name />`.
fn elements<'a>(xml: &'a str, name: &str) -> Vec<&'a str> {
    let open = format!("<{name}");
    let close = format!("</{name}>");
    let mut found = Vec::new();
    let mut rest = xml;
    while let Some(at) = rest.find(&open) {
        rest = &rest[at + open.len()..];
        // `<Exec` must not match `<ExecutionTimeLimit`.
        if !rest.starts_with(['>', '/', ' ', '\t', '\r', '\n']) {
            continue;
        }
        let Some((tag, inside)) = rest.split_once('>') else {
            break;
        };
        if tag.ends_with('/') {
            found.push("");
            rest = inside;
        } else {
            let Some((body, after)) = inside.split_once(&close) else {
                break;
            };
            found.push(body);
            rest = after;
        }
    }
    found
}

fn decode(text: &str) -> String {
    // The ampersand goes last, so that nothing is decoded twice.
    [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&apos;", "'"),
        ("&amp;", "&"),
    ]
    .iter()
    .fold(text.trim().to_owned(), |text, (entity, plain)| {
        text.replace(entity, plain)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TASK: &str = r#"<Task>
      <RegistrationInfo><Author>Contoso &amp; Co</Author></RegistrationInfo>
      <Triggers>
        <LogonTrigger><Enabled>true</Enabled><UserId>PC\me</UserId></LogonTrigger>
      </Triggers>
      <Settings><ExecutionTimeLimit>PT0S</ExecutionTimeLimit></Settings>
      <Actions Context="Author">
        <Exec>
          <Command>"C:\x\a.exe"</Command>
          <Arguments>--start</Arguments>
        </Exec>
      </Actions>
    </Task>"#;

    #[test]
    fn a_sign_in_task_is_read() {
        assert_eq!(
            read(TASK),
            Some(LogonTask {
                one_user: true,
                author: "Contoso & Co".to_owned(),
                program: r#""C:\x\a.exe""#.to_owned(),
                arguments: "--start".to_owned(),
            })
        );
    }

    #[test]
    fn a_bare_trigger_counts_for_every_user() {
        let task = "<Triggers><LogonTrigger /></Triggers><Exec><Command>a</Command></Exec>";
        assert!(read(task).is_some_and(|task| !task.one_user));
    }

    #[test]
    fn other_tasks_are_left_out() {
        let daily = "<Triggers><CalendarTrigger/></Triggers><Exec><Command>a</Command></Exec>";
        assert_eq!(read(daily), None);
        let off = TASK.replace("<Enabled>true</Enabled>", "<Enabled>false</Enabled>");
        assert_eq!(read(&off), None);
        assert_eq!(read("<Triggers><LogonTrigger/></Triggers><ComHandler/>"), None);
    }
}
