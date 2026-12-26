//! Scheduled tasks that start something at sign-in. Reading only.

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::TaskScheduler::{
    IRegisteredTask, ITaskFolder, ITaskService, TASK_ENUM_HIDDEN, TaskScheduler,
};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, Result};

use crate::startup::task_xml::{self, LogonTask};

/// Holds the tasks that are part of Windows and of Microsoft's own products.
const MICROSOFT_FOLDER: &str = r"\Microsoft";

pub struct Task {
    pub name: String,
    pub path: String,
    pub enabled: bool,
    pub logon: LogonTask,
}

/// COM must be ready on this thread. Tasks that this user may not see, and
/// Microsoft's own, are left out.
pub fn logon_tasks() -> Vec<Task> {
    let mut found = Vec::new();
    if let Ok(root) = root() {
        collect(&root, &mut found);
    }
    found
}

fn root() -> Result<ITaskFolder> {
    // SAFETY: COM calls on a ready thread. Empty values mean this computer and
    // the current user.
    unsafe {
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let own = VARIANT::default();
        service.Connect(&own, &own, &own, &own)?;
        service.GetFolder(&BSTR::from("\\"))
    }
}

fn collect(folder: &ITaskFolder, found: &mut Vec<Task>) {
    // SAFETY: calls on live COM objects. Collections count from one.
    unsafe {
        if let Ok(tasks) = folder.GetTasks(TASK_ENUM_HIDDEN.0) {
            for index in 1..=tasks.Count().unwrap_or(0) {
                let task = tasks.get_Item(&VARIANT::from(index));
                found.extend(task.ok().and_then(|task| read(&task)));
            }
        }
        if let Ok(folders) = folder.GetFolders(0) {
            for index in 1..=folders.Count().unwrap_or(0) {
                let Ok(inner) = folders.get_Item(&VARIANT::from(index)) else {
                    continue;
                };
                let microsofts = inner
                    .Path()
                    .is_ok_and(|path| text(&path).eq_ignore_ascii_case(MICROSOFT_FOLDER));
                if !microsofts {
                    collect(&inner, found);
                }
            }
        }
    }
}

fn read(task: &IRegisteredTask) -> Option<Task> {
    // SAFETY: calls on a live COM object.
    unsafe {
        let logon = task_xml::read(&text(&task.Xml().ok()?))?;
        let name = text(&task.Name().ok()?);
        if logon.author.contains("Microsoft") || name.starts_with("Microsoft") {
            return None;
        }
        Some(Task {
            path: text(&task.Path().ok()?),
            enabled: task.Enabled().ok()?.as_bool(),
            name,
            logon,
        })
    }
}

fn text(value: &BSTR) -> String {
    String::from_utf16_lossy(value)
}
