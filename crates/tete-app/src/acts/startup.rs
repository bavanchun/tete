//! Switching and pinning on the Startup screen.

use tete_core::Switch;

use crate::Cmd;
use crate::state::State;
use crate::words::toasts;

/// The page where the system switches programs that belong to the whole PC.
const SYSTEM_PAGE: &str = if cfg!(target_os = "macos") {
    "x-apple.systempreferences:com.apple.LoginItems-Settings.extension"
} else {
    "ms-settings:startupapps"
};

impl State {
    pub(super) fn toggle_startup(&mut self) {
        let Some(app) = self.startup.current(&self.settings.pins).cloned() else { return };
        if self.is_pinned(&app.id) && app.enabled {
            self.startup.refused = Some((app.id, self.now));
            self.warn(toasts::pin_protects(&app.name));
            return;
        }
        match app.switch {
            Switch::Settings => {
                self.away = true;
                self.ask_for(Cmd::OpenUri(SYSTEM_PAGE));
                self.say_undoable(toasts::switched_elsewhere(&app.name));
            }
            Switch::Here => {
                self.startup.switch(&app.id);
                let enabled = !app.enabled;
                self.say_undoable(toasts::switched(&app.name, enabled));
                self.ask_for(Cmd::SetStartup { id: app.id, name: app.name, enabled });
            }
        }
    }

    pub(super) fn toggle_pin(&mut self) {
        let Some(app) = self.startup.current(&self.settings.pins).cloned() else { return };
        let pinned = !self.is_pinned(&app.id);
        self.set_pin(&app.id, pinned);
        self.say_undoable(toasts::pinned(&app.name, pinned));
        self.ask_for(Cmd::LogPin { name: app.name, pinned });
    }
}
