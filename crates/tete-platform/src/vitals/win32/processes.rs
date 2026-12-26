//! The processes Windows is running, with the memory each keeps to itself.

use std::collections::HashMap;
use std::mem::{size_of, size_of_val};

use windows::Wdk::System::SystemInformation::{
    NtQuerySystemInformation, SYSTEM_INFORMATION_CLASS, SystemProcessInformation,
};
use windows::Win32::Foundation::{HANDLE, STATUS_INFO_LENGTH_MISMATCH, UNICODE_STRING};
use windows::core::PWSTR;

use crate::vitals::programs::Sample;

/// `SystemProcessIdInformation`, which the headers leave out: the program file
/// of any process, without opening the process.
const PROCESS_IMAGE: SYSTEM_INFORMATION_CLASS = SYSTEM_INFORMATION_CLASS(88);
/// Room to spare for processes that start between two calls.
const SPARE_BYTES: usize = 64 * 1024;
const ATTEMPTS: usize = 4;
const PATH_UNITS: usize = 1024;

/// The start of `SYSTEM_PROCESS_INFORMATION`. The published declaration hides
/// the private working set among reserved bytes.
#[repr(C)]
#[derive(Clone, Copy)]
struct Entry {
    next_entry_offset: u32,
    _threads: u32,
    private_working_set: i64,
    _hard_faults: u32,
    _thread_high_watermark: u32,
    _cycle_time: u64,
    create_time: i64,
    _user_time: i64,
    _kernel_time: i64,
    image_name: UNICODE_STRING,
    _base_priority: i32,
    process_id: HANDLE,
}

#[derive(Default)]
pub struct Processes {
    /// Of `u64`, so that the entries inside are aligned.
    buffer: Vec<u64>,
    /// Program file of each process seen, by process id and start time.
    images: HashMap<(usize, i64), Option<String>>,
}

impl Processes {
    pub fn sample(&mut self) -> Option<Vec<Sample>> {
        self.fill()?;
        let mut alive = HashMap::with_capacity(self.images.len());
        let samples = entries(&self.buffer)
            // Id zero is the idle time of the processors, not a process.
            .filter(|entry| !entry.process_id.0.is_null())
            .map(|entry| {
                let key = (entry.process_id.0 as usize, entry.create_time);
                let image = match self.images.remove(&key) {
                    Some(known) => known,
                    None => image_path(entry.process_id),
                };
                alive.insert(key, image.clone());
                Sample {
                    exe: text(entry.image_name),
                    image,
                    bytes: u64::try_from(entry.private_working_set).unwrap_or(0),
                }
            })
            .collect();
        self.images = alive;
        Some(samples)
    }

    fn fill(&mut self) -> Option<()> {
        for _ in 0..ATTEMPTS {
            let length = u32::try_from(size_of_val(self.buffer.as_slice())).ok()?;
            let mut needed = 0u32;
            // SAFETY: the buffer is as long as the call is told it is.
            let status = unsafe {
                NtQuerySystemInformation(
                    SystemProcessInformation,
                    self.buffer.as_mut_ptr().cast(),
                    length,
                    &mut needed,
                )
            };
            if status != STATUS_INFO_LENGTH_MISMATCH {
                return status.is_ok().then_some(());
            }
            let bytes = needed as usize + SPARE_BYTES;
            self.buffer.resize(bytes.div_ceil(size_of::<u64>()), 0);
        }
        None
    }
}

fn entries(buffer: &[u64]) -> impl Iterator<Item = Entry> + '_ {
    let mut next = Some(0usize);
    std::iter::from_fn(move || {
        let offset = next?;
        if offset + size_of::<Entry>() > size_of_val(buffer) {
            return None;
        }
        // SAFETY: a whole entry fits between `offset` and the end of the
        // buffer, and any bit pattern is a valid `Entry`.
        let entry = unsafe {
            buffer
                .as_ptr()
                .byte_add(offset)
                .cast::<Entry>()
                .read_unaligned()
        };
        next = (entry.next_entry_offset != 0).then(|| offset + entry.next_entry_offset as usize);
        Some(entry)
    })
}

/// Only for the name of an entry whose buffer is still alive.
fn text(name: UNICODE_STRING) -> String {
    if name.Buffer.is_null() {
        return String::new();
    }
    // SAFETY: the kernel points the name into the buffer it filled and gives
    // its length in bytes.
    let units =
        unsafe { std::slice::from_raw_parts(name.Buffer.0, usize::from(name.Length) / 2) };
    String::from_utf16_lossy(units)
}

fn image_path(process_id: HANDLE) -> Option<String> {
    #[repr(C)]
    struct Query {
        process_id: HANDLE,
        image_name: UNICODE_STRING,
    }

    let mut units = [0u16; PATH_UNITS];
    let mut query = Query {
        process_id,
        image_name: UNICODE_STRING {
            Length: 0,
            MaximumLength: size_of_val(&units) as u16,
            Buffer: PWSTR(units.as_mut_ptr()),
        },
    };
    // SAFETY: `query` has the layout this class expects, and its string points
    // at `units`, which is `MaximumLength` bytes long.
    let status = unsafe {
        NtQuerySystemInformation(
            PROCESS_IMAGE,
            (&raw mut query).cast(),
            size_of::<Query>() as u32,
            std::ptr::null_mut(),
        )
    };
    let length = usize::from(query.image_name.Length) / 2;
    let path = String::from_utf16_lossy(units.get(..length)?);
    // The system answers with a device path, which the file functions accept
    // behind this prefix. Processes without a program file get a bare name.
    (status.is_ok() && path.starts_with('\\')).then(|| format!(r"\\?\GLOBALROOT{path}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_very_process_is_listed_with_its_file() {
        let own = std::env::current_exe().ok();
        let own = own.and_then(|path| Some(path.file_name()?.to_string_lossy().into_owned()));
        let samples = Processes::default().sample();
        let listed = samples.and_then(|all| {
            all.into_iter()
                .find(|sample| Some(&sample.exe) == own.as_ref())
        });
        assert!(listed.is_some_and(|sample| sample.bytes > 0
            && sample
                .image
                .is_some_and(|image| image.ends_with(&sample.exe))));
    }
}
