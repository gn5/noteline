//! The small part of the VST3 ABI this plugin needs, written by hand from the VST3 SDK headers
//! (pluginterfaces/, MIT licensed since SDK 3.8). VST3 interfaces are C++ classes with only virtual
//! methods, so each one is a pointer to a table of function pointers; the first three entries are
//! always FUnknown's queryInterface / addRef / release.
//!
//! Only macOS / Linux conventions are written out here: IIDs are in plain (non-COM) byte order and
//! the result codes are the non-Windows values.

#![allow(non_snake_case, non_upper_case_globals, dead_code)]

use std::ffi::{c_char, c_void};

pub type TResult = i32;
pub type Tuid = [u8; 16];
pub type TBool = u8;

pub const kResultOk: TResult = 0;
pub const kResultTrue: TResult = 0;
pub const kResultFalse: TResult = 1;
pub const kNoInterface: TResult = -1;
pub const kInvalidArgument: TResult = 2;
pub const kNotImplemented: TResult = 3;
pub const kInternalError: TResult = 4;

/// INLINE_UID(l1, l2, l3, l4) on non-Windows platforms: the four words in big-endian order.
pub const fn uid(l1: u32, l2: u32, l3: u32, l4: u32) -> Tuid {
    let (a, b, c, d) = (l1.to_be_bytes(), l2.to_be_bytes(), l3.to_be_bytes(), l4.to_be_bytes());
    [a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3], c[0], c[1], c[2], c[3], d[0], d[1], d[2], d[3]]
}

pub const IID_FUnknown: Tuid = uid(0x00000000, 0x00000000, 0xC0000000, 0x00000046);
pub const IID_IPluginFactory: Tuid = uid(0x7A4D811C, 0x52114A1F, 0xAED9D2EE, 0x0B43BF9F);
pub const IID_IPluginFactory2: Tuid = uid(0x0007B650, 0xF24B4C0B, 0xA464EDB9, 0xF00B2ABB);
pub const IID_IPluginBase: Tuid = uid(0x22888DDB, 0x156E45AE, 0x8358B348, 0x08190625);
pub const IID_IComponent: Tuid = uid(0xE831FF31, 0xF2D54301, 0x928EBBEE, 0x25697802);
pub const IID_IAudioProcessor: Tuid = uid(0x42043F99, 0xB7DA453C, 0xA569E79D, 0x9AAEC33D);
pub const IID_IEditController: Tuid = uid(0xDCD7BBE3, 0x7742448D, 0xA874AACC, 0x979C759E);
pub const IID_IPlugView: Tuid = uid(0x5BC32507, 0xD06049EA, 0xA6151B52, 0x2B755B29);

pub unsafe fn iid_eq(p: *const u8, iid: &Tuid) -> bool {
    !p.is_null() && std::slice::from_raw_parts(p, 16) == iid
}

/// Copy a str into a fixed C char array (NUL terminated, truncated if needed).
pub fn put_str(dst: &mut [c_char], s: &str) {
    let n = s.len().min(dst.len() - 1);
    for (d, b) in dst.iter_mut().zip(s.bytes().take(n)) { *d = b as c_char; }
    dst[n] = 0;
}
/// Copy a str into a UTF-16 String128.
pub fn put_str16(dst: &mut [u16; 128], s: &str) {
    let mut i = 0;
    for u in s.encode_utf16() { if i == 127 { break; } dst[i] = u; i += 1; }
    dst[i] = 0;
}

// ----- vtables -----

#[repr(C)]
pub struct FUnknownVtbl {
    pub queryInterface: unsafe extern "C" fn(*mut c_void, *const u8, *mut *mut c_void) -> TResult,
    pub addRef: unsafe extern "C" fn(*mut c_void) -> u32,
    pub release: unsafe extern "C" fn(*mut c_void) -> u32,
}

#[repr(C)]
pub struct PFactoryInfo { pub vendor: [c_char; 64], pub url: [c_char; 256], pub email: [c_char; 128], pub flags: i32 }
pub const kUnicode: i32 = 1 << 4;

#[repr(C)]
pub struct PClassInfo { pub cid: Tuid, pub cardinality: i32, pub category: [c_char; 32], pub name: [c_char; 64] }

#[repr(C)]
pub struct PClassInfo2 {
    pub cid: Tuid,
    pub cardinality: i32,
    pub category: [c_char; 32],
    pub name: [c_char; 64],
    pub classFlags: u32,
    pub subCategories: [c_char; 128],
    pub vendor: [c_char; 64],
    pub version: [c_char; 64],
    pub sdkVersion: [c_char; 64],
}
pub const kManyInstances: i32 = 0x7FFF_FFFF;

