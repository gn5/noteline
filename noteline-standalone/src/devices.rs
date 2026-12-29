//! The Mac's audio output devices through the CoreAudio HAL, by hand (no crate): their names, which
//! is the system default, which are USB (an audio interface such as a Scarlett 2i2), the sample rates
//! and buffer sizes each takes, and setting those.

use std::ffi::c_void;

pub type DeviceId = u32;

#[repr(C)]
struct Address { selector: u32, scope: u32, element: u32 }
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ValueRange { min: f64, max: f64 }

#[link(name = "CoreAudio", kind = "framework")]
extern "C" {
    fn AudioObjectGetPropertyDataSize(obj: u32, addr: *const Address, qsize: u32, q: *const c_void, size: *mut u32) -> i32;
    fn AudioObjectGetPropertyData(obj: u32, addr: *const Address, qsize: u32, q: *const c_void, size: *mut u32, data: *mut c_void) -> i32;
    fn AudioObjectSetPropertyData(obj: u32, addr: *const Address, qsize: u32, q: *const c_void, size: u32, data: *const c_void) -> i32;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFStringGetCString(s: *const c_void, buf: *mut u8, size: isize, encoding: u32) -> bool;
    fn CFRelease(o: *const c_void);
}

const fn fourcc(s: &[u8; 4]) -> u32 { ((s[0] as u32) << 24) | ((s[1] as u32) << 16) | ((s[2] as u32) << 8) | s[3] as u32 }
const SYSTEM: u32 = 1;
const GLOBAL: u32 = fourcc(b"glob");
const OUTPUT: u32 = fourcc(b"outp");

fn addr(sel: &[u8; 4], scope: u32) -> Address { Address { selector: fourcc(sel), scope, element: 0 } }

/// A property that is an array of `T`.
fn get_vec<T: Copy + Default>(obj: u32, a: &Address) -> Vec<T> {
    unsafe {
        let mut size = 0u32;
        if AudioObjectGetPropertyDataSize(obj, a, 0, std::ptr::null(), &mut size) != 0 || size == 0 { return vec![]; }
        let mut v = vec![T::default(); size as usize / std::mem::size_of::<T>()];
        if AudioObjectGetPropertyData(obj, a, 0, std::ptr::null(), &mut size, v.as_mut_ptr() as *mut c_void) != 0 { return vec![]; }
        v.truncate(size as usize / std::mem::size_of::<T>());
        v
    }
}
fn get<T: Copy + Default>(obj: u32, a: &Address) -> Option<T> {
    unsafe {
        let mut v = T::default();
        let mut size = std::mem::size_of::<T>() as u32;
        (AudioObjectGetPropertyData(obj, a, 0, std::ptr::null(), &mut size, &mut v as *mut T as *mut c_void) == 0).then_some(v)
    }
}
fn set<T>(obj: u32, a: &Address, v: &T) -> bool {
    unsafe { AudioObjectSetPropertyData(obj, a, 0, std::ptr::null(), std::mem::size_of::<T>() as u32, v as *const T as *const c_void) == 0 }
}

#[derive(Clone, Debug)]
pub struct Device { pub id: DeviceId, pub name: String, pub usb: bool }

fn name_of(id: DeviceId) -> String {
    let p: Option<usize> = get(id, &addr(b"lnam", GLOBAL));
    let Some(s) = p.filter(|p| *p != 0) else { return format!("device {id}") };
    let mut buf = [0u8; 256];
    let ok = unsafe { CFStringGetCString(s as *const c_void, buf.as_mut_ptr(), buf.len() as isize, 0x0800_0100) };
    unsafe { CFRelease(s as *const c_void) };
    if !ok { return format!("device {id}"); }
    let end = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).trim().to_string()
}

/// The devices that can play (have output streams), in the system's order.
pub fn outputs() -> Vec<Device> {
    get_vec::<u32>(SYSTEM, &addr(b"dev#", GLOBAL)).into_iter()
        .filter(|id| !get_vec::<u32>(*id, &addr(b"stm#", OUTPUT)).is_empty())
        .map(|id| Device { id, name: name_of(id), usb: get::<u32>(id, &addr(b"tran", GLOBAL)) == Some(fourcc(b"usb ")) })
        .collect()
}

/// The output chosen in the Mac's Sound settings.
pub fn system_default() -> Option<DeviceId> { get(SYSTEM, &addr(b"dOut", GLOBAL)).filter(|d: &u32| *d != 0) }

/// The usual rates the device takes.
pub fn rates(id: DeviceId) -> Vec<f64> {
    let ranges: Vec<ValueRange> = get_vec(id, &addr(b"nsr#", GLOBAL));
    [44100.0, 48000.0, 88200.0, 96000.0, 176400.0, 192000.0].into_iter()
        .filter(|r| ranges.iter().any(|g| g.min - 1.0 <= *r && *r <= g.max + 1.0)).collect()
}
pub fn rate(id: DeviceId) -> Option<f64> { get(id, &addr(b"nsrt", GLOBAL)) }
/// Set the device's rate (for every app using it, as Renoise or Pianoteq do).
/// The device changes over on its own time: waited for, half a second at most, or the audio would start at the old rate.
pub fn set_rate(id: DeviceId, r: f64) -> bool {
    let there = || rate(id).is_some_and(|now| (now - r).abs() < 1.0);
    if there() { return true; }
    if !set(id, &addr(b"nsrt", GLOBAL), &r) { return false; }
    for _ in 0..50 { if there() { return true; } std::thread::sleep(std::time::Duration::from_millis(10)); }
    false
}
/// Every device there is now, by number (cheap: asked twice a second).
pub fn all() -> Vec<DeviceId> { get_vec(SYSTEM, &addr(b"dev#", GLOBAL)) }

/// Powers of two the device takes, 32 to 2048 frames.
pub fn buffers(id: DeviceId) -> Vec<u32> {
    let g: Option<ValueRange> = get(id, &addr(b"fsz#", GLOBAL));
    let g = g.unwrap_or(ValueRange { min: 32.0, max: 2048.0 });
    (5..=11).map(|p| 1u32 << p).filter(|b| *b as f64 >= g.min && *b as f64 <= g.max).collect()
}
pub fn buffer(id: DeviceId) -> Option<u32> { get(id, &addr(b"fsiz", GLOBAL)) }
/// This app's buffer on the device (the latency: frames / rate).
pub fn set_buffer(id: DeviceId, frames: u32) -> bool { set(id, &addr(b"fsiz", GLOBAL), &frames) }

/// Frames between the time an output buffer is handed to the device (the render callback's time stamp)
/// and its sound coming out: the device's own latency plus its first output stream's.
pub fn output_latency(id: DeviceId) -> u32 {
    let dev: u32 = get(id, &addr(b"ltnc", OUTPUT)).unwrap_or(0);
    let stream = get_vec::<u32>(id, &addr(b"stm#", OUTPUT)).first().and_then(|s| get::<u32>(*s, &addr(b"ltnc", GLOBAL))).unwrap_or(0);
    dev + stream
}
