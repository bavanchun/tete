//! A thread on which the shell's objects can be used.

use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};

/// Runs `work` on a thread of its own with a single-threaded apartment, so the
/// caller may be on any thread and keeps its own COM state. `None` if the
/// thread could not be prepared or `work` panicked.
pub(crate) fn in_apartment<T: Send>(work: impl FnOnce() -> T + Send) -> Option<T> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("shell".to_owned())
            .spawn_scoped(scope, || {
                let _apartment = Apartment::enter()?;
                Some(work())
            })
            .ok()?
            .join()
            .ok()?
    })
}

struct Apartment;

impl Apartment {
    fn enter() -> Option<Self> {
        // SAFETY: the thread is new, so it has no apartment yet. `drop` leaves
        // it again on the same thread.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }
            .is_ok()
            .then_some(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: matches the successful `CoInitializeEx` in `enter`.
        unsafe { CoUninitialize() };
    }
}