#[repr(C)]
pub struct IPluginFactory2Vtbl {
    pub unknown: FUnknownVtbl,
    pub getFactoryInfo: unsafe extern "C" fn(*mut c_void, *mut PFactoryInfo) -> TResult,
    pub countClasses: unsafe extern "C" fn(*mut c_void) -> i32,
    pub getClassInfo: unsafe extern "C" fn(*mut c_void, i32, *mut PClassInfo) -> TResult,
    pub createInstance: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, *mut *mut c_void) -> TResult,
    pub getClassInfo2: unsafe extern "C" fn(*mut c_void, i32, *mut PClassInfo2) -> TResult,
}

// IComponent / IAudioProcessor

pub const kAudio: i32 = 0;
pub const kEvent: i32 = 1;
pub const kInput: i32 = 0;
pub const kOutput: i32 = 1;
pub const kMain: i32 = 0;
pub const kDefaultActive: u32 = 1;
pub const kSample32: i32 = 0;
pub const kOffline: i32 = 2;
pub const kSpeakerStereo: u64 = 0b11;

#[repr(C)]
pub struct BusInfo { pub mediaType: i32, pub direction: i32, pub channelCount: i32, pub name: [u16; 128], pub busType: i32, pub flags: u32 }

#[repr(C)]
pub struct RoutingInfo { pub mediaType: i32, pub busIndex: i32, pub channel: i32 }

#[repr(C)]
pub struct IComponentVtbl {
    pub unknown: FUnknownVtbl,
    pub initialize: unsafe extern "C" fn(*mut c_void, *mut c_void) -> TResult,
    pub terminate: unsafe extern "C" fn(*mut c_void) -> TResult,
    pub getControllerClassId: unsafe extern "C" fn(*mut c_void, *mut u8) -> TResult,
    pub setIoMode: unsafe extern "C" fn(*mut c_void, i32) -> TResult,
    pub getBusCount: unsafe extern "C" fn(*mut c_void, i32, i32) -> i32,
    pub getBusInfo: unsafe extern "C" fn(*mut c_void, i32, i32, i32, *mut BusInfo) -> TResult,
    pub getRoutingInfo: unsafe extern "C" fn(*mut c_void, *mut RoutingInfo, *mut RoutingInfo) -> TResult,
    pub activateBus: unsafe extern "C" fn(*mut c_void, i32, i32, i32, TBool) -> TResult,
    pub setActive: unsafe extern "C" fn(*mut c_void, TBool) -> TResult,
    pub setState: unsafe extern "C" fn(*mut c_void, *mut IBStream) -> TResult,
    pub getState: unsafe extern "C" fn(*mut c_void, *mut IBStream) -> TResult,
}

#[repr(C)]
pub struct ProcessSetup { pub processMode: i32, pub symbolicSampleSize: i32, pub maxSamplesPerBlock: i32, pub sampleRate: f64 }

#[repr(C)]
pub struct AudioBusBuffers { pub numChannels: i32, pub silenceFlags: u64, pub channelBuffers: *mut *mut c_void }

#[repr(C)]
pub struct ProcessData {
    pub processMode: i32,
    pub symbolicSampleSize: i32,
    pub numSamples: i32,
    pub numInputs: i32,
    pub numOutputs: i32,
    pub inputs: *mut AudioBusBuffers,
    pub outputs: *mut AudioBusBuffers,
    pub inputParameterChanges: *mut c_void,
    pub outputParameterChanges: *mut c_void,
    pub inputEvents: *mut IEventList,
    pub outputEvents: *mut IEventList,
    pub processContext: *mut ProcessContext,
}

#[repr(C)]
pub struct ProcessContext {
    pub state: u32,
    pub sampleRate: f64,
    pub projectTimeSamples: i64,
    pub systemTime: i64,
    pub continousTimeSamples: i64,
    pub projectTimeMusic: f64,
    pub barPositionMusic: f64,
    pub cycleStartMusic: f64,
    pub cycleEndMusic: f64,
    pub tempo: f64,
    pub timeSigNumerator: i32,
    pub timeSigDenominator: i32,
    // (chord, smpte, frame rate and clock fields follow; not read)
}
pub const kPlaying: u32 = 1 << 1;
pub const kCycleActive: u32 = 1 << 2;
pub const kProjectTimeMusicValid: u32 = 1 << 9;
pub const kTempoValid: u32 = 1 << 10;

