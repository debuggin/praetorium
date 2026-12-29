//! What a touch screen itself reports, beside whoever gets the touch. Windows keeps a touch that begins at the screen's edge
//! for gestures of its own, and no window hears of it. Here it is still heard, so that a stroke from the upper edge counts.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::POINTER_DEVICE_INFO;
use windows::Win32::UI::Input::Pointer::GetPointerDevices;
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result};

// Usages of the HID standard.
const DESKTOP: u16 = 0x01;
const X: u16 = 0x30;
const Y: u16 = 0x31;
const DIGITIZER: u16 = 0x0D;
const TOUCH_SCREEN: u16 = 0x04;
const TIP: u16 = 0x42;

/// How far a finger goes down, at 100%, before it is a stroke.
const FAR: i32 = 24;

#[derive(Default)]
pub struct Panels {
    known: RefCell<HashMap<isize, Panel>>,
    stroke: Cell<Stroke>,
    /// The window got the touch that is going on.
    given: Cell<bool>,
    /// The only finger on this window: its screen, and where it is.
    finger: Cell<Option<(RECT, POINT)>>,
}

struct Panel {
    /// What Windows needs to read this screen's reports, as words so that it lies right in memory.
    form: Vec<u64>,
    /// For each finger its part of the report, and the greatest x and y.
    fingers: Vec<(u16, i32, i32)>,
}

/// The touch that is going on, from its first finger to the last.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Stroke {
    #[default]
    None,
    One {
        screen: RECT,
        start: POINT,
    },
    /// It counts no more: it was told, or a second finger came.
    Over,
}

impl Panels {
    pub fn listen(window: HWND) -> Result<()> {
        let screens =
            RAWINPUTDEVICE { usUsagePage: DIGITIZER, usUsage: TOUCH_SCREEN, dwFlags: RIDEV_INPUTSINK, hwndTarget: window };
        unsafe { RegisterRawInputDevices(&[screens], size_of::<RAWINPUTDEVICE>() as u32) }
    }

    /// The window has the touch, so the page does what is to be done.
    pub fn given(&self) {
        self.given.set(true);
    }

    /// Where the only finger is that Windows keeps from the window. One that is held still near the edge of the screen it keeps
    /// until it is lifted, and one that moves there for good.
    pub fn kept(&self) -> Option<POINT> {
        self.finger.get().filter(|_| !self.given.get()).map(|(_, at)| at)
    }

    /// Whether this report makes a stroke down from the upper edge that Windows kept from the window.
    pub fn drawn(&self, window: HWND, report: LPARAM) -> bool {
        let Some((device, fingers)) = self.read(report) else { return false };
        let before = self.stroke.get();
        let (stroke, drawn) = match (before, &fingers[..]) {
            (_, []) => (Stroke::None, false),
            (Stroke::None, &[at]) => {
                self.given.set(false);
                (begin(window, device, at).unwrap_or(Stroke::Over), false)
            }
            (Stroke::One { screen, start }, &[at]) => {
                let far = FAR * unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(window) } as i32 / 96;
                match self.given.get() {
                    true => (Stroke::Over, false),
                    false if down_from_above(screen, start, place(screen, at), far) => (Stroke::Over, true),
                    false => (before, false),
                }
            }
            _ => (Stroke::Over, false),
        };
        self.finger.set(match (before, stroke, &fingers[..]) {
            (Stroke::None, Stroke::One { screen, start }, _) => Some((screen, start)),
            (_, _, &[at]) => self.finger.get().map(|(screen, _)| (screen, place(screen, at))),
            _ => None,
        });
        self.stroke.set(stroke);
        drawn
    }

    /// Which screen reports, and where fingers are, from 0 to 1 across and down the glass.
    fn read(&self, report: LPARAM) -> Option<(HANDLE, Vec<(f64, f64)>)> {
        let input = HRAWINPUT(report.0 as *mut _);
        let head = size_of::<RAWINPUTHEADER>() as u32;
        let mut size = 0;
        unsafe {
            GetRawInputData(input, RID_INPUT, None, &mut size, head);
            let mut room = vec![0u64; size as usize / 8 + 1];
            if GetRawInputData(input, RID_INPUT, Some(room.as_mut_ptr().cast()), &mut size, head) != size {
                return None;
            }
            let input = &*room.as_ptr().cast::<RAWINPUT>();
            if input.header.dwType != RIM_TYPEHID.0 || input.data.hid.dwCount == 0 {
                return None;
            }
            let device = input.header.hDevice;
            let mut known = self.known.borrow_mut();
            let panel = known.entry(device.0 as isize).or_insert_with(|| Panel::of(device));
            // Several reports come together only when this was slow, and then the last one says how things are.
            let length = input.data.hid.dwSizeHid as usize;
            let last = (&raw const input.data.hid.bRawData).cast::<u8>().add((input.data.hid.dwCount as usize - 1) * length);
            Some((device, panel.fingers(std::slice::from_raw_parts_mut(last.cast_mut(), length))))
        }
    }
}

