//! What a shortcut in a Startup folder starts.

use std::path::Path;

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{HSTRING, Interface};

/// Program and arguments, read without resolving the shortcut, so nothing is
/// searched or changed. COM must be ready on this thread.
pub fn read(file: &Path) -> Option<(String, String)> {
    let mut program = [0u16; 1024];
    let mut arguments = [0u16; 1024];
    // SAFETY: COM calls on a ready thread; every buffer carries its own length.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let stored: IPersistFile = link.cast().ok()?;
        stored.Load(&HSTRING::from(file), STGM_READ).ok()?;
        link.GetPath(&mut program, std::ptr::null_mut(), 0).ok()?;
        // A shortcut without arguments is as good as one with none readable.
        let _ = link.GetArguments(&mut arguments);
    }
    let text = |units: &[u16]| {
        let end = units.iter().position(|&unit| unit == 0).unwrap_or(0);
        String::from_utf16_lossy(&units[..end])
    };
    let program = text(&program);
    (!program.is_empty()).then(|| (program, text(&arguments)))
}