#[repr(C)]
pub struct IAudioProcessorVtbl {
    pub unknown: FUnknownVtbl,
    pub setBusArrangements: unsafe extern "C" fn(*mut c_void, *mut u64, i32, *mut u64, i32) -> TResult,
    pub getBusArrangement: unsafe extern "C" fn(*mut c_void, i32, i32, *mut u64) -> TResult,
    pub canProcessSampleSize: unsafe extern "C" fn(*mut c_void, i32) -> TResult,
    pub getLatencySamples: unsafe extern "C" fn(*mut c_void) -> u32,
    pub setupProcessing: unsafe extern "C" fn(*mut c_void, *mut ProcessSetup) -> TResult,
    pub setProcessing: unsafe extern "C" fn(*mut c_void, TBool) -> TResult,
    pub process: unsafe extern "C" fn(*mut c_void, *mut ProcessData) -> TResult,
    pub getTailSamples: unsafe extern "C" fn(*mut c_void) -> u32,
}

// Events

pub const kNoteOnEvent: u16 = 0;
pub const kNoteOffEvent: u16 = 1;
/// A plain MIDI controller message (ivstevents.h: LegacyMIDICCOutEvent), for output only.
pub const kLegacyMIDICCOutEvent: u16 = 65535;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NoteOnEvent { pub channel: i16, pub pitch: i16, pub tuning: f32, pub velocity: f32, pub length: i32, pub noteId: i32 }
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NoteOffEvent { pub channel: i16, pub pitch: i16, pub velocity: f32, pub noteId: i32, pub tuning: f32 }

/// Event's payload is a union whose largest member is 24 bytes with 8-byte alignment.
#[repr(C)]
#[derive(Clone, Copy)]
pub union EventBody { pub noteOn: NoteOnEvent, pub noteOff: NoteOffEvent, pub cc: LegacyMIDICCOutEvent, pub _size: [u64; 3] }

#[repr(C)]
#[derive(Clone, Copy)]
pub struct LegacyMIDICCOutEvent { pub controlNumber: u8, pub channel: i8, pub value: i8, pub value2: i8 }

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Event { pub busIndex: i32, pub sampleOffset: i32, pub ppqPosition: f64, pub flags: u16, pub type_: u16, pub body: EventBody }

#[repr(C)]
pub struct IEventListVtbl {
    pub unknown: FUnknownVtbl,
    pub getEventCount: unsafe extern "C" fn(*mut c_void) -> i32,
    pub getEvent: unsafe extern "C" fn(*mut c_void, i32, *mut Event) -> TResult,
    pub addEvent: unsafe extern "C" fn(*mut c_void, *mut Event) -> TResult,
}
#[repr(C)]
pub struct IEventList { pub vtbl: *const IEventListVtbl }

// IBStream

#[repr(C)]
pub struct IBStreamVtbl {
    pub unknown: FUnknownVtbl,
    pub read: unsafe extern "C" fn(*mut c_void, *mut c_void, i32, *mut i32) -> TResult,
    pub write: unsafe extern "C" fn(*mut c_void, *const c_void, i32, *mut i32) -> TResult,
    pub seek: unsafe extern "C" fn(*mut c_void, i64, i32, *mut i64) -> TResult,
    pub tell: unsafe extern "C" fn(*mut c_void, *mut i64) -> TResult,
}
#[repr(C)]
pub struct IBStream { pub vtbl: *const IBStreamVtbl }

impl IBStream {
    pub unsafe fn write_all(s: *mut IBStream, data: &[u8]) -> bool {
        let mut off = 0;
        while off < data.len() {
            let mut n = 0i32;
            let chunk = (data.len() - off).min(1 << 20) as i32;
            if ((*(*s).vtbl).write)(s as *mut c_void, data[off..].as_ptr() as *const c_void, chunk, &mut n) != kResultOk || n <= 0 { return false; }
            off += n as usize;
        }
        true
    }
    /// The whole stream, or None when it holds more than `limit` bytes (refused whole, never cut short). A host
    /// that says it read more than it was asked for is taken at the buffer's size.
    pub unsafe fn read_all(s: *mut IBStream, limit: usize) -> Option<Vec<u8>> {
        let mut out = vec![];
        let mut buf = [0u8; 4096];
        loop {
            let mut n = 0i32;
            let r = ((*(*s).vtbl).read)(s as *mut c_void, buf.as_mut_ptr() as *mut c_void, buf.len() as i32, &mut n);
            if r != kResultOk || n <= 0 { break; }
            out.extend_from_slice(&buf[..(n as usize).min(buf.len())]);
            if out.len() > limit { return None; }
        }
        Some(out)
    }
}

// IEditController

