//! Graphics cards as Plug and Play sees them, and the load and temperature of
//! an NVIDIA one. Listing them and asking whether they are on wakes nothing.

use std::cell::OnceCell;
use std::ffi::c_void;
use std::mem::size_of;
use std::time::{Duration, Instant};

use tete_core::Gpu;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_DRP_DEVICE_POWER_DATA, CM_DRP_DEVICEDESC, CM_GETIDLIST_FILTER_CLASS,
    CM_GETIDLIST_FILTER_PRESENT, CM_Get_DevNode_Registry_PropertyW, CM_Get_Device_ID_List_SizeW,
    CM_Get_Device_ID_ListW, CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW, CR_SUCCESS,
};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::Win32::System::Power::{
    CM_POWER_DATA, PowerDeviceD0, PowerDeviceD1, PowerDeviceD2, PowerDeviceD3,
};
use windows::core::{HSTRING, PCSTR, PCWSTR, s, w};

use crate::vitals::{names, version};

const DISPLAY_CLASS: PCWSTR = w!("{4d36e968-e325-11ce-bfc1-08002be10318}");

/// How long the answer of a working card is good for.
const BUSY_REST: Duration = Duration::from_secs(5);
/// An idle card is left alone for longer, so that asking does not keep it from
/// switching itself off.
const IDLE_REST: Duration = Duration::from_secs(15);

pub struct Adapter {
    /// PCI vendor id.
    pub vendor: u16,
    pub model: String,
    node: u32,
}

impl Adapter {
    fn open(instance: &str) -> Option<Self> {
        let vendor = vendor(instance)?;
        let mut node = 0;
        // SAFETY: the id is a terminated string and `node` outlives the call.
        let found = unsafe {
            CM_Locate_DevNodeW(
                &mut node,
                &HSTRING::from(instance),
                CM_LOCATE_DEVNODE_NORMAL,
            )
        };
        if found != CR_SUCCESS {
            return None;
        }
        let mut bytes = [0u8; 512];
        let length = property(node, CM_DRP_DEVICEDESC, &mut bytes)?;
        Some(Self {
            vendor,
            model: version::utf16(bytes.get(..length)?),
            node,
        })
    }

    /// Is the card switched on? `None` when the system does not say.
    fn powered(&self) -> Option<bool> {
        let mut data = [0u8; size_of::<CM_POWER_DATA>()];
        property(self.node, CM_DRP_DEVICE_POWER_DATA, &mut data)?;
        // `PD_MostRecentPowerState` follows the size field.
        let state = i32::from_le_bytes([data[4], data[5], data[6], data[7]]);
        if state == PowerDeviceD0.0 {
            Some(true)
        } else {
            [PowerDeviceD1.0, PowerDeviceD2.0, PowerDeviceD3.0]
                .contains(&state)
                .then_some(false)
        }
    }
}

pub fn adapters() -> Vec<Adapter> {
    instances()
        .iter()
        .filter_map(|instance| Adapter::open(instance))
        .collect()
}

