//! MIDI out through CoreMIDI, called directly (no crate), so every message carries the exact time it is
//! due: to a port (`MIDISend`) CoreMIDI holds it and sends it at that time; from the app's own virtual
//! port "Noteline" (`MIDIReceived`) the MIDI thread hands it over when it is due, with that time on it.

use std::ffi::c_void;

type Ref = u32;
#[link(name = "CoreMIDI", kind = "framework")]
extern "C" {
    static kMIDIPropertyDisplayName: *const c_void;
    static kMIDIPropertyDriverOwner: *const c_void;
    fn MIDIClientCreate(name: *const c_void, notify: *const c_void, refcon: *mut c_void, out: *mut Ref) -> i32;
    fn MIDIClientDispose(client: Ref) -> i32;
    fn MIDIOutputPortCreate(client: Ref, name: *const c_void, out: *mut Ref) -> i32;
    fn MIDISourceCreate(client: Ref, name: *const c_void, out: *mut Ref) -> i32;
    fn MIDIEndpointDispose(e: Ref) -> i32;
    fn MIDIGetNumberOfDestinations() -> usize;
    fn MIDIGetDestination(i: usize) -> Ref;
    fn MIDIGetNumberOfSources() -> usize;
    fn MIDIGetSource(i: usize) -> Ref;
    fn MIDIEndpointGetEntity(e: Ref, out: *mut Ref) -> i32;
    fn MIDIObjectGetStringProperty(obj: Ref, prop: *const c_void, out: *mut *const c_void) -> i32;
    fn MIDIPacketListInit(list: *mut u8) -> *mut u8;
    fn MIDIPacketListAdd(list: *mut u8, size: usize, cur: *mut u8, time: u64, n: usize, data: *const u8) -> *mut u8;
    fn MIDISend(port: Ref, dest: Ref, list: *const u8) -> i32;
    fn MIDIFlushOutput(dest: Ref) -> i32;
    fn MIDIReceived(src: Ref, list: *const u8) -> i32;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFStringCreateWithBytes(alloc: *const c_void, bytes: *const u8, n: isize, enc: u32, bom: bool) -> *const c_void;
    fn CFStringGetCString(s: *const c_void, buf: *mut u8, size: isize, enc: u32) -> bool;
    fn CFRelease(o: *const c_void);
}
const UTF8: u32 = 0x0800_0100;

fn cf(s: &str) -> *const c_void { unsafe { CFStringCreateWithBytes(std::ptr::null(), s.as_ptr(), s.len() as isize, UTF8, false) } }

fn name_of(e: Ref) -> Option<String> { text_of(e, unsafe { kMIDIPropertyDisplayName }) }
fn text_of(e: Ref, prop: *const c_void) -> Option<String> {
    let mut s = std::ptr::null();
    if unsafe { MIDIObjectGetStringProperty(e, prop, &mut s) } != 0 || s.is_null() { return None; }
    let mut buf = [0u8; 256];
    let ok = unsafe { CFStringGetCString(s, buf.as_mut_ptr(), buf.len() as isize, UTF8) };
    unsafe { CFRelease(s) };
    let end = buf.iter().position(|b| *b == 0).unwrap_or(0);
    ok.then(|| String::from_utf8_lossy(&buf[..end]).into_owned())
}

/// The ports MIDI can go out to (their names as other apps show them).
pub fn destinations() -> Vec<String> {
    (0..unsafe { MIDIGetNumberOfDestinations() }).filter_map(|i| name_of(unsafe { MIDIGetDestination(i) })).collect()
}

/// The ports MIDI can come in from now, as CoreMIDI numbers them: each port's name, whether it is an instrument plugged
/// in (USB, Bluetooth, a MIDI interface), not another app's port, the IAC bus or the network, and the port itself (another
/// one when it was unplugged and is back). Cheap: CoreMIDI
/// keeps the list up to date for the app (asked twice a second, so an instrument plugged in is there at once).
pub fn sources() -> Vec<(String, bool, u32)> {
    (0..unsafe { MIDIGetNumberOfSources() }).filter_map(|i| {
        let e = unsafe { MIDIGetSource(i) };
        let mut entity = 0;
        let device = unsafe { MIDIEndpointGetEntity(e, &mut entity) } == 0 && entity != 0;
        let driver = text_of(e, unsafe { kMIDIPropertyDriverOwner }).unwrap_or_default();
        Some((name_of(e)?, device && !["IAC", "RTP"].iter().any(|d| driver.contains(d)), e))
    }).collect()
}