#[repr(C)]
pub struct IEditControllerVtbl {
    pub unknown: FUnknownVtbl,
    pub initialize: unsafe extern "C" fn(*mut c_void, *mut c_void) -> TResult,
    pub terminate: unsafe extern "C" fn(*mut c_void) -> TResult,
    pub setComponentState: unsafe extern "C" fn(*mut c_void, *mut IBStream) -> TResult,
    pub setState: unsafe extern "C" fn(*mut c_void, *mut IBStream) -> TResult,
    pub getState: unsafe extern "C" fn(*mut c_void, *mut IBStream) -> TResult,
    pub getParameterCount: unsafe extern "C" fn(*mut c_void) -> i32,
    pub getParameterInfo: unsafe extern "C" fn(*mut c_void, i32, *mut c_void) -> TResult,
    pub getParamStringByValue: unsafe extern "C" fn(*mut c_void, u32, f64, *mut u16) -> TResult,
    pub getParamValueByString: unsafe extern "C" fn(*mut c_void, u32, *const u16, *mut f64) -> TResult,
    pub normalizedParamToPlain: unsafe extern "C" fn(*mut c_void, u32, f64) -> f64,
    pub plainParamToNormalized: unsafe extern "C" fn(*mut c_void, u32, f64) -> f64,
    pub getParamNormalized: unsafe extern "C" fn(*mut c_void, u32) -> f64,
    pub setParamNormalized: unsafe extern "C" fn(*mut c_void, u32, f64) -> TResult,
    pub setComponentHandler: unsafe extern "C" fn(*mut c_void, *mut c_void) -> TResult,
    pub createView: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
}

// IPlugView

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ViewRect { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }

#[repr(C)]
pub struct IPlugViewVtbl {
    pub unknown: FUnknownVtbl,
    pub isPlatformTypeSupported: unsafe extern "C" fn(*mut c_void, *const c_char) -> TResult,
    pub attached: unsafe extern "C" fn(*mut c_void, *mut c_void, *const c_char) -> TResult,
    pub removed: unsafe extern "C" fn(*mut c_void) -> TResult,
    pub onWheel: unsafe extern "C" fn(*mut c_void, f32) -> TResult,
    pub onKeyDown: unsafe extern "C" fn(*mut c_void, u16, i16, i16) -> TResult,
    pub onKeyUp: unsafe extern "C" fn(*mut c_void, u16, i16, i16) -> TResult,
    pub getSize: unsafe extern "C" fn(*mut c_void, *mut ViewRect) -> TResult,
    pub onSize: unsafe extern "C" fn(*mut c_void, *mut ViewRect) -> TResult,
    pub onFocus: unsafe extern "C" fn(*mut c_void, TBool) -> TResult,
    pub setFrame: unsafe extern "C" fn(*mut c_void, *mut c_void) -> TResult,
    pub canResize: unsafe extern "C" fn(*mut c_void) -> TResult,
    pub checkSizeConstraint: unsafe extern "C" fn(*mut c_void, *mut ViewRect) -> TResult,
}

// VirtualKeyCodes (pluginterfaces/gui/iplugview.h keycodes.h)
pub const KEY_BACK: i16 = 1;
pub const KEY_TAB: i16 = 2;
pub const KEY_RETURN: i16 = 4;
pub const KEY_ESCAPE: i16 = 6;
pub const KEY_SPACE: i16 = 7;
pub const KEY_LEFT: i16 = 11;
pub const KEY_UP: i16 = 12;
pub const KEY_RIGHT: i16 = 13;
pub const KEY_DOWN: i16 = 14;
pub const KEY_ENTER: i16 = 19;
pub const KEY_DELETE: i16 = 22;
pub const kShiftKey: i16 = 1;
pub const kAlternateKey: i16 = 2;
pub const kCommandKey: i16 = 4;

#[cfg(test)]
mod layout {
    use super::*;
    use std::mem::{offset_of, size_of};
    // Sizes and offsets the host's C++ compiler produces for the same structs.
    #[test]
    fn struct_layouts_match_the_sdk() {
        assert_eq!(size_of::<PFactoryInfo>(), 452);
        assert_eq!(size_of::<PClassInfo>(), 116);
        assert_eq!(size_of::<PClassInfo2>(), 440);
        assert_eq!(size_of::<BusInfo>(), 276);
        assert_eq!(offset_of!(ProcessSetup, sampleRate), 16);
        assert_eq!(offset_of!(AudioBusBuffers, silenceFlags), 8);
        assert_eq!(offset_of!(ProcessData, inputs), 24);
        assert_eq!(offset_of!(ProcessData, processContext), 72);
        assert_eq!(offset_of!(ProcessContext, projectTimeMusic), 40);
        assert_eq!(offset_of!(ProcessContext, tempo), 72);
        assert_eq!(offset_of!(Event, type_), 18);
        assert_eq!(offset_of!(Event, body), 24);
        assert_eq!(size_of::<Event>(), 48);
        assert_eq!(size_of::<NoteOnEvent>(), 20);
        assert_eq!(size_of::<LegacyMIDICCOutEvent>(), 4);
        assert_eq!(uid(0x7A4D811C, 0x52114A1F, 0xAED9D2EE, 0x0B43BF9F)[..4], [0x7A, 0x4D, 0x81, 0x1C]);
    }
}