fn instances() -> Vec<String> {
    let flags = CM_GETIDLIST_FILTER_CLASS | CM_GETIDLIST_FILTER_PRESENT;
    let mut length = 0;
    // SAFETY: the filter is a terminated string and `length` outlives the call.
    if unsafe { CM_Get_Device_ID_List_SizeW(&mut length, DISPLAY_CLASS, flags) } != CR_SUCCESS {
        return Vec::new();
    }
    let mut list = vec![0u16; length as usize];
    // SAFETY: the call receives the buffer together with its length.
    if unsafe { CM_Get_Device_ID_ListW(DISPLAY_CLASS, &mut list, flags) } != CR_SUCCESS {
        return Vec::new();
    }
    list.split(|&unit| unit == 0)
        .filter(|id| !id.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

/// `PCI\VEN_10DE&DEV_…` → `0x10DE`.
fn vendor(instance: &str) -> Option<u16> {
    let (_, id) = instance.split_once("VEN_")?;
    u16::from_str_radix(id.get(..4)?, 16).ok()
}

/// Fills `buffer` with one property of a device and returns its length.
fn property(node: u32, property: u32, buffer: &mut [u8]) -> Option<usize> {
    let mut length = u32::try_from(buffer.len()).ok()?;
    // SAFETY: the call receives the buffer together with its length.
    let status = unsafe {
        CM_Get_DevNode_Registry_PropertyW(
            node,
            property,
            None,
            Some(buffer.as_mut_ptr().cast()),
            &mut length,
            0,
        )
    };
    (status == CR_SUCCESS).then_some(length as usize)
}

/// Load and temperature of the NVIDIA card, if there is one.
pub struct GpuMeter {
    card: Option<Adapter>,
    nvml: OnceCell<Option<Nvml>>,
    last: Option<Gpu>,
    due: Option<Instant>,
}

impl GpuMeter {
    pub fn new() -> Self {
        Self {
            card: adapters()
                .into_iter()
                .find(|adapter| adapter.vendor == names::NVIDIA),
            nvml: OnceCell::new(),
            last: None,
            due: None,
        }
    }

    pub fn read(&mut self) -> Option<Gpu> {
        // A laptop card that is off stays off only if nobody asks it anything,
        // so without knowing its state the answer is "unknown".
        if !self.card.as_ref()?.powered()? {
            self.due = None;
            return Some(Gpu {
                load: 0.0,
                celsius: None,
            });
        }
        if self.due.is_none_or(|due| Instant::now() >= due) {
            let nvml = self.nvml.get_or_init(Nvml::load);
            self.last = nvml.as_ref().and_then(Nvml::sample);
            let busy = self.last.is_some_and(|gpu| gpu.load > 0.0);
            self.due = Some(Instant::now() + if busy { BUSY_REST } else { IDLE_REST });
        }
        self.last
    }
}

type Device = *mut c_void;

const SUCCESS: i32 = 0;
const GPU_SENSOR: i32 = 0;

#[repr(C)]
#[derive(Default)]
struct Utilization {
    gpu: u32,
    _memory: u32,
}

/// The few functions of `nvml.dll`, which comes with the NVIDIA driver.
struct Nvml {
    card: Device,
    utilization: unsafe extern "C" fn(Device, *mut Utilization) -> i32,
    temperature: unsafe extern "C" fn(Device, i32, *mut u32) -> i32,
}

// SAFETY: NVML is thread-safe and a device handle is valid on every thread.
unsafe impl Send for Nvml {}

impl Nvml {
    fn load() -> Option<Self> {
        // SAFETY: only the system folder is searched, so no other file of this
        // name can be picked up. The library stays loaded until the program ends.
        let library =
            unsafe { LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.ok()?;
        // SAFETY: each type is the signature that NVML's header gives the name,
        // and every out pointer is valid for its call.
        unsafe {
            let init: unsafe extern "C" fn() -> i32 = symbol(library, s!("nvmlInit_v2"))?;
            let open: unsafe extern "C" fn(u32, *mut Device) -> i32 =
                symbol(library, s!("nvmlDeviceGetHandleByIndex_v2"))?;
            let utilization = symbol(library, s!("nvmlDeviceGetUtilizationRates"))?;
            let temperature = symbol(library, s!("nvmlDeviceGetTemperature"))?;
            if init() != SUCCESS {
                return None;
            }
            let mut card = std::ptr::null_mut();
            (open(0, &mut card) == SUCCESS).then_some(Self {
                card,
                utilization,
                temperature,
            })
        }
    }

    fn sample(&self) -> Option<Gpu> {
        let mut rates = Utilization::default();
        // SAFETY: the handle came from NVML and the out pointer is valid.
        if unsafe { (self.utilization)(self.card, &mut rates) } != SUCCESS {
            return None;
        }
        let mut degrees = 0;
        // SAFETY: as above.
        let measured = unsafe { (self.temperature)(self.card, GPU_SENSOR, &mut degrees) };
        Some(Gpu {
            load: rates.gpu as f32,
            celsius: (measured == SUCCESS).then_some(degrees as f32),
        })
    }
}

/// # Safety
///
/// `F` must be the function pointer type of the export called `name`.
unsafe fn symbol<F: Copy>(library: HMODULE, name: PCSTR) -> Option<F> {
    // SAFETY: the module is loaded and the name is a terminated string.
    let address = unsafe { GetProcAddress(library, name) }?;
    // SAFETY: all function pointers have one size; the caller vouches for the
    // signature.
    Some(unsafe { std::mem::transmute_copy(&address) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_vendor_comes_from_the_hardware_id() {
        assert_eq!(vendor(r"PCI\VEN_10DE&DEV_28A1\4&0"), Some(names::NVIDIA));
        assert_eq!(vendor(r"ROOT\BASICDISPLAY\0000"), None);
    }
}