/// Where MIDI goes: the app's own virtual port, or another port.
pub struct Out { client: Ref, port: Ref, source: Ref, dest: Ref }
unsafe impl Send for Out {}

impl Out {
    /// The app's own port that other apps read from ("Noteline").
    pub fn virtual_port(name: &str) -> Result<Out, String> {
        let mut o = Out::client()?;
        let n = cf(name);
        let r = unsafe { MIDISourceCreate(o.client, n, &mut o.source) };
        unsafe { CFRelease(n) };
        if r != 0 { return Err(format!("CoreMIDI error {r}")); }
        Ok(o)
    }
    /// Another port, by its name.
    pub fn port(name: &str) -> Result<Out, String> {
        let dest = (0..unsafe { MIDIGetNumberOfDestinations() }).map(|i| unsafe { MIDIGetDestination(i) })
            .find(|d| name_of(*d).as_deref() == Some(name)).ok_or("not connected")?;
        let mut o = Out::client()?;
        let n = cf("Noteline out");
        let r = unsafe { MIDIOutputPortCreate(o.client, n, &mut o.port) };
        unsafe { CFRelease(n) };
        if r != 0 { return Err(format!("CoreMIDI error {r}")); }
        o.dest = dest;
        Ok(o)
    }
    fn client() -> Result<Out, String> {
        let mut client = 0;
        let n = cf("Noteline");
        let r = unsafe { MIDIClientCreate(n, std::ptr::null(), std::ptr::null_mut(), &mut client) };
        unsafe { CFRelease(n) };
        if r != 0 { return Err(format!("CoreMIDI did not start ({r})")); }
        Ok(Out { client, port: 0, source: 0, dest: 0 })
    }
    /// A port holds messages and sends each at its time; the virtual port passes them on at once.
    pub fn schedules(&self) -> bool { self.source == 0 }
    /// Drop what CoreMIDI still holds for a port (sent ahead, not out yet): leaving it, nothing of ours comes later.
    pub fn flush(&self) { if self.source == 0 && self.dest != 0 { unsafe { MIDIFlushOutput(self.dest); } } }
    /// Messages, each at its host time (0: now).
    /// Messages with their host times, in as few packet lists as they fit: a full list goes out and another starts,
    /// so nothing is dropped however many come at once.
    pub fn send(&self, msgs: &[(u64, [u8; 3])]) {
        // a MIDIPacketList starts with a UInt32 and its packets hold UInt64 time stamps: CoreMIDI writes them in place, so the
        // buffer is aligned for them (a bare [u8] need not be; 2026-11-26)
        #[repr(C, align(8))]
        struct PacketBuf([u8; 4096]);
        let mut buf = PacketBuf([0; 4096]);
        let size = buf.0.len();
        let list = buf.0.as_mut_ptr();
        unsafe {
            let mut cur = MIDIPacketListInit(list);
            let mut held = 0;
            for (t, m) in msgs {
                let len = msg_len(m[0]);
                let mut next = MIDIPacketListAdd(list, size, cur, *t, len, m.as_ptr());
                if next.is_null() && held > 0 {
                    self.deliver(list);
                    cur = MIDIPacketListInit(list);
                    held = 0;
                    next = MIDIPacketListAdd(list, size, cur, *t, len, m.as_ptr());
                }
                if next.is_null() { continue; }                 // (a message always fits an empty list)
                cur = next;
                held += 1;
            }
            if held > 0 { self.deliver(list); }
        }
    }
    unsafe fn deliver(&self, list: *mut u8) {
        if self.source != 0 { MIDIReceived(self.source, list); } else { MIDISend(self.port, self.dest, list); }
    }
}

/// Bytes in a message by its status byte (program change and channel pressure have one data byte).
fn msg_len(status: u8) -> usize {
    if status >= 0xF8 { 1 } else if matches!(status & 0xF0, 0xC0 | 0xD0) { 2 } else { 3 }
}

impl Drop for Out {
    fn drop(&mut self) {
        unsafe {
            if self.source != 0 { MIDIEndpointDispose(self.source); }
            MIDIClientDispose(self.client);
        }
    }
}
