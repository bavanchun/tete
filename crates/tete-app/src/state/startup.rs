//! The programs that open together with the PC.

use tete_core::StartupApp;

use crate::fold::fold;
use crate::layout::keep_visible;

#[derive(Debug, Clone, Copy)]
pub enum Line<'a> {
    Gap,
    Pinned,
    Rest,
    App(&'a StartupApp),
}

#[derive(Debug, Clone, Default)]
pub struct Startup {
    /// `None` until the list was read.
    apps: Option<Vec<StartupApp>>,
    cursor: Option<String>,
    pub top: usize,
    /// A pinned entry that refused to be turned off, and when.
    pub refused: Option<(String, f64)>,
    /// An entry that was just pinned or unpinned, and when.
    pub moved: Option<(String, f64)>,
    /// What an entry was before a change that has not been confirmed.
    pending: Vec<(String, bool)>,
}

impl Startup {
    pub fn known(&self) -> bool {
        self.apps.is_some()
    }

    pub fn apps(&self) -> &[StartupApp] {
        self.apps.as_deref().unwrap_or_default()
    }

    pub fn app(&self, id: &str) -> Option<&StartupApp> {
        self.apps().iter().find(|a| a.id == id)
    }

    /// Takes the list from the system. Entries that were already shown keep
    /// their place, so nothing moves away from under the cursor.
    pub fn hear(&mut self, mut apps: Vec<StartupApp>) {
        let old = self.apps.take().unwrap_or_default();
        apps.sort_by_cached_key(|app| {
            let before = old.iter().position(|o| o.id == app.id).unwrap_or(old.len());
            (before, !app.enabled, fold(&app.name))
        });
        self.apps = Some(apps);
        self.pending.clear();
    }

    /// Shows the change at once. The system confirms it a moment later.
    pub fn switch(&mut self, id: &str) -> Option<&StartupApp> {
        let app = self.apps.iter_mut().flatten().find(|a| a.id == id)?;
        self.pending.push((app.id.clone(), app.enabled));
        app.enabled = !app.enabled;
        Some(app)
    }

    pub fn set(&mut self, id: &str, enabled: bool) {
        if let Some(app) = self.apps.iter_mut().flatten().find(|a| a.id == id) {
            app.enabled = enabled;
        }
    }

    /// The change did not work. Returns whether there was one.
    pub fn take_back(&mut self) -> bool {
        let any = !self.pending.is_empty();
        for (id, enabled) in std::mem::take(&mut self.pending).into_iter().rev() {
            self.set(&id, enabled);
        }
        any
    }

    pub fn lines(&self, pins: &[String]) -> Vec<Line<'_>> {
        let (pinned, rest): (Vec<_>, Vec<_>) = self.apps().iter().partition(|a| pins.contains(&a.id));
        let mut lines = Vec::new();
        if !pinned.is_empty() {
            lines.push(Line::Pinned);
            lines.extend(pinned.into_iter().map(Line::App));
            if !rest.is_empty() {
                lines.extend([Line::Gap, Line::Rest]);
            }
        }
        lines.extend(rest.into_iter().map(Line::App));
        lines
    }

    fn in_order(&self, pins: &[String]) -> Vec<&StartupApp> {
        let lines = self.lines(pins).into_iter();
        lines.filter_map(|line| if let Line::App(app) = line { Some(app) } else { None }).collect()
    }

    pub fn current(&self, pins: &[String]) -> Option<&StartupApp> {
        let chosen = self.cursor.as_deref().and_then(|id| self.app(id));
        chosen.or_else(|| self.in_order(pins).first().copied())
    }

    pub fn select(&mut self, id: &str) {
        self.cursor = Some(id.to_owned());
    }

    pub fn step(&mut self, by: i32, pins: &[String]) {
        let apps = self.in_order(pins);
        let current = self.current(pins).map(|a| &a.id);
        let at = apps.iter().position(|a| Some(&a.id) == current).unwrap_or(0);
        let next = at.saturating_add_signed(by as isize).min(apps.len().saturating_sub(1));
        self.cursor = apps.get(next).map(|a| a.id.clone());
    }

    pub fn scroll(&mut self, rows: usize, pins: &[String]) {
        let lines = self.lines(pins);
        let current = self.current(pins).map(|a| &a.id);
        let at = lines.iter().position(|l| matches!(l, Line::App(a) if Some(&a.id) == current));
        let at = at.unwrap_or(0);
        let under_heading = at > 0 && matches!(lines[at - 1], Line::Pinned | Line::Rest);
        self.top = keep_visible(self.top, at - usize::from(under_heading), at, rows, lines.len());
    }
}