impl Panel {
    fn of(device: HANDLE) -> Self {
        let mut size = 0;
        unsafe {
            GetRawInputDeviceInfoW(Some(device), RIDI_PREPARSEDDATA, None, &mut size);
            let mut form = vec![0u64; size as usize / 8 + 1];
            GetRawInputDeviceInfoW(Some(device), RIDI_PREPARSEDDATA, Some(form.as_mut_ptr().cast()), &mut size);
            let read = PHIDP_PREPARSED_DATA(form.as_ptr() as isize);
            let mut all = HIDP_CAPS::default();
            let _ = HidP_GetCaps(read, &mut all);
            let mut count = all.NumberInputValueCaps;
            let mut values = vec![HIDP_VALUE_CAPS::default(); count as usize];
            let _ = HidP_GetValueCaps(HidP_Input, values.as_mut_ptr(), &mut count, read);
            let most = |usage| {
                let fits = move |v: &&HIDP_VALUE_CAPS| v.UsagePage == DESKTOP && v.Anonymous.NotRange.Usage == usage;
                values.iter().filter(fits).map(|v| (v.LinkCollection, v.LogicalMax)).collect::<HashMap<_, _>>()
            };
            let (wide, high) = (most(X), most(Y));
            let fingers = wide.iter().filter_map(|(part, &x)| Some((*part, x, *high.get(part)?))).filter(|f| f.1 > 0 && f.2 > 0);
            Self { fingers: fingers.collect(), form }
        }
    }

    fn fingers(&self, report: &mut [u8]) -> Vec<(f64, f64)> {
        let read = PHIDP_PREPARSED_DATA(self.form.as_ptr() as isize);
        let mut down = vec![];
        for &(part, wide, high) in &self.fingers {
            let (mut on, mut many, mut x, mut y) = ([0u16; 32], 32, 0, 0);
            unsafe {
                let tip = HidP_GetUsages(HidP_Input, DIGITIZER, Some(part), on.as_mut_ptr(), &mut many, read, report).is_ok()
                    && on.iter().take(many as usize).any(|&usage| usage == TIP);
                if tip
                    && HidP_GetUsageValue(HidP_Input, DESKTOP, Some(part), X, &mut x, read, report).is_ok()
                    && HidP_GetUsageValue(HidP_Input, DESKTOP, Some(part), Y, &mut y, read, report).is_ok()
                {
                    down.push((x as f64 / wide as f64, y as f64 / high as f64));
                }
            }
        }
        down
    }
}

/// A touch begins. None when it is not on this window.
fn begin(window: HWND, device: HANDLE, at: (f64, f64)) -> Option<Stroke> {
    unsafe {
        let mut count = 0;
        GetPointerDevices(&mut count, None).ok()?;
        let mut devices = vec![POINTER_DEVICE_INFO::default(); count as usize];
        GetPointerDevices(&mut count, Some(devices.as_mut_ptr())).ok()?;
        let monitor = devices.iter().find(|d| d.device == device)?.monitor;
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        GetMonitorInfoW(monitor, (&raw mut info).cast()).ok().ok()?;
        let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
        EnumDisplaySettingsW(PCWSTR(info.szDevice.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode).ok().ok()?;
        // The glass is not turned with the picture. That needs no more than the place where the touch began.
        if mode.Anonymous1.Anonymous2.dmDisplayOrientation != DMDO_DEFAULT {
            return None;
        }
        let screen = info.monitorInfo.rcMonitor;
        let start = place(screen, at);
        (GetAncestor(WindowFromPoint(start), GA_ROOT) == window).then_some(Stroke::One { screen, start })
    }
}

fn place(screen: RECT, (x, y): (f64, f64)) -> POINT {
    let part = |start: i32, end: i32, at: f64| start + ((end - start) as f64 * at) as i32;
    POINT { x: part(screen.left, screen.right, x), y: part(screen.top, screen.bottom, y) }
}

/// It began nearer to the upper edge of the screen than to any other, and went down rather than aside.
fn down_from_above(screen: RECT, start: POINT, now: POINT, far: i32) -> bool {
    let above = start.y - screen.top;
    let others = [screen.bottom - start.y, start.x - screen.left, screen.right - start.x];
    let (aside, down) = ((now.x - start.x).abs(), now.y - start.y);
    others.iter().all(|&other| above <= other) && down >= far && down > aside
}

#[test]
fn only_a_stroke_down_from_the_upper_edge_counts() {
    let screen = RECT { left: -2560, top: 0, right: 0, bottom: 720 };
    let counts = |from: (i32, i32), to: (i32, i32)| {
        down_from_above(screen, POINT { x: from.0, y: from.1 }, POINT { x: to.0, y: to.1 }, 24)
    };
    for above in [0, 9, 14, 22, 31, 39] {
        assert!(counts((-1300, above), (-1290, above + 30)));
    }
    assert!(!counts((-1300, 9), (-1300, 30)), "too short");
    assert!(!counts((-1300, 9), (-1200, 60)), "aside");
    assert!(!counts((-1300, 700), (-1300, 600)), "up from below");
    assert!(!counts((-2555, 300), (-2550, 500)), "along the left edge");
    assert!(!counts((-4, 300), (-4, 500)), "along the right edge");
    assert_eq!(place(screen, (0.5, 0.25)), POINT { x: -1280, y: 180 });
}
