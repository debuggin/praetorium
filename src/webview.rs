//! A board in a window of our own on Windows, with the page in the WebView2 that comes with it.
//!
//! In a browser's window a touch takes the pointer to the finger and brings the window to the front, and nothing outside the
//! browser can prevent it. This window takes the touches itself and hands them to the page. Windows never sees them again, so
//! the pointer stays where the mouse left it, and the program one works in stays in front.
use crate::panel::Panels;
use serde::{Deserialize, Serialize};
use std::cell::{Cell, OnceCell, RefCell};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::Pointer::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, Error, HSTRING, Interface, PCWSTR, PWSTR, Result, w};

/// The word by which the program is told to be a board's window. It is not for typing.
pub const WORD: &str = "board-window";
/// How near to its edge the mouse changes the window's size, at 100%.
const EDGE: i32 = 5;
/// The same board was opened again.
const AGAIN: u32 = WM_APP;
/// Something else than the user's hand has moved the window.
const CARRIED: u32 = WM_APP + 1;

/// Chromium itself sets the pointer to where a finger comes down, whenever the mouse is outside its window, to be ready for a
/// drag to another program (DesktopWindowTreeHostWin::HandleTouchEvent). It is a feature that can be switched off.
const BROWSER: &str = "--disable-features=EnableTouchDragCursorSync";

/// How small a finger makes the window at most, at 100%: its bar and its edges can still be held.
const LEAST: (i32, i32) = (320, 160);

/// What the page finds in this window and in no other. `praetoriumClose` closes it. `praetoriumMove` lets the mouse, whose
/// button is down, take it along. `praetoriumHold` lets the finger that is down do so, or only the edges that are named. The
/// event `praetoriumlet` says that this is over. `praetoriumScreens` asks for the screens of this computer, which the event
/// `praetoriumscreens` brings, and `praetoriumSend` sends the window to one of them.
///
/// The rest says when a field for text is tapped, and when nobody types any more. It also keeps a finger from starting a drag
/// that belongs to Windows, which would hold the window up: such a drag waits for a button of the mouse to come up.
const PAGE: &str = r#"(() => {
  const say = (word) => chrome.webview.postMessage(word)
  window.praetoriumClose = () => say('close')
  window.praetoriumMove = () => say('move')
  window.praetoriumHold = (edges = '') => say('hold ' + edges)
  window.praetoriumScreens = () => say('screens')
  window.praetoriumSend = (key) => say('screen ' + key)
  let finger = false, typing = false
  const field = (e) => e instanceof HTMLTextAreaElement || e?.isContentEditable
    || (e instanceof HTMLInputElement && !/^(button|checkbox|color|file|hidden|image|radio|range|reset|submit)$/.test(e.type))
  const look = () => setTimeout(() => typing && !field(document.activeElement) && say((typing = false, 'typed')))
  addEventListener('pointerdown', (event) => (finger = event.pointerType === 'touch'), true)
  addEventListener('dragstart', (event) => finger && event.preventDefault(), true)
  addEventListener('click', (event) => {
    if (finger && field(event.target.closest?.('input, textarea, [contenteditable]'))) say((typing = true, 'type'))
    look()
  }, true)
  addEventListener('keyup', look, true)
  addEventListener('focusout', look, true)
})()"#;

/// One of the screens of this computer.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct Screen {
    /// What Windows calls the monitor at its socket. That stays when the monitor is moved, turned or away for a while.
    name: String,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

/// Where the window stood, in pixels. A browser's window has a file of its own, since a browser counts in other units.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct Place {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    #[serde(default)]
    maximised: bool,
    /// The screen it stood on, as that was then. Older files don't say it.
    #[serde(default)]
    screen: Option<Screen>,
}

impl Place {
    /// The last one of this window, or that of the browser's window it follows.
    fn read(data: &Path, id: &str) -> Option<Self> {
        ["window", "screen"].iter().find_map(|kind| {
            let place: Self = serde_json::from_slice(&std::fs::read(data.join(format!("{kind}-{id}.json"))).ok()?).ok()?;
            (place.width > 0 && place.height > 0).then(|| place.at_home())
        })
    }

    /// Windows may carry a maximised window to another screen and leave the place it had before on the old one. It would be
    /// maximised there again, so that place becomes the whole screen it is on.
    fn at_home(self) -> Self {
        match &self.screen {
            Some(screen)
                if self.maximised
                    && (self.left >= screen.right
                        || self.top >= screen.bottom
                        || self.left + self.width <= screen.left
                        || self.top + self.height <= screen.top) =>
            {
                let &Screen { left, top, right, bottom, .. } = screen;
                Self { left, top, width: right - left, height: bottom - top, ..self }
            }
            _ => self,
        }
    }

    /// The same place on its screen when that lies elsewhere now or has another size, so that what filled it fills it again.
    /// None when that screen is away.
    fn on(&self, screens: &[Screen]) -> Option<Self> {
        let Some(then) = &self.screen else { return Some(self.clone()) };
        let now = screens.iter().find(|screen| screen.name == then.name)?;
        let along = |at: i32, (from, to): (i32, i32), (start, end): (i32, i32)| {
            start + ((at - from) as f64 * (end - start) as f64 / (to - from) as f64).round() as i32
        };
        let across = |x| along(x, (then.left, then.right), (now.left, now.right));
        let down = |y| along(y, (then.top, then.bottom), (now.top, now.bottom));
        let (left, top) = (across(self.left), down(self.top));
        Some(Self {
            left,
            top,
            width: across(self.left + self.width) - left,
            height: down(self.top + self.height) - top,
            maximised: self.maximised,
            screen: Some(now.clone()),
        })
    }
}

/// All screens as they are now.
fn screens() -> Vec<Screen> {
    monitors().into_iter().filter_map(screen).collect()
}

fn monitors() -> Vec<HMONITOR> {
    unsafe extern "system" fn one(monitor: HMONITOR, _: HDC, _: *mut RECT, all: LPARAM) -> BOOL {
        unsafe { (*(all.0 as *mut Vec<HMONITOR>)).push(monitor) };
        true.into()
    }
    let mut all = vec![];
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(one), LPARAM(&raw mut all as isize)) };
    all
}

/// What monitors call themselves, as Windows' settings show it, by what Windows calls them at their sockets.
fn called() -> Vec<(String, String)> {
    let (mut paths, mut modes) = (0, 0);
    unsafe {
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes).is_err() {
            return vec![];
        }
        let mut path = vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize];
        let mut mode = vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize];
        let all = QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut paths, path.as_mut_ptr(), &mut modes, mode.as_mut_ptr(), None);
        if all.is_err() {
            return vec![];
        }
        path.truncate(paths as usize);
        let name = |path: &DISPLAYCONFIG_PATH_INFO| {
            let mut name = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            name.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                size: size_of_val(&name) as u32,
                adapterId: path.targetInfo.adapterId,
                id: path.targetInfo.id,
            };
            (DisplayConfigGetDeviceInfo(&mut name.header) == 0).then_some(())?;
            let text = |text: &[u16]| PCWSTR(text.as_ptr()).to_string().ok().filter(|text| !text.is_empty());
            Some((text(&name.monitorDevicePath)?, text(&name.monitorFriendlyDeviceName)?))
        };
        path.iter().filter_map(name).collect()
    }
}

fn screen(monitor: HMONITOR) -> Option<Screen> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    let mut device = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
    let name = unsafe {
        GetMonitorInfoW(monitor, (&raw mut info).cast()).ok().ok()?;
        let output = PCWSTR(info.szDevice.as_ptr());
        // A screen without a monitor, as in a session from afar, has only the name of its output.
        let found =
            EnumDisplayDevicesW(output, 0, &mut device, EDD_GET_DEVICE_INTERFACE_NAME).as_bool() && device.DeviceID[0] != 0;
        if found { PCWSTR(device.DeviceID.as_ptr()).to_string() } else { output.to_string() }.ok()?
    };
    let RECT { left, top, right, bottom } = info.monitorInfo.rcMonitor;
    Some(Screen { name, left, top, right, bottom })
}

fn info(monitor: HMONITOR) -> MONITORINFO {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(monitor, &mut info) };
    info
}

/// How far the task bar moves the corner of a screen. Windows counts the place of a maximised window from there.
fn corner(screen: &MONITORINFO) -> (i32, i32) {
    (screen.rcWork.left - screen.rcMonitor.left, screen.rcWork.top - screen.rcMonitor.top)
}

/// The class is the board's own, so that a second start finds the first one's window.
fn class(id: &str) -> HSTRING {
    format!("Praetorium.Board.{id}").into()
}

/// Every Windows 11 has the runtime, and most of Windows 10.
fn there() -> bool {
    let mut version = PWSTR::null();
    let found = unsafe { GetAvailableCoreWebView2BrowserVersionString(None, &mut version) };
    !take_pwstr(version).is_empty() && found.is_ok()
}

/// Starts the program anew for the window, without a console, and waits until it is there or says what is wrong.
pub fn start(data: &Path, base: &str, id: &str) -> std::result::Result<(), String> {
    if let Ok(window) = unsafe { FindWindowW(&class(id), None) } {
        return unsafe { PostMessageW(Some(window), AGAIN, WPARAM(0), LPARAM(0)) }.map_err(|e| e.message());
    }
    if !there() {
        return Err("Microsoft's WebView2 Runtime isn't on this Windows".into());
    }
    let data = std::path::absolute(data).map_err(|e| e.to_string())?;
    let mut window = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    window.args(["--data".as_ref(), data.as_os_str(), WORD.as_ref(), base.as_ref(), id.as_ref()]);
    let alone = windows_sys::Win32::System::Threading::DETACHED_PROCESS;
    // What was given to this program to write to is not for the window, or whoever reads it would wait until that is closed.
    unsafe {
        use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
        use windows_sys::Win32::System::Console::{GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE};
        for own in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            SetHandleInformation(GetStdHandle(own), HANDLE_FLAG_INHERIT, 0);
        }
    }
    std::os::windows::process::CommandExt::creation_flags(&mut window, alone);
    let window = window.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let mut said = String::new();
    let _ = std::io::Read::read_to_string(&mut window.stdout.unwrap(), &mut said);
    match said.trim() {
        "ready" => Ok(()),
        "" => Err("the board's window ended before it was there".into()),
        why => Err(why.to_owned()),
    }
}

/// The program as a board's window, until it is closed.
pub fn run(data: &Path, base: &str, id: &str) -> std::result::Result<(), String> {
    let board = show(data, base, id).map_err(|e| e.message());
    // Whoever started this waits for one word, and for the end of what is said.
    println!("{}", board.as_ref().map_or_else(String::clone, |_| "ready".into()));
    unsafe {
        use windows_sys::Win32::System::Console::{GetStdHandle, STD_OUTPUT_HANDLE, SetStdHandle};
        let out = GetStdHandle(STD_OUTPUT_HANDLE);
        SetStdHandle(STD_OUTPUT_HANDLE, std::ptr::null_mut());
        windows_sys::Win32::Foundation::CloseHandle(out);
    }
    let _board = board?;
    while next()? {}
    Ok(())
}

/// Waits for a message and handles it. False when the window is gone.
fn next() -> std::result::Result<bool, String> {
    let mut message = MSG::default();
    unsafe {
        match GetMessageW(&mut message, None, 0, 0).0 {
            0 => return Ok(false),
            -1 => return Err(Error::from_thread().message()),
            _ => {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
    Ok(true)
}

/// Waits for an answer of WebView2, which comes with the messages.
fn answer<T>(answer: &mpsc::Receiver<Result<T>>) -> Result<T> {
    loop {
        if let Ok(answer) = answer.try_recv() {
            return answer;
        }
        if !next().unwrap_or(false) {
            return Err(E_ABORT.into());
        }
    }
}

struct Board {
    window: HWND,
    file: PathBuf,
    /// The page and what draws it. The window is there first.
    view: OnceCell<View>,
    /// Whether the window may come to the front and have the keyboard.
    may: Cell<bool>,
    /// What was in front before one typed here.
    before: Cell<HWND>,
    /// The mouse is over the window.
    inside: Cell<bool>,
    moving: Cell<Moving>,
    place: RefCell<Option<Place>>,
    /// The screens for which it stands where it stands.
    screens: RefCell<Vec<Screen>>,
    panels: Panels,
    /// The fingers of which the window hears, and where on the screen they are.
    fingers: RefCell<Vec<(u32, POINT)>>,
    /// The finger that Windows keeps from the window.
    kept: Cell<Option<POINT>>,
    held: Cell<Option<Held>>,
}

/// Who decides the size as the window crosses to another scale. Only the final place is remembered.
#[derive(Clone, Copy, PartialEq)]
enum Moving {
    Still,
    Windows,
    Board,
}

/// A finger has hold of the window.
#[derive(Clone, Copy)]
struct Held {
    /// Its number. None is the one that Windows keeps.
    by: Option<u32>,
    at: POINT,
    /// Where the window stood then.
    from: RECT,
    /// Whether it goes along at the left, the top, the right and the bottom.
    edges: [bool; 4],
}

struct View {
    environment: ICoreWebView2Environment3,
    controller: ICoreWebView2Controller,
    composition: ICoreWebView2CompositionController,
    page: ICoreWebView2,
    _drawn: (IDCompositionDesktopDevice, IDCompositionTarget, IDCompositionVisual2),
}

fn show(data: &Path, base: &str, id: &str) -> Result<Box<Board>> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let board = Board::window(data, id)?;
    board.view(&data.join("webview"), &format!("{base}/?app=1#/board/{id}"))?;
    *board.place.borrow_mut() = Place::read(data, id);
    board.stand(true)?;
    board.fit()?;
    // Without it the bar still comes for the mouse.
    let _ = Panels::listen(board.window);
    Ok(board)
}

impl Board {
    fn window(data: &Path, id: &str) -> Result<Box<Self>> {
        unsafe {
            let module: HINSTANCE = GetModuleHandleW(None)?.into();
            let class = class(id);
            let kind = WNDCLASSW {
                style: CS_DBLCLKS,
                lpfnWndProc: Some(told),
                hInstance: module,
                lpszClassName: PCWSTR(class.as_ptr()),
                ..Default::default()
            };
            if RegisterClassW(&kind) == 0 {
                return Err(Error::from_thread());
            }
            // A window that is not activated and belongs to another one that nobody sees is in neither the task bar nor
            // Alt+Tab. A tool window isn't either, but Windows moves none by its keys, nor along with its screen.
            let nobody = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("Static"),
                None,
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(module),
                None,
            )?;
            // Without the box to minimise it nothing makes it vanish.
            let window = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
                &class,
                w!("Praetorium"),
                WS_OVERLAPPEDWINDOW & !WS_MINIMIZEBOX,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                Some(nobody),
                None,
                Some(module),
                None,
            )?;
            let board = Box::new(Self {
                window,
                file: data.join(format!("window-{id}.json")),
                view: OnceCell::new(),
                may: Cell::new(false),
                before: Cell::default(),
                inside: Cell::new(false),
                moving: Cell::new(Moving::Still),
                place: RefCell::default(),
                screens: RefCell::new(screens()),
                panels: Panels::default(),
                fingers: RefCell::default(),
                kept: Cell::new(None),
                held: Cell::new(None),
            });
            SetWindowLongPtrW(window, GWLP_USERDATA, &raw const *board as isize);
            SetWindowsHookExW(WH_CBT, Some(may_front), None, GetCurrentThreadId())?;
            for (what, value) in
                [(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND.0 as u32), (DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE)]
            {
                // Windows 10 knows neither, and has neither.
                let _ = DwmSetWindowAttribute(window, what, (&raw const value).cast(), 4);
            }
            // The frame was measured before there was somebody to say that there is none.
            SetWindowPos(window, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)?;
            Ok(board)
        }
    }

    fn view(&self, folder: &Path, url: &str) -> Result<()> {
        unsafe {
            let options = CoreWebView2EnvironmentOptions::default();
            options.set_additional_browser_arguments(BROWSER.into());
            let options: ICoreWebView2EnvironmentOptions = options.into();
            let (told, environment) = mpsc::channel();
            CreateCoreWebView2EnvironmentWithOptions(
                None,
                &HSTRING::from(folder),
                &options,
                &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |done, made| {
                    let _ = told.send(done.and_then(|()| made.ok_or_else(|| E_POINTER.into())));
                    Ok(())
                })),
            )?;
            let environment: ICoreWebView2Environment3 = answer(&environment)?.cast()?;
            let (told, composition) = mpsc::channel();
            environment.CreateCoreWebView2CompositionController(
                self.window,
                &CreateCoreWebView2CompositionControllerCompletedHandler::create(Box::new(move |done, made| {
                    let _ = told.send(done.and_then(|()| made.ok_or_else(|| E_POINTER.into())));
                    Ok(())
                })),
            )?;
            let composition = answer(&composition)?;
            let controller: ICoreWebView2Controller = composition.cast()?;
            let device: IDCompositionDesktopDevice = DCompositionCreateDevice2(None)?;
            let target = device.CreateTargetForHwnd(self.window, true)?;
            let visual = device.CreateVisual()?;
            target.SetRoot(&visual)?;
            composition.SetRootVisualTarget(&visual)?;
            device.Commit()?;
            // Nothing is there before the page has drawn: only the page knows whether it is light or dark.
            controller.cast::<ICoreWebView2Controller2>()?.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR::default())?;
            let page = controller.CoreWebView2()?;
            only_the_page(&page.Settings()?.cast()?)?;
            self.listen(&page, &controller, &composition, url)?;
            let (told, added) = mpsc::channel();
            page.AddScriptToExecuteOnDocumentCreated(
                &HSTRING::from(PAGE),
                &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |done, _| {
                    let _ = told.send(done);
                    Ok(())
                })),
            )?;
            answer(&added)?;
            page.Navigate(&HSTRING::from(url))?;
            let _ = self.view.set(View { environment, controller, composition, page, _drawn: (device, target, visual) });
        }
        Ok(())
    }

    /// All of these are called on the window's own thread, and only while the window is there.
    fn listen(
        &self,
        page: &ICoreWebView2,
        controller: &ICoreWebView2Controller,
        composition: &ICoreWebView2CompositionController,
        url: &str,
    ) -> Result<()> {
        let window = self.window;
        let board = move || unsafe { &*(GetWindowLongPtrW(window, GWLP_USERDATA) as *const Board) };
        let home = origin(url).to_owned();
        let mut token = 0;
        unsafe {
            page.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    let args = args.ok_or(E_POINTER)?;
                    let mut to = PWSTR::null();
                    args.Uri(&mut to)?;
                    let to = take_pwstr(to);
                    // What waits() says is a page of ours. No other can lead to one like it.
                    if origin(&to) != home && !to.starts_with("data:text/html") {
                        args.SetCancel(true)?;
                        outside(&to);
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            page.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
                    let args = args.ok_or(E_POINTER)?;
                    let mut to = PWSTR::null();
                    args.Uri(&mut to)?;
                    args.SetHandled(true)?;
                    outside(&take_pwstr(to));
                    Ok(())
                })),
                &mut token,
            )?;
            page.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                    let mut said = PWSTR::null();
                    args.ok_or(E_POINTER)?.TryGetWebMessageAsString(&mut said)?;
                    let said = take_pwstr(said);
                    if let Some(edges) = said.strip_prefix("hold ") {
                        return board().hold(edges);
                    }
                    if let Some(key) = said.strip_prefix("screen ") {
                        return board().send(key);
                    }
                    match said.as_str() {
                        "screens" => board().say_screens(),
                        "type" => board().type_here(),
                        "typed" => board().typed(),
                        "move" => board().take_along(),
                        "close" => PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0))?,
                        _ => {}
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            let address = url.to_owned();
            page.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |page, args| {
                    let args = args.ok_or(E_POINTER)?;
                    let (mut done, mut why) = (BOOL::default(), COREWEBVIEW2_WEB_ERROR_STATUS::default());
                    args.IsSuccess(&mut done)?;
                    args.WebErrorStatus(&mut why)?;
                    // An address that went to the browser was called off here.
                    if !done.as_bool() && why != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                        page.ok_or(E_POINTER)?.NavigateToString(&HSTRING::from(waits(&address)))?;
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            page.add_ProcessFailed(
                &ProcessFailedEventHandler::create(Box::new(move |page, args| {
                    let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                    args.ok_or(E_POINTER)?.ProcessFailedKind(&mut kind)?;
                    match kind {
                        COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => {
                            PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0))
                        }
                        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => page.ok_or(E_POINTER)?.Reload(),
                        _ => Ok(()),
                    }
                })),
                &mut token,
            )?;
            // The key of the window itself, which the page would keep. Alt+Space reaches it.
            controller.add_AcceleratorKeyPressed(
                &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                    let args = args.ok_or(E_POINTER)?;
                    let (mut kind, mut key) = (COREWEBVIEW2_KEY_EVENT_KIND::default(), 0);
                    args.KeyEventKind(&mut kind)?;
                    args.VirtualKey(&mut key)?;
                    if kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN && VIRTUAL_KEY(key as u16) == VK_F4 {
                        args.SetHandled(true)?;
                        PostMessageW(Some(window), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0))?;
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            composition.add_CursorChanged(
                &CursorChangedEventHandler::create(Box::new(move |_, _| {
                    if board().inside.get() {
                        SendMessageW(window, WM_SETCURSOR, Some(WPARAM(window.0 as usize)), Some(LPARAM(HTCLIENT as isize)));
                    }
                    Ok(())
                })),
                &mut token,
            )
        }
    }

    /// A field was tapped: the keyboard comes here for as long as one types.
    fn type_here(&self) {
        unsafe {
            let front = GetForegroundWindow();
            if front != self.window {
                self.before.set(front);
                self.may.set(true);
                let _ = SetForegroundWindow(self.window);
            }
        }
    }

    fn typed(&self) {
        let before = self.before.take();
        unsafe {
            if !before.is_invalid() && GetForegroundWindow() == self.window && IsWindow(Some(before)).as_bool() {
                let _ = SetForegroundWindow(before);
            }
        }
    }

    fn fit(&self) -> Result<()> {
        let Some(view) = self.view.get() else { return Ok(()) };
        let mut area = RECT::default();
        unsafe {
            GetClientRect(self.window, &mut area)?;
            view.controller.SetIsVisible(IsWindowVisible(self.window).as_bool() && !IsIconic(self.window).as_bool())?;
            view.controller.SetBounds(area)
        }
    }

    /// The bar is held with the mouse, and the window goes along as any window does by its title bar.
    fn take_along(&self) {
        unsafe {
            // Let go before the page's word came here.
            if GetKeyState(VK_LBUTTON.0 as i32) >= 0 {
                return self.tell("praetoriumlet", "[]");
            }
            let mut at = POINT::default();
            let _ = GetCursorPos(&mut at);
            let screen = LPARAM((at.y as isize) << 16 | (at.x as isize & 0xFFFF));
            let _ = ScreenToClient(self.window, &mut at);
            // From here on Windows has the button, and the page wouldn't hear that it comes up.
            let _ = self.mouse(WM_LBUTTONUP, WPARAM(0), LPARAM((at.y as isize) << 16 | (at.x as isize & 0xFFFF)));
            let _ = ReleaseCapture();
            let _ = PostMessageW(Some(self.window), WM_SYSCOMMAND, WPARAM((SC_MOVE | HTCAPTION) as usize), screen);
        }
    }

    /// An event for the page.
    fn tell(&self, name: &str, detail: &str) {
        if let Some(view) = self.view.get() {
            let script = format!("dispatchEvent(new CustomEvent('{name}', {{ detail: {detail} }}))");
            let _ = unsafe { view.page.ExecuteScript(&HSTRING::from(script), None) };
        }
    }

    /// The screens from left to right, and those above each other from the top.
    fn say_screens(&self) {
        let here = screen(unsafe { MonitorFromWindow(self.window, MONITOR_DEFAULTTONEAREST) });
        let (called, mut all) = (called(), screens());
        all.sort_by_key(|screen| (screen.left, screen.top));
        let all: Vec<_> = all
            .iter()
            .map(|screen| {
                let name = called.iter().find(|(key, _)| key.eq_ignore_ascii_case(&screen.name));
                serde_json::json!({
                    "key": screen.name,
                    // One that is built in doesn't say what it is called.
                    "name": name.map_or("Monitor", |(_, name)| name),
                    "width": screen.right - screen.left,
                    "height": screen.bottom - screen.top,
                    "here": here.as_ref() == Some(screen),
                })
            })
            .collect();
        self.tell("praetoriumscreens", &serde_json::Value::from(all).to_string());
    }

    /// To that screen, all of which it fills but the task bar.
    fn send(&self, key: &str) -> Result<()> {
        let to = monitors().into_iter().find_map(|monitor| Some((monitor, screen(monitor).filter(|screen| screen.name == key)?)));
        let Some((monitor, screen)) = to else { return Ok(()) };
        self.let_go();
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        unsafe { GetMonitorInfoW(monitor, &mut info).ok()? };
        let RECT { left, top, right, bottom } = info.rcWork;
        let place = Place { left, top, width: right - left, height: bottom - top, maximised: false, screen: Some(screen) };
        self.moving.set(Moving::Board);
        let gone = self.go(&place);
        self.moving.set(Moving::Still);
        self.remember();
        self.say_screens();
        gone
    }

    /// The page says that the finger was held still. From here on the page doesn't hear how it moves, since the window moves
    /// under it: only its place on the screen counts.
    fn hold(&self, edges: &str) -> Result<()> {
        let only = match self.fingers.borrow()[..] {
            [(id, at)] => Some((Some(id), at)),
            [] => self.kept.get().map(|at| (None, at)),
            _ => None,
        };
        // Lifted before the page's word came here.
        let (Some((by, at)), None) = (only, self.held.get()) else {
            self.tell("praetoriumlet", "[]");
            return Ok(());
        };
        let edges = ["left", "top", "right", "bottom"].map(|edge| edges.is_empty() || edges.contains(edge));
        let mut from = RECT::default();
        unsafe { GetWindowRect(self.window, &mut from)? };
        self.moving.set(Moving::Board);
        if unsafe { IsZoomed(self.window) }.as_bool() {
            // It stays under the finger as it is, and is an ordinary window from here on.
            from = self.info().rcWork;
            let _ = unsafe { ShowWindow(self.window, SW_SHOWNOACTIVATE) };
        }
        self.held.set(Some(Held { by, at, from, edges }));
        self.follow(at)
    }

    fn follow(&self, now: POINT) -> Result<()> {
        let Some(Held { at, from, edges, .. }) = self.held.get() else { return Ok(()) };
        let scale = unsafe { GetDpiForWindow(self.window) } as i32;
        let to = carried(from, edges, (now.x - at.x, now.y - at.y), (LEAST.0 * scale / 96, LEAST.1 * scale / 96));
        let (width, height) = (to.right - to.left, to.bottom - to.top);
        unsafe { SetWindowPos(self.window, None, to.left, to.top, width, height, SWP_NOZORDER | SWP_NOACTIVATE) }
    }

    fn let_go(&self) {
        if self.held.take().is_some() {
            self.moving.set(Moving::Still);
            self.remember();
            self.tell("praetoriumlet", "[]");
        }
    }

    /// Of a finger that the window doesn't hear of the page is told, since its bar lies where Windows keeps them.
    fn keep(&self, now: Option<POINT>) {
        let before = self.kept.replace(now);
        if self.held.get().is_some_and(|held| held.by.is_none()) {
            match now {
                Some(now) => drop(self.follow(now)),
                None => self.let_go(),
            }
        } else if before != now {
            let mut at = now.or(before).unwrap_or_default();
            let _ = unsafe { ScreenToClient(self.window, &mut at) };
            let kind = match (before, now) {
                (None, _) => "down",
                (_, None) => "up",
                _ => "move",
            };
            self.tell("praetoriumkept", &format!("['{kind}', {}, {}]", at.x, at.y));
        }
    }

    fn info(&self) -> MONITORINFO {
        info(unsafe { MonitorFromWindow(self.window, MONITOR_DEFAULTTONEAREST) })
    }

    /// Goes where it was left, also when its screen lies elsewhere now or has another size. While that screen is away nobody
    /// sees the window, so that it covers no other screen, unless somebody asked for it: then it goes to the corner of the
    /// nearest one, no larger than that. Its place stays remembered either way.
    fn stand(&self, asked: bool) -> Result<()> {
        *self.screens.borrow_mut() = screens();
        let place = self.place.borrow().clone();
        let there = place.as_ref().and_then(|place| place.on(&self.screens.borrow()));
        let away = place.is_some() && there.is_none();
        self.moving.set(Moving::Board);
        let stood = match there.or(place) {
            _ if away && !asked => {
                // The keyboard doesn't stay with a window that nobody sees, or it would be here again with the screen.
                self.typed();
                let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
                self.may.set(false);
                Ok(())
            }
            // Where it is while its screen is away, Windows and one's hand may have chosen.
            _ if away && unsafe { IsWindowVisible(self.window) }.as_bool() => Ok(()),
            Some(place) => self.go(&place),
            None => {
                let _ = unsafe { ShowWindow(self.window, SW_SHOWNOACTIVATE) };
                Ok(())
            }
        };
        let stood = if away && !asked { stood } else { stood.and_then(|()| self.come_back()) };
        self.moving.set(Moving::Still);
        // A place that somebody chose stays as it was chosen, or each change of the screens would leave its rounding in it.
        if self.place.borrow().as_ref().is_none_or(|place| place.screen.is_none()) {
            self.remember();
        }
        stood
    }

    fn go(&self, place: &Place) -> Result<()> {
        unsafe {
            if IsWindowVisible(self.window).as_bool() && self.stands().as_ref() == Some(place) {
                return Ok(());
            }
            let &Place { left, top, width, height, maximised, .. } = place;
            if IsZoomed(self.window).as_bool() || IsIconic(self.window).as_bool() {
                // Straight to its own screen. ShowWindow would show it first where Windows last had it.
                let at = RECT { left, top, right: left + width, bottom: top + height };
                let (x, y) = corner(&info(MonitorFromRect(&at, MONITOR_DEFAULTTONEAREST)));
                let all = WINDOWPLACEMENT {
                    length: size_of::<WINDOWPLACEMENT>() as u32,
                    showCmd: SW_SHOWNOACTIVATE.0 as u32,
                    rcNormalPosition: area_from(at, POINT { x, y }),
                    ..Default::default()
                };
                SetWindowPlacement(self.window, &all)?;
            }
            SetWindowPos(self.window, None, left, top, width, height, SWP_NOZORDER | SWP_NOACTIVATE)?;
            let _ = ShowWindow(self.window, if maximised { SW_SHOWMAXIMIZED } else { SW_SHOWNOACTIVATE });
        }
        Ok(())
    }

    fn come_back(&self) -> Result<()> {
        unsafe {
            if !MonitorFromWindow(self.window, MONITOR_DEFAULTTONULL).is_invalid() {
                return Ok(());
            }
            let (mut now, there) = (RECT::default(), self.info().rcWork);
            GetWindowRect(self.window, &mut now)?;
            let width = (now.right - now.left).min(there.right - there.left);
            let height = (now.bottom - now.top).min(there.bottom - there.top);
            SetWindowPos(self.window, None, there.left, there.top, width, height, SWP_NOZORDER | SWP_NOACTIVATE)
        }
    }

    /// Where it is now.
    fn stands(&self) -> Option<Place> {
        let mut at = RECT::default();
        let maximised = unsafe { IsZoomed(self.window) }.as_bool();
        unsafe {
            if IsIconic(self.window).as_bool() {
                return None;
            }
            if maximised {
                let mut all = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                GetWindowPlacement(self.window, &mut all).ok()?;
                let (x, y) = corner(&self.info());
                at = area_from(all.rcNormalPosition, POINT { x: -x, y: -y });
            } else {
                GetWindowRect(self.window, &mut at).ok()?;
            }
        }
        let on = unsafe { MonitorFromWindow(self.window, MONITOR_DEFAULTTONULL) };
        let RECT { left, top, right, bottom } = at;
        Some(Place { left, top, width: right - left, height: bottom - top, maximised, screen: screen(on) }.at_home())
    }

    /// Windows' own keys, such as Win+Shift+Left, move a window without a word of who did it. They are for the window in
    /// front, and the Windows key is still down then.
    fn by_keys(&self) -> bool {
        unsafe { GetActiveWindow() == self.window && [VK_LWIN, VK_RWIN].iter().any(|key| GetKeyState(key.0 as i32) < 0) }
    }

    /// Only after the user's own hand has moved the window.
    fn remember(&self) {
        if !unsafe { IsWindowVisible(self.window) }.as_bool() || self.view.get().is_none() {
            return;
        }
        let Some(place) = self.stands() else { return };
        let now = screens();
        let known = self.place.borrow().as_ref().and_then(|place| place.on(&now));
        // When the screens change, Windows moves windows before it says so. That is no place somebody chose.
        if known.as_ref() != Some(&place) && *self.screens.borrow() == now {
            let _ = std::fs::write(&self.file, serde_json::to_vec(&place).unwrap());
            *self.place.borrow_mut() = Some(place);
        }
    }

    /// The window hears of a finger. When that one has hold of the window, the page hears only that it is lifted.
    fn touched(&self, message: u32, touch: &POINTER_TOUCH_INFO, device: RECT, display: RECT) -> Result<()> {
        let (id, at) = (touch.pointerInfo.pointerId, touch.pointerInfo.ptPixelLocation);
        let gone = message == WM_POINTERUP || message == WM_POINTERLEAVE;
        {
            let mut fingers = self.fingers.borrow_mut();
            fingers.retain(|finger| finger.0 != id || !gone && message != WM_POINTERDOWN);
            if message == WM_POINTERDOWN {
                fingers.push((id, at));
            } else if let Some(finger) = fingers.iter_mut().find(|finger| finger.0 == id) {
                finger.1 = at;
            }
        }
        if self.held.get().is_some_and(|held| held.by == Some(id)) {
            let _ = self.follow(at);
            if !gone {
                return Ok(());
            }
            self.let_go();
        }
        self.finger(message, touch, device, display)
    }

    /// Hands a touch on to the page. Windows' own treatment, which is not asked, would move the pointer.
    fn finger(&self, message: u32, touch: &POINTER_TOUCH_INFO, device: RECT, display: RECT) -> Result<()> {
        let Some(view) = self.view.get() else { return Ok(()) };
        let it = &touch.pointerInfo;
        let mut corner = POINT::default();
        unsafe {
            let _ = ClientToScreen(self.window, &mut corner);
            let info = view.environment.CreateCoreWebView2PointerInfo()?;
            info.SetPointerKind(it.pointerType.0 as u32)?;
            info.SetPointerId(it.pointerId)?;
            info.SetFrameId(it.frameId)?;
            info.SetPointerFlags(it.pointerFlags.0)?;
            info.SetPointerDeviceRect(device)?;
            info.SetDisplayRect(display)?;
            info.SetPixelLocation(from(it.ptPixelLocation, corner))?;
            info.SetPixelLocationRaw(from(it.ptPixelLocationRaw, corner))?;
            let exact = exactly(corner, device, display);
            info.SetHimetricLocation(from(it.ptHimetricLocation, exact))?;
            info.SetHimetricLocationRaw(from(it.ptHimetricLocationRaw, exact))?;
            info.SetTime(it.dwTime)?;
            info.SetHistoryCount(it.historyCount)?;
            info.SetInputData(it.InputData)?;
            info.SetKeyStates(it.dwKeyStates)?;
            info.SetPerformanceCount(it.PerformanceCount)?;
            info.SetButtonChangeKind(it.ButtonChangeType.0)?;
            info.SetTouchFlags(touch.touchFlags)?;
            info.SetTouchMask(touch.touchMask)?;
            info.SetTouchContact(area_from(touch.rcContact, corner))?;
            info.SetTouchContactRaw(area_from(touch.rcContactRaw, corner))?;
            info.SetTouchOrientation(touch.orientation)?;
            info.SetTouchPressure(touch.pressure)?;
            // The kinds have the numbers of the window's messages.
            view.composition.SendPointerInput(COREWEBVIEW2_POINTER_EVENT_KIND(message as i32), &info)
        }
    }

    fn mouse(&self, message: u32, w: WPARAM, l: LPARAM) -> Result<()> {
        let Some(view) = self.view.get() else { return Ok(()) };
        let mut at = point(l);
        // The upper half says which button, or how far the wheel went.
        let more = match message {
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                let _ = unsafe { ScreenToClient(self.window, &mut at) };
                (w.0 >> 16) as i16 as i32 as u32
            }
            WM_XBUTTONDOWN | WM_XBUTTONUP | WM_XBUTTONDBLCLK => (w.0 >> 16) as u16 as u32,
            _ => 0,
        };
        let keys = COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS(w.0 as u16 as i32);
        unsafe { view.composition.SendMouseInput(COREWEBVIEW2_MOUSE_EVENT_KIND(message as i32), keys, more, at) }
    }

    fn edge(&self, at: POINT) -> Option<(u32, PCWSTR)> {
        let mut area = RECT::default();
        unsafe {
            if IsZoomed(self.window).as_bool() || GetClientRect(self.window, &mut area).is_err() {
                return None;
            }
            edge(at, area, EDGE * GetDpiForWindow(self.window) as i32 / 96)
        }
    }

    /// None leaves the message to Windows.
    fn told(&self, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        const DONE: Option<LRESULT> = Some(LRESULT(0));
        unsafe {
            match message {
                WM_POINTERENTER | WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP | WM_POINTERLEAVE => {
                    let id = w.0 as u16 as u32;
                    let mut kind = POINTER_INPUT_TYPE::default();
                    if GetPointerType(id, &mut kind).is_err() || kind != PT_TOUCH {
                        return None;
                    }
                    self.panels.given();
                    let mut touch = POINTER_TOUCH_INFO::default();
                    let (mut device, mut display) = Default::default();
                    if GetPointerTouchInfo(id, &mut touch).is_ok() {
                        let _ = GetPointerDeviceRects(touch.pointerInfo.sourceDevice, &mut device, &mut display);
                        let _ = self.touched(message, &touch, device, display);
                    }
                    DONE
                }
                WM_POINTERCAPTURECHANGED => {
                    // Windows took this finger away, and nothing more is heard of it.
                    let id = w.0 as u16 as u32;
                    self.fingers.borrow_mut().retain(|finger| finger.0 != id);
                    if self.held.get().is_some_and(|held| held.by == Some(id)) {
                        self.let_go();
                    }
                    DONE
                }
                WM_INPUT => {
                    if self.panels.drawn(self.window, l) {
                        self.tell("praetoriumbar", "[]");
                    }
                    self.keep(self.panels.kept());
                    // Windows takes the report back.
                    None
                }
                WM_POINTERACTIVATE => Some(LRESULT(PA_NOACTIVATE as isize)),
                WM_MOUSEACTIVATE => Some(LRESULT(MA_NOACTIVATE as isize)),
                WM_MOUSEMOVE => {
                    if !self.inside.replace(true) {
                        let size = size_of::<TRACKMOUSEEVENT>() as u32;
                        let mut leave =
                            TRACKMOUSEEVENT { cbSize: size, dwFlags: TME_LEAVE, hwndTrack: self.window, dwHoverTime: 0 };
                        let _ = TrackMouseEvent(&mut leave);
                    }
                    let _ = self.mouse(message, w, l);
                    DONE
                }
                WM_MOUSELEAVE => {
                    self.inside.set(false);
                    let _ = self.mouse(message, WPARAM(0), LPARAM(0));
                    DONE
                }
                WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN => {
                    // As with any window, a click of the mouse brings it to the front.
                    self.before.take();
                    self.may.set(true);
                    let _ = SetForegroundWindow(self.window);
                    if message == WM_LBUTTONDOWN
                        && let Some((edge, _)) = self.edge(point(l))
                    {
                        SendMessageW(self.window, WM_SYSCOMMAND, Some(WPARAM((SC_SIZE | edge) as usize)), Some(l));
                        return DONE;
                    }
                    SetCapture(self.window);
                    let _ = self.mouse(message, w, l);
                    DONE
                }
                WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP | WM_XBUTTONUP => {
                    // MK_LBUTTON to MK_XBUTTON2: no button is down any more.
                    if w.0 & 0x73 == 0 {
                        let _ = ReleaseCapture();
                    }
                    let _ = self.mouse(message, w, l);
                    DONE
                }
                WM_LBUTTONDBLCLK | WM_RBUTTONDBLCLK | WM_MBUTTONDBLCLK | WM_XBUTTONDBLCLK | WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                    let _ = self.mouse(message, w, l);
                    DONE
                }
                WM_SETCURSOR if l.0 as u16 as u32 == HTCLIENT => {
                    let mut at = POINT::default();
                    let _ = GetCursorPos(&mut at);
                    let _ = ScreenToClient(self.window, &mut at);
                    let mut cursor = HCURSOR::default();
                    match (self.edge(at), self.view.get()) {
                        (Some((_, shape)), _) => cursor = LoadCursorW(None, shape).ok()?,
                        (None, Some(view)) => view.composition.Cursor(&mut cursor).ok()?,
                        _ => return None,
                    }
                    SetCursor(Some(cursor));
                    Some(LRESULT(1))
                }
                WM_SETFOCUS => {
                    if let Some(view) = self.view.get() {
                        let _ = view.controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                    }
                    DONE
                }
                WM_ACTIVATE => {
                    self.may.set(w.0 as u16 != 0);
                    if w.0 as u16 == 0 {
                        self.before.take();
                    }
                    None
                }
                // No frame. A maximised window is larger than its screen by the frame that it doesn't have here. The screen is
                // the one it goes to: Windows asks before the window is there.
                WM_NCCALCSIZE if w.0 != 0 => {
                    if IsZoomed(self.window).as_bool() {
                        let area = &mut (*(l.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0];
                        *area = info(MonitorFromRect(area, MONITOR_DEFAULTTONEAREST)).rcWork;
                    }
                    DONE
                }
                WM_NCACTIVATE => Some(DefWindowProcW(self.window, message, w, LPARAM(-1))),
                // A remembered place, the work area and a finger already give the size in pixels.
                WM_DPICHANGED if self.moving.get() == Moving::Board => DONE,
                // Its screen has another scale now, and it covers as much of that as before.
                WM_DPICHANGED
                    if self.moving.get() == Moving::Still
                        && self.stands().is_some_and(|now| {
                            let name = |place: &Place| place.screen.as_ref().map(|screen| screen.name.clone());
                            name(&now).is_some() && self.place.borrow().as_ref().and_then(name) == name(&now)
                        }) =>
                {
                    DONE
                }
                WM_DPICHANGED => {
                    let RECT { left, top, right, bottom } = *(l.0 as *const RECT);
                    let _ = SetWindowPos(self.window, None, left, top, right - left, bottom - top, SWP_NOZORDER | SWP_NOACTIVATE);
                    DONE
                }
                // The window's menu, and the mouse at its edge or its bar.
                WM_SYSCOMMAND if [SC_MAXIMIZE, SC_RESTORE, SC_MOVE, SC_SIZE].contains(&(w.0 as u32 & 0xFFF0)) => {
                    self.moving.set(Moving::Windows);
                    let done = DefWindowProcW(self.window, message, w, l);
                    self.moving.set(Moving::Still);
                    self.remember();
                    Some(done)
                }
                WM_ENTERSIZEMOVE => {
                    self.moving.set(Moving::Windows);
                    None
                }
                WM_EXITSIZEMOVE => {
                    self.moving.set(Moving::Still);
                    self.remember();
                    self.tell("praetoriumlet", "[]");
                    None
                }
                WM_WINDOWPOSCHANGED => {
                    // Windows says that it shows or hides a window before it does. Only here is that so.
                    let _ = self.fit();
                    if let Some(view) = self.view.get() {
                        let _ = view.controller.NotifyParentWindowPositionChanged();
                    }
                    // It may only have come over or under another one.
                    let still = SWP_NOMOVE | SWP_NOSIZE;
                    if self.moving.get() == Moving::Still && (*(l.0 as *const WINDOWPOS)).flags & still != still {
                        if self.by_keys() {
                            self.remember();
                        } else {
                            // Not from here, since whoever moves it may not be done.
                            let _ = PostMessageW(Some(self.window), CARRIED, WPARAM(0), LPARAM(0));
                        }
                    }
                    None
                }
                CARRIED => {
                    let now = screens();
                    let home = self.place.borrow().as_ref().is_some_and(|place| place.on(&now).is_some());
                    // Opened while its screen is away, it has no home to go to.
                    if self.moving.get() == Moving::Still
                        && IsWindowVisible(self.window).as_bool()
                        && (home || *self.screens.borrow() != now)
                    {
                        let _ = self.stand(false);
                    }
                    DONE
                }
                WM_DISPLAYCHANGE => {
                    self.let_go();
                    let _ = self.stand(false);
                    self.say_screens();
                    DONE
                }
                // A monitor gets its name as a device, and of devices Windows tells with this message only.
                WM_DEVICECHANGE => {
                    if *self.screens.borrow() != screens() {
                        let _ = self.stand(false);
                        self.say_screens();
                    }
                    None
                }
                AGAIN => {
                    if IsIconic(self.window).as_bool() {
                        let _ = ShowWindow(self.window, SW_SHOWNOACTIVATE);
                    }
                    let _ = self.stand(true);
                    let _ = SetWindowPos(self.window, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                    DONE
                }
                WM_DESTROY => {
                    if let Some(view) = self.view.get() {
                        let _ = view.controller.Close();
                    }
                    PostQuitMessage(0);
                    DONE
                }
                _ => None,
            }
        }
    }
}

unsafe extern "system" fn told(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // The board is let go only after the last message.
    let board = unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const Board).as_ref() };
    board.and_then(|board| board.told(message, w, l)).unwrap_or_else(|| unsafe { DefWindowProcW(window, message, w, l) })
}

/// The window comes to the front only when the mouse is used in it or a tapped field asks for the keyboard. Neither opening it
/// does that nor a touch, after which the browser gives the keyboard to a window of its own inside ours.
unsafe extern "system" fn may_front(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == HCBT_SETFOCUS as i32 || code == HCBT_ACTIVATE as i32 {
        unsafe {
            let root = GetAncestor(HWND(w.0 as *mut _), GA_ROOT);
            let ours = GetWindowLongPtrW(root, GWLP_WNDPROC) == told as *const () as isize;
            if ours
                && let Some(board) = (GetWindowLongPtrW(root, GWLP_USERDATA) as *const Board).as_ref()
                && !board.may.get()
                && GetForegroundWindow() != root
            {
                return LRESULT(1);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, w, l) }
}

fn point(l: LPARAM) -> POINT {
    POINT { x: l.0 as i16 as i32, y: (l.0 >> 16) as i16 as i32 }
}

fn from(at: POINT, corner: POINT) -> POINT {
    POINT { x: at.x - corner.x, y: at.y - corner.y }
}

fn area_from(area: RECT, corner: POINT) -> RECT {
    RECT { left: area.left - corner.x, top: area.top - corner.y, right: area.right - corner.x, bottom: area.bottom - corner.y }
}

/// The window's corner as the touch screen measures, in hundredths of a millimetre.
fn exactly(corner: POINT, device: RECT, display: RECT) -> POINT {
    let part = |at: i32, (start, end): (i32, i32), whole: i32| {
        if end == start { 0 } else { ((at - start) as i64 * whole as i64 / (end - start) as i64) as i32 }
    };
    POINT {
        x: part(corner.x, (display.left, display.right), device.right - device.left),
        y: part(corner.y, (display.top, display.bottom), device.bottom - device.top),
    }
}

/// The window after a finger went so far, with the edges that go along. It gets no smaller than the least.
fn carried(from: RECT, edges: [bool; 4], (dx, dy): (i32, i32), least: (i32, i32)) -> RECT {
    let along = |(start, end): (i32, i32), (first, last): (bool, bool), by: i32, least: i32| match (first, last) {
        (true, true) => (start + by, end + by),
        (true, false) => ((start + by).min(end - least), end),
        (false, true) => (start, (end + by).max(start + least)),
        _ => (start, end),
    };
    let [left, top, right, bottom] = edges;
    let (x, y) =
        (along((from.left, from.right), (left, right), dx, least.0), along((from.top, from.bottom), (top, bottom), dy, least.1));
    RECT { left: x.0, top: y.0, right: x.1, bottom: y.1 }
}

/// Which edge a place is at, as Windows counts them when it changes a window's size, and the pointer for it.
fn edge(at: POINT, area: RECT, near: i32) -> Option<(u32, PCWSTR)> {
    let side = |at: i32, end: i32| if at < near { 1 } else { 2 * (at >= end - near) as u32 };
    let edge = side(at.x, area.right) + 3 * side(at.y, area.bottom);
    let shape = match edge {
        0 => return None,
        1 | 2 => IDC_SIZEWE,
        3 | 6 => IDC_SIZENS,
        4 | 8 => IDC_SIZENWSE,
        _ => IDC_SIZENESW,
    };
    Some((edge, shape))
}

/// Nothing of the browser shows round the page or over it, and nobody makes the page larger by mistake.
fn only_the_page(settings: &ICoreWebView2Settings6) -> Result<()> {
    unsafe {
        // The address a link leads to, in the corner.
        settings.SetIsStatusBarEnabled(false)?;
        settings.SetIsPinchZoomEnabled(false)?;
        settings.SetIsZoomControlEnabled(false)?;
        settings.SetIsBuiltInErrorPageEnabled(false)?;
        // A menu would be a window of the browser's, where a finger takes the pointer along again.
        settings.SetAreDefaultContextMenusEnabled(false)?;
        // Finding, printing and the like, each with a window. Copying and pasting stay.
        settings.SetAreBrowserAcceleratorKeysEnabled(false)?;
        settings.SetIsPasswordAutosaveEnabled(false)?;
        settings.SetIsGeneralAutofillEnabled(false)?;
        // A board is swiped, and going back by it would lead away from it.
        settings.SetIsSwipeNavigationEnabled(false)
    }
}

/// In place of the browser's own page while nobody answers at the address.
fn waits(url: &str) -> String {
    let url = serde_json::to_string(url).unwrap().replace('<', "\\u003c");
    format!(
        "<!doctype html><title>Praetorium</title><style>:root{{color-scheme:light dark}}\
         body{{margin:0;height:100vh;display:grid;place-items:center;\
         background:light-dark(#efece5,#0b0b0c);color:light-dark(#55514a,#a5a29c);font:20px system-ui}}</style><p>Waiting for Praetorium</p>\
         <script>setTimeout(() => location.replace({url}), 3000)</script>"
    )
}

/// Scheme, name and port of an address.
fn origin(url: &str) -> &str {
    let start = url.find("://").map_or(0, |at| at + 3);
    &url[..url[start..].find(['/', '?', '#']).map_or(url.len(), |at| start + at)]
}

/// In the browser one uses. An agent may have written any address, and for some Windows would start a program.
fn outside(url: &str) {
    if ["http://", "https://", "mailto:"].iter().any(|kind| url.starts_with(kind)) {
        crate::run::browse(url);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::io::{Read, Write};
    use std::time::{Duration, Instant};
    use windows::Win32::System::StationsAndDesktops::{CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS};
    use windows::Win32::System::Threading::*;

    #[test]
    fn an_edge_is_near_the_end_and_a_corner_is_two() {
        let area = RECT { left: 0, top: 0, right: 100, bottom: 50 };
        let at = |x, y| edge(POINT { x, y }, area, 5).map(|(edge, _)| edge);
        assert_eq!([at(50, 25), at(5, 5), at(94, 44)], [None; 3]);
        assert_eq!([at(4, 25), at(95, 25), at(50, 4), at(50, 45)], [1, 2, 3, 6].map(Some));
        assert_eq!([at(0, 0), at(99, 0), at(0, 49), at(99, 49)], [4, 5, 7, 8].map(Some));
    }

    #[test]
    fn a_place_on_the_touch_screen_is_measured_from_the_window() {
        let device = RECT { left: 0, top: 0, right: 34000, bottom: 9600 };
        let display = RECT { left: -2560, top: 0, right: 0, bottom: 720 };
        assert_eq!(exactly(POINT { x: -1280, y: 360 }, device, display), POINT { x: 17000, y: 4800 });
        assert_eq!(exactly(POINT { x: 5, y: 5 }, RECT::default(), RECT::default()), POINT::default());
    }

    #[test]
    fn a_place_goes_with_its_screen() {
        let screen = |name: &str, left, top, right, bottom| Screen { name: name.into(), left, top, right, bottom };
        let place = |left, top, width, height, screen| Place { left, top, width, height, maximised: false, screen };
        let then = screen("b", -2560, 0, 0, 720);
        let whole = place(-2560, 0, 2560, 720, Some(then.clone()));
        let part = place(-2460, 107, 1280, 360, Some(then.clone()));
        let (main, moved) = (screen("a", 0, 0, 3840, 2160), screen("b", -2560, -111, 0, 609));
        let both = [main.clone(), moved.clone()];
        assert_eq!(whole.on(&[main.clone(), then.clone()]).as_ref(), Some(&whole));
        assert_eq!(whole.on(&both), Some(place(-2560, -111, 2560, 720, Some(moved.clone()))));
        assert_eq!(part.on(&both), Some(place(-2460, -4, 1280, 360, Some(moved))));
        for now in [screen("b", 3840, 100, 4560, 2660), screen("b", -1920, 0, 0, 540)] {
            let fills = place(now.left, now.top, now.right - now.left, now.bottom - now.top, Some(now.clone()));
            assert_eq!(whole.on(&[main.clone(), now]), Some(fills), "it doesn't fill its screen again");
        }
        assert_eq!(whole.on(std::slice::from_ref(&main)), None);
        // Windows left the place it had before on another screen.
        let lost = Place { maximised: true, ..place(0, 0, 3840, 2160, Some(then.clone())) };
        assert_eq!(lost.at_home(), Place { maximised: true, ..whole.clone() });
        assert_eq!(part.clone().at_home(), part);
        // A file from before says no screen.
        let older = place(1, 2, 3, 4, None);
        assert_eq!(older.on(&[main]).as_ref(), Some(&older));
    }

    #[test]
    fn a_finger_carries_the_window_or_its_edges() {
        let from = RECT { left: -2560, top: 0, right: 0, bottom: 720 };
        let to = |edges: [u8; 4], by| {
            let RECT { left, top, right, bottom } = carried(from, edges.map(|edge| edge == 1), by, (320, 160));
            [left, top, right, bottom]
        };
        assert_eq!(to([1, 1, 1, 1], (30, -7)), [-2530, -7, 30, 713]);
        assert_eq!(to([1, 0, 0, 0], (30, -7)), [-2530, 0, 0, 720]);
        assert_eq!(to([0, 0, 1, 1], (-30, -7)), [-2560, 0, -30, 713]);
        assert_eq!(to([1, 1, 0, 0], (5000, 5000)), [-320, 560, 0, 720], "the other edges stay");
        assert_eq!(to([0, 0, 1, 1], (-5000, -5000)), [-2560, 0, -2240, 160]);
    }

    #[test]
    fn an_origin_ends_before_the_path() {
        assert_eq!(origin("http://127.0.0.1:8790/?app=1#/board/ab"), "http://127.0.0.1:8790");
        assert_eq!(origin("https://a.example?x=http://b"), "https://a.example");
        assert_ne!(origin("http://127.0.0.1:87901/"), origin("http://127.0.0.1:8790/"));
        assert_eq!(origin("about:blank"), "about:blank");
    }

    /// A desktop of its own, which nobody sees. What runs there takes neither the user's pointer nor their keyboard.
    #[test]
    fn a_finger_and_the_mouse_reach_the_page() {
        let name = HSTRING::from(format!("praetorium-test-{}", std::process::id()));
        let program = std::env::current_exe().unwrap();
        let mut line: Vec<u16> = HSTRING::from(format!(
            "\"{}\" --exact webview::tests::on_the_other_desktop --ignored --nocapture",
            program.display()
        ))
        .to_vec();
        line.push(0);
        let mut code = 1;
        unsafe {
            let desktop = CreateDesktopW(&name, None, None, DESKTOP_CONTROL_FLAGS(0), GENERIC_ALL.0, None).unwrap();
            let start = STARTUPINFOW {
                cb: size_of::<STARTUPINFOW>() as u32,
                lpDesktop: PWSTR(name.as_ptr().cast_mut()),
                ..Default::default()
            };
            let mut child = PROCESS_INFORMATION::default();
            let line = Some(PWSTR(line.as_mut_ptr()));
            // An inherited pipe from a concurrent PowerShell query would keep its reader waiting until this child exits.
            CreateProcessW(None, line, None, None, false, PROCESS_CREATION_FLAGS(0), None, None, &start, &mut child).unwrap();
            assert_eq!(WaitForSingleObject(child.hProcess, 60_000), WAIT_OBJECT_0, "it doesn't end");
            GetExitCodeProcess(child.hProcess, &mut code).unwrap();
            CloseHandle(child.hThread).unwrap();
            CloseHandle(child.hProcess).unwrap();
            CloseDesktop(desktop).unwrap();
        }
        assert_eq!(code, 0, "see above");
    }

    const TOLD: &str = r#"<!doctype html><title>x</title><style>body{margin:0;height:5000px}#f{position:fixed;left:300px;top:0;width:100px}
        #a{position:fixed;left:300px;top:100px;width:100px;height:40px;background:red}</style><input id=f><a id=a href="/x">drag me</a>
        <button style="position:fixed;left:300px;top:150px;width:100px;height:40px" onclick="praetoriumClose()">Close</button>
        <script>
        const say = (...words) => fetch('/', { method: 'POST', body: words.join(' ') })
        for (const kind of ['pointerdown', 'pointerup', 'pointercancel', 'click', 'contextmenu'])
          addEventListener(kind, (e) => { say(kind, e.pointerType, Math.round(e.clientX), Math.round(e.clientY)); e.target === a && e.preventDefault() })
        addEventListener('wheel', (e) => say('wheel', e.deltaY))
        addEventListener('scroll', () => say('scroll', scrollY > 50 ? 'far' : 'near'))
        addEventListener('focusin', () => say('focus'))
        requestAnimationFrame(() => requestAnimationFrame(() => say('here', typeof praetoriumClose)))
        </script>"#;

    /// Serves the page above, and hands on what it tells.
    fn page(port: u16) -> (u16, mpsc::Receiver<String>) {
        let door = std::net::TcpListener::bind(("127.0.0.1", port)).unwrap();
        let port = door.local_addr().unwrap().port();
        let (tell, told) = mpsc::channel();
        std::thread::spawn(move || {
            for mut guest in door.incoming().flatten() {
                let tell = tell.clone();
                std::thread::spawn(move || {
                    let mut asked = vec![];
                    let mut part = [0; 4096];
                    while let Ok(n) = guest.read(&mut part) {
                        asked.extend(&part[..n]);
                        let text = String::from_utf8_lossy(&asked);
                        let Some((head, body)) = text.split_once("\r\n\r\n") else {
                            if n == 0 {
                                return;
                            }
                            continue;
                        };
                        let length = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ")?.parse().ok());
                        if n > 0 && body.len() < length.unwrap_or(0) {
                            continue;
                        }
                        let post = head.starts_with("POST");
                        if post {
                            let _ = tell.send(body.to_owned());
                        }
                        let page = if post { "" } else { TOLD };
                        let answer = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\nContent-Length: ";
                        let _ = write!(guest, "{answer}{}\r\n\r\n{page}", page.len());
                        return;
                    }
                });
            }
        });
        (port, told)
    }

    struct Hand {
        board: Box<Board>,
        told: mpsc::Receiver<String>,
        heard: RefCell<Vec<String>>,
        frame: Cell<u32>,
    }

    impl Hand {
        fn pump(&self) {
            let mut message = MSG::default();
            unsafe {
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }

        fn hears(&self, what: &str) {
            let since = Instant::now();
            // What the page tells may come in another order.
            let mut heard = self.heard.borrow_mut();
            loop {
                heard.extend(self.told.try_iter());
                if let Some(at) = heard.iter().position(|told| told == what) {
                    heard.remove(at);
                    return;
                }
                assert!(since.elapsed() < Duration::from_secs(10), "not {what}, but {heard:?}");
                self.pump();
            }
        }

        /// Windows moves and sizes the window synchronously. The page draws at the new scale later.
        fn laid_out(&self) {
            let mut area = RECT::default();
            let dpi = unsafe {
                GetClientRect(self.board.window, &mut area).unwrap();
                GetDpiForWindow(self.board.window)
            };
            let ready = format!(
                "devicePixelRatio === {dpi}/96 && innerWidth === Math.ceil({}/devicePixelRatio) && innerHeight === Math.ceil({}/devicePixelRatio)",
                area.right, area.bottom
            );
            while self.ask(&ready) != "true" {}
        }

        /// Locations on the page are in CSS pixels. Windows delivers physical pixels.
        fn pixels(&self, x: i32, y: i32) -> POINT {
            let dpi = unsafe { GetDpiForWindow(self.board.window) };
            let pixel = |n: i32| (n as f64 * dpi as f64 / 96.).round() as i32;
            POINT { x: pixel(x), y: pixel(y) }
        }

        fn touch(&self, message: u32, finger: u32, x: i32, y: i32) {
            let mut at = self.pixels(x, y);
            assert!(unsafe { ClientToScreen(self.board.window, &mut at) }.as_bool());
            self.touch_glass(message, finger, at);
        }

        /// A finger at a place on the screen, wherever the window is by then.
        fn touch_glass(&self, message: u32, finger: u32, at: POINT) {
            self.frame.update(|n| n + 1);
            let on = POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT | POINTER_FLAG_CONFIDENCE;
            let flags = match message {
                WM_POINTERDOWN => on | POINTER_FLAG_DOWN | POINTER_FLAG_NEW,
                WM_POINTERUP => POINTER_FLAG_UP | POINTER_FLAG_CONFIDENCE,
                _ => on | POINTER_FLAG_UPDATE,
            };
            let flags = if finger == 1 { flags | POINTER_FLAG_PRIMARY } else { flags };
            let area = RECT { left: at.x - 5, top: at.y - 5, right: at.x + 5, bottom: at.y + 5 };
            let touch = POINTER_TOUCH_INFO {
                pointerInfo: POINTER_INFO {
                    pointerType: PT_TOUCH,
                    pointerId: finger,
                    frameId: self.frame.get(),
                    pointerFlags: flags,
                    ptPixelLocation: at,
                    ptPixelLocationRaw: at,
                    ptHimetricLocation: at,
                    ptHimetricLocationRaw: at,
                    dwTime: unsafe { windows::Win32::System::SystemInformation::GetTickCount() },
                    historyCount: 1,
                    ..Default::default()
                },
                touchMask: 7,
                rcContact: area,
                rcContactRaw: area,
                orientation: 90,
                pressure: 512,
                ..Default::default()
            };
            let screen = RECT { left: 0, top: 0, right: 10000, bottom: 10000 };
            self.board.touched(message, &touch, screen, screen).unwrap();
        }

        /// What a line of script gives in the page.
        fn ask(&self, script: &str) -> String {
            let (tell, told) = mpsc::channel();
            let done = ExecuteScriptCompletedHandler::create(Box::new(move |_, answer| {
                let _ = tell.send(answer);
                Ok(())
            }));
            unsafe { self.board.view.get().unwrap().page.ExecuteScript(&HSTRING::from(script), &done).unwrap() };
            loop {
                self.pump();
                if let Ok(answer) = told.try_recv() {
                    return answer;
                }
            }
        }

        fn wait(&self, time: u64) {
            let since = Instant::now();
            while since.elapsed() < Duration::from_millis(time) {
                self.pump();
            }
        }

        /// Lets another thread do something with the keys and the mouse, since a menu and a move hold this one up. What it sends
        /// goes to whatever has the keyboard here, as Windows does it.
        fn meanwhile(&self, does: impl FnOnce(&dyn Fn(u32, u16, isize), &dyn Fn() -> u32) + Send) {
            let (me, window) = (unsafe { GetCurrentThreadId() }, self.board.window.0 as usize);
            let about = move || {
                let mut about = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
                unsafe { GetGUIThreadInfo(me, &mut about).unwrap() };
                about
            };
            std::thread::scope(|threads| {
                let other = threads.spawn(move || {
                    let key = |message, key: u16, l: isize| {
                        unsafe { PostMessageW(Some(about().hwndFocus), message, WPARAM(key as usize), LPARAM(l)).unwrap() };
                    };
                    does(&key, &|| about().flags.0);
                    // Whatever still holds the window up ends.
                    unsafe { PostMessageW(Some(HWND(window as *mut _)), WM_CANCELMODE, WPARAM(0), LPARAM(0)).unwrap() };
                });
                while !other.is_finished() {
                    self.pump();
                }
                other.join().unwrap();
            });
            self.wait(100);
        }

        /// What another program does with the window, or Windows itself, while this thread hears of it.
        fn outside(&self, does: impl FnOnce(HWND) + Send) {
            let window = self.board.window.0 as usize;
            std::thread::scope(|threads| {
                let other = threads.spawn(move || does(HWND(window as *mut _)));
                while !other.is_finished() {
                    self.pump();
                }
                other.join().unwrap();
            });
            self.pump();
        }

        /// As Windows tells it when somebody drags the window there.
        fn drag(&self, left: i32, top: i32, width: i32, height: i32) {
            self.tell(WM_ENTERSIZEMOVE, 0, 0, 0);
            // Coming from another scale, it gets another size on the way.
            for _ in 0..2 {
                unsafe { MoveWindow(self.board.window, left, top, width, height, true).unwrap() };
            }
            self.tell(WM_EXITSIZEMOVE, 0, 0, 0);
        }

        /// The browser's own windows that are shown, which lie where it believes the page to be. None when it has no window on
        /// this desktop. For a program with administrator rights, as on GitHub's machines, WebView2 has Explorer start the
        /// browser. Then it is on Explorer's desktop, and from there it doesn't know where our window is.
        fn browsers(&self) -> Option<Vec<RECT>> {
            let (mut browser, mut here) = (0, false);
            let (mut all, mut last) = (vec![], None);
            unsafe {
                self.board.view.get().unwrap().page.BrowserProcessId(&mut browser).unwrap();
                while let Ok(next) = FindWindowExW(None, last, None, None) {
                    let (mut process, mut at) = (0, RECT::default());
                    GetWindowThreadProcessId(next, Some(&mut process));
                    if process == browser {
                        here = true;
                        if IsWindowVisible(next).as_bool() && GetWindowRect(next, &mut at).is_ok() && at.right > at.left {
                            all.push(at);
                        }
                    }
                    last = Some(next);
                }
            }
            here.then_some(all)
        }

        /// The page is shown there, or nowhere.
        fn page_is(&self, at: Option<RECT>, what: &str) {
            let since = Instant::now();
            let size = at.map(|at| (at.right - at.left, at.bottom - at.top));
            loop {
                let (mut shown, mut area) = (BOOL::default(), RECT::default());
                unsafe {
                    let controller = &self.board.view.get().unwrap().controller;
                    controller.IsVisible(&mut shown).unwrap();
                    controller.Bounds(&mut area).unwrap();
                }
                let told = shown.as_bool().then_some((area.right, area.bottom));
                // Hidden after it was minimised, it still says that it is visible.
                let says = self.ask("document.visibilityState");
                let windows = self.browsers();
                if told == size
                    && (at.is_none() || says == "\"visible\"")
                    && windows.as_ref().is_none_or(|all| all.iter().eq(&at))
                {
                    return;
                }
                let late = since.elapsed() > Duration::from_secs(10);
                assert!(!late, "{what}: the page is at {told:?}, {says}, its windows at {windows:?}, not {at:?}");
            }
        }

        fn tell(&self, message: u32, w: usize, x: i32, y: i32) {
            let l = LPARAM(((y as isize) << 16) | (x as isize & 0xFFFF));
            unsafe { SendMessageW(self.board.window, message, Some(WPARAM(w)), Some(l)) };
        }
    }

    /// Counts how often the browser sets the pointer. On a desktop that nobody sees Windows would not let it, so the function
    /// is replaced within that one process, which this test started, by one that counts and keeps the last place.
    struct PointerSet {
        browser: HANDLE,
        room: *mut std::ffi::c_void,
    }

    impl PointerSet {
        fn watch(page: &ICoreWebView2) -> Self {
            use windows::Win32::System::Diagnostics::Debug::WriteProcessMemory;
            use windows::Win32::System::LibraryLoader::GetProcAddress;
            use windows::Win32::System::Memory::*;
            unsafe {
                let mut id = 0;
                page.BrowserProcessId(&mut id).unwrap();
                let rights = PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE;
                let browser = OpenProcess(rights, false, id).unwrap();
                let room = VirtualAllocEx(browser, None, 16, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
                assert!(!room.is_null());
                // The system's libraries lie at the same place in every process.
                let set = GetProcAddress(GetModuleHandleW(w!("user32")).unwrap(), windows::core::s!("SetCursorPos")).unwrap();
                // mov rax, room; lock inc qword [rax]; mov [rax+8], ecx; mov [rax+12], edx; mov eax, 1; ret
                let mut code = vec![0x48, 0xB8];
                code.extend((room as u64).to_le_bytes());
                code.extend([0xF0, 0x48, 0xFF, 0x00, 0x89, 0x48, 0x08, 0x89, 0x50, 0x0C, 0xB8, 1, 0, 0, 0, 0xC3]);
                let mut before = PAGE_PROTECTION_FLAGS::default();
                let place = set as *const std::ffi::c_void;
                VirtualProtectEx(browser, place, code.len(), PAGE_EXECUTE_READWRITE, &mut before).unwrap();
                WriteProcessMemory(browser, place, code.as_ptr().cast(), code.len(), None).unwrap();
                VirtualProtectEx(browser, place, code.len(), before, &mut before).unwrap();
                Self { browser, room }
            }
        }

        fn seen(&self) -> (u64, [i32; 2]) {
            let mut seen = (0u64, [0i32; 2]);
            unsafe {
                windows::Win32::System::Diagnostics::Debug::ReadProcessMemory(
                    self.browser,
                    self.room,
                    (&raw mut seen).cast(),
                    16,
                    None,
                )
                .unwrap();
            }
            seen
        }
    }

    #[test]
    #[ignore = "it runs on a desktop of its own, by the test above"]
    fn on_the_other_desktop() {
        let data = std::env::temp_dir().join(format!("praetorium-window-{}", std::process::id()));
        std::fs::create_dir_all(&data).unwrap();
        let dpi = unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            GetDpiForSystem() as i32
        };
        let (width, height) = (800 * dpi / 96, 600 * dpi / 96);
        let initial = serde_json::json!({"id":"ab","left":40,"top":30,"width":width,"height":height});
        std::fs::write(data.join("screen-ab.json"), initial.to_string()).unwrap();
        let (port, told) = page(0);
        let base = format!("http://127.0.0.1:{port}");
        let inside = |window| {
            let mut area = RECT::default();
            unsafe { GetClientRect(window, &mut area).unwrap() };
            (area.right, area.bottom)
        };
        let hand = Hand { board: show(&data, &base, "ab").unwrap(), told, heard: RefCell::default(), frame: Cell::new(0) };
        let window = hand.board.window;
        hand.hears("here function");
        if hand.browsers().is_none() {
            println!("The browser is on another desktop, so its own window tells nothing of the page's place.");
        }
        assert_eq!(inside(window), (width, height), "the page fills the window, without a frame");
        hand.laid_out();

        let quiet = |what: &str| unsafe {
            assert!(GetFocus().is_invalid() && GetActiveWindow() != window, "{what} took the keyboard");
        };
        let slide = |finger, from: (i32, i32), to: (i32, i32)| {
            hand.touch(WM_POINTERDOWN, finger, from.0, from.1);
            for n in 1..=10 {
                hand.touch(WM_POINTERUPDATE, finger, from.0 + (to.0 - from.0) * n / 10, from.1 + (to.1 - from.1) * n / 10);
                hand.wait(10);
            }
            hand.touch(WM_POINTERUP, finger, to.0, to.1);
        };

        let pointer = PointerSet::watch(&hand.board.view.get().unwrap().page);
        hand.touch(WM_POINTERDOWN, 1, 60, 70);
        hand.touch(WM_POINTERUP, 1, 60, 70);
        hand.hears("pointerdown touch 60 70");
        hand.hears("click touch 60 70");
        quiet("a tap");
        slide(1, (60, 500), (60, 200));
        hand.hears("scroll far");
        quiet("scrolling");
        // From the very edge, where a mouse would change the window's size.
        slide(1, (200, 0), (200, 150));
        hand.hears("pointerdown touch 200 0");
        hand.touch(WM_POINTERDOWN, 1, 60, 70);
        hand.touch(WM_POINTERDOWN, 2, 160, 70);
        hand.hears("pointerdown touch 60 70");
        hand.hears("pointerdown touch 160 70");
        // Drawn apart, and later the wheel with Ctrl: neither makes the page larger.
        for n in 1..=20 {
            hand.touch(WM_POINTERUPDATE, 1, 60 - 2 * n, 70 + 5 * n);
            hand.touch(WM_POINTERUPDATE, 2, 160 + 10 * n, 70 + 5 * n);
            hand.wait(10);
        }
        assert_eq!(hand.ask("visualViewport.scale"), "1");
        hand.touch(WM_POINTERUP, 1, 20, 170);
        hand.touch(WM_POINTERUP, 2, 360, 170);
        hand.wait(2000);
        hand.touch(WM_POINTERDOWN, 1, 70, 80);
        hand.wait(1000);
        // On Windows a long press counts when the finger goes up.
        hand.touch(WM_POINTERUP, 1, 70, 80);
        hand.hears("contextmenu touch 70 80");
        // A long press on a link and a drag would hold everything up if they became one of Windows' own drags.
        hand.touch(WM_POINTERDOWN, 1, 320, 120);
        hand.wait(1000);
        for n in 0..20 {
            hand.touch(WM_POINTERUPDATE, 1, 320, 120 + 5 * n);
            hand.wait(10);
        }
        hand.touch(WM_POINTERUP, 1, 320, 220);
        hand.hears("pointerdown touch 320 120");
        // A tap while the page still runs on from the swipe only stops it.
        hand.wait(2000);
        hand.touch(WM_POINTERDOWN, 1, 61, 71);
        hand.touch(WM_POINTERUP, 1, 61, 71);
        hand.hears("click touch 61 71");
        quiet("a long press");

        assert!(!hand.board.may.get());
        hand.touch(WM_POINTERDOWN, 1, 320, 10);
        hand.touch(WM_POINTERUP, 1, 320, 10);
        hand.hears("focus");
        hand.hears("click touch 320 10");
        hand.wait(500);
        assert_eq!(pointer.seen().0, 0, "the browser set the pointer to {:?}", pointer.seen().1);
        // Nothing is in front on this desktop, so whether Windows then gives the keyboard is seen on the user's only.
        assert!(hand.board.may.get(), "a tapped field asks for no keyboard");

        let mut at = hand.pixels(100, 120);
        hand.tell(WM_MOUSEMOVE, 0, at.x, at.y);
        hand.tell(WM_LBUTTONDOWN, 1, at.x, at.y);
        hand.tell(WM_LBUTTONUP, 0, at.x, at.y);
        hand.hears("click mouse 100 120");
        assert!(unsafe { ClientToScreen(window, &mut at) }.as_bool());
        hand.tell(WM_MOUSEWHEEL, (-120i32 as u32 as usize) << 16, at.x, at.y);
        hand.hears("wheel 100");
        let before = hand.ask("devicePixelRatio");
        hand.tell(WM_MOUSEWHEEL, (120 << 16) | 8 /* MK_CONTROL */, at.x, at.y);
        hand.wait(300);
        assert_eq!(hand.ask("devicePixelRatio"), before);
        let mut address = BOOL::from(true);
        unsafe { hand.board.view.get().unwrap().page.Settings().unwrap().IsStatusBarEnabled(&mut address).unwrap() };
        assert!(!address.as_bool(), "the address of a link shows in the corner");

        // What Windows' own keys for windows, and its care for windows when the screens change, refuse is a tool window.
        // This one is in neither the task bar nor Alt+Tab since it isn't activated and belongs to one nobody sees.
        unsafe {
            let style = WINDOW_EX_STYLE(GetWindowLongW(window, GWL_EXSTYLE) as u32);
            assert!(!style.contains(WS_EX_TOOLWINDOW) && !style.contains(WS_EX_APPWINDOW) && style.contains(WS_EX_NOACTIVATE));
            assert!(!IsWindowVisible(GetWindow(window, GW_OWNER).unwrap()).as_bool());
            let style = WINDOW_STYLE(GetWindowLongW(window, GWL_STYLE) as u32);
            assert!(style.contains(WS_THICKFRAME | WS_MAXIMIZEBOX | WS_SYSMENU));
        }
        const MENU: u32 = GUI_INMENUMODE.0 | GUI_SYSTEMMENUMODE.0;
        // Windows' Move loop follows the mouse too, even on this desktop. Keep mouse moves out of this thread's key test.
        unsafe extern "system" fn keys_only(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe {
                if code >= 0 && w.0 == PM_REMOVE.0 as usize {
                    let message = &mut *(l.0 as *mut MSG);
                    if message.message == WM_MOUSEMOVE {
                        message.message = WM_NULL;
                    }
                }
                CallNextHookEx(None, code, w, l)
            }
        }
        // With the keyboard here, Alt+Space, M and an arrow move it.
        hand.board.may.set(true);
        let held = |keys: &[VIRTUAL_KEY]| {
            let mut all = [0; 256];
            keys.iter().for_each(|key| all[key.0 as usize] = 0x80);
            unsafe { SetKeyboardState(&all).unwrap() };
        };
        unsafe {
            let _ = SetActiveWindow(window);
        }
        hand.wait(300);
        held(&[VK_MENU, VK_LMENU]);
        let place = || {
            let mut at = RECT::default();
            unsafe { GetWindowRect(window, &mut at).unwrap() };
            [at.left, at.top, at.right, at.bottom]
        };
        let before = place();
        let hook = unsafe { SetWindowsHookExW(WH_GETMESSAGE, Some(keys_only), None, GetCurrentThreadId()).unwrap() };
        hand.meanwhile(|key, state| {
            let until = |mode| {
                while state() != mode {
                    std::thread::yield_now();
                }
            };
            key(WM_SYSKEYDOWN, VK_SPACE.0, 0x2039_0001);
            until(MENU);
            key(WM_KEYDOWN, VK_M.0, 0x32_0001);
            until(GUI_INMOVESIZE.0);
            key(WM_KEYDOWN, VK_RIGHT.0, 0x14D_0001);
            key(WM_KEYDOWN, VK_RETURN.0, 0x1C_0001);
            until(0);
        });
        unsafe { UnhookWindowsHookEx(hook).unwrap() };
        // Read on the window thread once Move has returned. A move can finish between two reads on the key thread.
        let after = place();
        assert!(after[0] > before[0] && after[2] - after[0] == before[2] - before[0], "{before:?} {after:?}");
        // The page's word lets the mouse take it along, but only while its button is down.
        held(&[]);
        hand.ask("praetoriumMove()");
        hand.meanwhile(|_, state| {
            std::thread::sleep(Duration::from_millis(300));
            assert_eq!(state(), 0, "it follows the mouse without a button");
        });
        held(&[VK_LBUTTON]);
        hand.ask("setTimeout(praetoriumMove, 300)");
        hand.meanwhile(|_, state| {
            std::thread::sleep(Duration::from_millis(900));
            assert_eq!(state(), GUI_INMOVESIZE.0, "the bar doesn't move it");
        });
        held(&[]);
        unsafe {
            let _ = SetActiveWindow(GetWindow(window, GW_OWNER).unwrap());
        }
        hand.board.may.set(false);

        // A finger that is held still takes the window along, exactly, or an edge of it, and the page hears nothing of the way.
        hand.drag(100, 90, 700, 500);
        hand.laid_out();
        hand.ask(
            "window.on = []; addEventListener('pointermove', () => on.push('move')); \
             for (const kind of ['praetoriumkept', 'praetoriumlet']) addEventListener(kind, (e) => on.push(kind, ...e.detail))",
        );
        let still = pointer.seen().0;
        let keys = || unsafe { (GetFocus(), GetActiveWindow()) };
        let before = keys();
        hand.touch_glass(WM_POINTERDOWN, 1, POINT { x: 163, y: 167 });
        hand.ask("praetoriumHold()");
        hand.wait(200);
        for n in 1..=40 {
            hand.touch_glass(WM_POINTERUPDATE, 1, POINT { x: 163 + 3 * n, y: 167 + n });
            // It doesn't go home out of one's hand.
            hand.tell(CARRIED, 0, 0, 0);
            assert_eq!(place(), [100 + 3 * n, 90 + n, 800 + 3 * n, 590 + n], "it isn't under the finger");
        }
        hand.touch_glass(WM_POINTERUP, 1, POINT { x: 284, y: 208 });
        assert_eq!(place(), [221, 131, 921, 631]);
        let left = Place::read(&data, "ab").unwrap();
        assert_eq!((left.left, left.top, left.width, left.height), (221, 131, 700, 500), "the place is not remembered");
        let css = |px: i32| (px as f64 * 96. / dpi as f64).round() as i32;
        hand.hears(&format!("pointerup touch {} {}", css(63), css(77)));
        assert_eq!(hand.ask("on.splice(0).join()"), "\"praetoriumlet\"");
        hand.touch_glass(WM_POINTERDOWN, 1, POINT { x: 260, y: 400 });
        hand.ask("praetoriumHold('left bottom')");
        hand.wait(200);
        hand.touch_glass(WM_POINTERUPDATE, 1, POINT { x: 200, y: 450 });
        hand.touch_glass(WM_POINTERUP, 1, POINT { x: 200, y: 450 });
        assert_eq!(place(), [161, 131, 921, 681]);
        // The same with a finger that Windows keeps from the window.
        hand.ask("on.length = 0");
        hand.board.keep(Some(POINT { x: 261, y: 151 }));
        hand.board.keep(Some(POINT { x: 261, y: 151 }));
        hand.ask("praetoriumHold()");
        hand.wait(200);
        hand.board.keep(Some(POINT { x: 251, y: 171 }));
        hand.board.keep(None);
        assert_eq!(place(), [151, 151, 911, 701]);
        assert_eq!(hand.ask("on.splice(0).join()"), "\"praetoriumkept,down,100,20,praetoriumlet\"");
        // Lifted before the page's word came.
        hand.ask("praetoriumHold()");
        hand.wait(200);
        assert_eq!(hand.ask("on.splice(0).join()"), "\"praetoriumlet\"");
        hand.touch_glass(WM_POINTERDOWN, 1, POINT { x: 300, y: 300 });
        hand.touch_glass(WM_POINTERUPDATE, 1, POINT { x: 330, y: 300 });
        hand.touch_glass(WM_POINTERUP, 1, POINT { x: 330, y: 300 });
        assert_eq!(place(), [151, 151, 911, 701], "it still follows");
        assert_eq!(keys(), before, "moving the window took the keyboard");
        assert_eq!(pointer.seen().0, still, "the browser set the pointer");

        // The page hears which screens there are, and sends the window to one.
        hand.ask("window.screens = 0; addEventListener('praetoriumscreens', (e) => (screens = e.detail)); praetoriumScreens()");
        let since = Instant::now();
        while hand.ask("screens === 0") == "true" {
            assert!(since.elapsed() < Duration::from_secs(10), "it doesn't say which screens there are");
        }
        assert_eq!(hand.ask("screens.length"), screens().len().to_string());
        let on = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) };
        let here = screen(on).unwrap();
        let said = hand.ask("const at = screens.filter((s) => s.here); `${at.length} ${at[0].key} ${at[0].width} ${at[0].height} ${!!at[0].name}`");
        let said: String = serde_json::from_str(&said).unwrap();
        assert_eq!(said, format!("1 {} {} {} true", here.name, here.right - here.left, here.bottom - here.top));
        hand.ask("praetoriumSend('nowhere')");
        // Visit every scale, ending where we started.
        let mut all = screens();
        all.sort_by_key(|screen| *screen == here);
        for screen in all {
            let key = serde_json::to_string(&screen.name).unwrap();
            hand.ask(&format!("screens = 0; praetoriumSend({key})"));
            while hand.ask("screens === 0") == "true" {}
            let RECT { left, top, right, bottom } = hand.board.info().rcWork;
            assert_eq!(place(), [left, top, right, bottom], "it doesn't fill the screen");
            assert_eq!(Place::read(&data, "ab").unwrap().screen, Some(screen));
            hand.laid_out();
        }

        // Its screen is another one than it was. Here the screen stays, and what is remembered of it changes.
        let remember = |screen: Screen| {
            let Screen { left, top, right, bottom, .. } = screen;
            let whole = Place { left, top, width: right - left, height: bottom - top, maximised: false, screen: Some(screen) };
            *hand.board.place.borrow_mut() = Some(whole.clone());
            whole
        };
        let here = screen(unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) }).unwrap();
        let fills = |what: &str| {
            assert_eq!(inside(window), (here.right - here.left, here.bottom - here.top), "{what}");
            assert_eq!(place(), [here.left, here.top, here.right, here.bottom], "{what}");
        };
        remember(Screen {
            left: here.left + 100,
            top: here.top + 111,
            right: here.right + 100,
            bottom: here.bottom + 111,
            ..here.clone()
        });
        hand.tell(WM_DISPLAYCHANGE, 32, 0, 0);
        fills("moved");
        remember(Screen { left: 0, top: 0, right: 720, bottom: 2560, ..here.clone() });
        hand.tell(WM_DISPLAYCHANGE, 32, 0, 0);
        fills("turned");
        // A screen that is away: Windows moves the window elsewhere, and says that the screens changed only then.
        let away = remember(Screen { name: "away".into(), left: -9000, top: 0, right: -7000, bottom: 900 });
        hand.board.screens.borrow_mut().clear();
        unsafe { MoveWindow(window, 200, 150, 700, 500, true).unwrap() };
        let seen = || unsafe { IsWindowVisible(window) }.as_bool();
        hand.tell(WM_DISPLAYCHANGE, 32, 0, 0);
        assert!(!seen(), "it covers another screen");
        hand.tell(AGAIN, 0, 0, 0);
        assert!(seen() && !unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONULL) }.is_invalid(), "nobody can open it");
        hand.outside(|window| unsafe { MoveWindow(window, 210, 160, 700, 500, true).unwrap() });
        assert!(seen(), "it hides from who opened it");
        assert_eq!(hand.board.place.borrow().as_ref(), Some(&away), "its place is forgotten");
        remember(here.clone());
        hand.tell(WM_DISPLAYCHANGE, 32, 0, 0);
        fills("back again");

        // The monitors sleep and wake, for a board on each of the screens, and Windows carries the window about meanwhile.
        thread_local!(static SHOWN: RefCell<Vec<RECT>> = const { RefCell::new(vec![]) });
        unsafe extern "system" fn watch(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe {
                let told = &*(l.0 as *const CWPSTRUCT);
                let mut at = RECT::default();
                if told.message == WM_WINDOWPOSCHANGED
                    && GetWindowLongPtrW(told.hwnd, GWLP_USERDATA) != 0
                    && IsWindowVisible(told.hwnd).as_bool()
                    && GetWindowRect(told.hwnd, &mut at).is_ok()
                {
                    SHOWN.with_borrow_mut(|shown| shown.push(at));
                }
                CallNextHookEx(None, code, w, l)
            }
        }
        #[derive(Clone, Copy, Debug)]
        enum Wakes {
            WindowsBringsIt,
            ItStaysAway,
            Minimised,
        }
        let hook = unsafe { SetWindowsHookExW(WH_CALLWNDPROC, Some(watch), None, GetCurrentThreadId()).unwrap() };
        for home in monitors() {
            let other = monitors().into_iter().find(|other| *other != home).unwrap_or(home);
            let (on, work) = (screen(home).unwrap(), info(home).rcWork);
            // As Windows does it, with the frame that a maximised window has round its screen.
            let carry = |to: HMONITOR| unsafe {
                let RECT { left, top, right, bottom } = info(to).rcWork;
                let by = if IsZoomed(window).as_bool() { 8 } else { 0 };
                let size = (right - left + 2 * by, bottom - top + 2 * by);
                SetWindowPos(window, None, left - by, top - by, size.0, size.1, SWP_NOZORDER | SWP_NOACTIVATE).unwrap();
            };
            for maximised in [true, false] {
                for wakes in [Wakes::WindowsBringsIt, Wakes::ItStaysAway, Wakes::Minimised] {
                    let what = format!("{wakes:?}, maximised {maximised}, {on:?}");
                    let (left, top) = (work.left + 31, work.top + 17);
                    let chosen = Place { left, top, width: 601, height: 403, maximised, screen: Some(on.clone()) };
                    hand.board.moving.set(Moving::Board);
                    hand.board.go(&chosen).unwrap();
                    hand.board.moving.set(Moving::Still);
                    hand.board.remember();
                    let normal = RECT { left, top, right: left + 601, bottom: top + 403 };
                    let area = if maximised { work } else { normal };
                    let is_home = |when: &str| {
                        let (mut inner, mut at) = (RECT::default(), POINT::default());
                        unsafe {
                            GetClientRect(window, &mut inner).unwrap();
                            let _ = ClientToScreen(window, &mut at);
                        }
                        let now = RECT { left: at.x, top: at.y, right: at.x + inner.right, bottom: at.y + inner.bottom };
                        assert_eq!((seen(), now), (true, area), "{when}, {what}");
                        assert_eq!(hand.board.stands().as_ref(), Some(&chosen), "{when}, {what}");
                        hand.page_is(Some(area), &format!("{when}, {what}"));
                        hand.laid_out();
                    };
                    let stays = |when: &str| {
                        for at in SHOWN.take() {
                            let on = unsafe { MonitorFromRect(&at, MONITOR_DEFAULTTONULL) };
                            assert_eq!(on, home, "on its way at {at:?}, {when}, {what}");
                        }
                    };
                    is_home("before");
                    assert_eq!(Place::read(&data, "ab").as_ref(), Some(&chosen), "{what}");
                    let before = keys();

                    // The screens that there are can't be changed here, so the board looks for one that isn't there.
                    hand.board.place.borrow_mut().as_mut().unwrap().screen.as_mut().unwrap().name = "asleep".into();
                    hand.board.screens.borrow_mut().clear();
                    match wakes {
                        Wakes::Minimised => drop(unsafe { ShowWindow(window, SW_SHOWMINNOACTIVE) }),
                        _ => carry(other),
                    }
                    hand.tell(WM_DISPLAYCHANGE, 32, 0, 0);
                    assert!(!seen(), "it covers another screen, {what}");
                    hand.page_is(None, &what);

                    *hand.board.place.borrow_mut() = Some(chosen.clone());
                    hand.board.screens.borrow_mut().clear();
                    if let Wakes::WindowsBringsIt = wakes {
                        carry(home);
                    }
                    SHOWN.take();
                    // The name of the monitor may come after the screen.
                    hand.tell(if maximised { WM_DISPLAYCHANGE } else { WM_DEVICECHANGE }, 7, 0, 0);
                    is_home("after");
                    stays("after");
                    assert_eq!(Place::read(&data, "ab").as_ref(), Some(&chosen), "{what}");
                    assert_eq!(keys(), before, "it took the keyboard, {what}");

                    // Windows carries it there and back and nobody is told in between.
                    hand.board.screens.borrow_mut().clear();
                    carry(other);
                    if maximised {
                        carry(home);
                    }
                    hand.tell(WM_DISPLAYCHANGE, 32, 0, 0);
                    is_home("there and back");

                    // One types on the board as its screen goes. That ends there, and doesn't begin again by itself.
                    hand.board.may.set(true);
                    let _ = unsafe { SetActiveWindow(window) };
                    hand.board.place.borrow_mut().as_mut().unwrap().screen.as_mut().unwrap().name = "asleep".into();
                    hand.tell(WM_DISPLAYCHANGE, 32, 0, 0);
                    *hand.board.place.borrow_mut() = Some(chosen.clone());
                    hand.tell(WM_DISPLAYCHANGE, 32, 0, 0);
                    is_home("after one typed");
                    // Nothing is in front on this desktop, so Windows passes the keyboard on only on the user's. Here one sees that
                    // the window may not ask for it.
                    assert!(!hand.board.may.get(), "it may take the keyboard, {what}");
                    unsafe {
                        let _ = SetActiveWindow(GetWindow(window, GW_OWNER).unwrap());
                    }

                    // Another screen is now where its own was, with all that Windows knows of the window.
                    hand.board.screens.borrow_mut().clear();
                    let old = info(other).rcWork;
                    hand.board.go(&Place { left: old.left + 31, top: old.top + 17, ..chosen.clone() }).unwrap();
                    SHOWN.take();
                    hand.tell(WM_DISPLAYCHANGE, 32, 0, 0);
                    is_home("moved");
                    stays("moved");
                    if !matches!(wakes, Wakes::WindowsBringsIt) {
                        continue;
                    }

                    // The screens stay as they are, and something else than the user's hand moves the window.
                    let there = info(other).rcWork;
                    let by = if maximised { 8 } else { 0 };
                    let to_other = move |window: HWND| unsafe {
                        let size = (there.right - there.left + 2 * by, there.bottom - there.top + 2 * by);
                        let quiet = SWP_NOZORDER | SWP_NOACTIVATE;
                        SetWindowPos(window, None, there.left - by, there.top - by, size.0, size.1, quiet).unwrap();
                    };
                    let undone = |when: &str| {
                        is_home(when);
                        assert_eq!(hand.board.place.borrow().as_ref(), Some(&chosen), "{when}, {what}");
                        assert_eq!(Place::read(&data, "ab").as_ref(), Some(&chosen), "{when}, {what}");
                    };
                    let quiet = keys();
                    hand.outside(to_other);
                    undone("carried to another screen");
                    hand.outside(|window| unsafe {
                        let _ = ShowWindow(window, SW_SHOWMINNOACTIVE);
                    });
                    undone("minimised");
                    hand.outside(|window| unsafe {
                        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
                        SetWindowPos(window, None, 0, 0, 444, 333, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE).unwrap();
                    });
                    undone("made smaller");
                    // The key is for the window in front, which is another one.
                    held(&[VK_LWIN]);
                    hand.outside(to_other);
                    undone("carried while a key is for somebody else");
                    assert_eq!(keys(), quiet, "it took the keyboard, {what}");

                    // The user's own hand: Windows' keys for the window in front, and the window's menu.
                    let kept = |when: &str| {
                        hand.pump();
                        let now = hand.board.stands();
                        assert_ne!(now.as_ref(), Some(&chosen), "{when}, {what}");
                        assert_eq!(hand.board.place.borrow().clone(), now, "{when}, {what}");
                        assert_eq!(Place::read(&data, "ab"), now, "{when}, {what}");
                    };
                    hand.board.may.set(true);
                    unsafe {
                        let _ = SetActiveWindow(window);
                    }
                    held(&[VK_LWIN]);
                    if other != home {
                        hand.outside(to_other);
                        kept("moved by the keys");
                        assert_eq!(hand.board.stands().unwrap().screen, screen(other), "{what}");
                    }
                    held(&[]);
                    hand.tell(WM_SYSCOMMAND, if maximised { SC_RESTORE } else { SC_MAXIMIZE } as usize, 0, 0);
                    kept("by its menu");
                    assert_eq!(hand.board.stands().unwrap().maximised, !maximised, "{what}");
                    hand.board.may.set(false);
                    unsafe {
                        let _ = SetActiveWindow(GetWindow(window, GW_OWNER).unwrap());
                    }
                }
            }
        }
        unsafe { UnhookWindowsHookEx(hook).unwrap() };
        hand.board.go(&Place { maximised: false, ..remember(here.clone()) }).unwrap();

        // The same board once more, while its window stands outside all screens.
        hand.drag(-30000, 80, 700, 500);
        let [x, y, right, bottom] = place();
        let work = hand.board.info().rcWork;
        let width = (right - x).min(work.right - work.left);
        let height = (bottom - y).min(work.bottom - work.top);
        start(&data, &base, "ab").unwrap();
        while place() == [x, y, right, bottom] {
            hand.pump();
        }
        assert!(!unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONULL) }.is_invalid(), "it stays outside");
        assert_eq!(place(), [work.left, work.top, work.left + width, work.top + height]);
        hand.laid_out();

        hand.drag(90, 80, 700, 500);
        let on = screen(unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONULL) });
        let place = Place { left: 90, top: 80, width: 700, height: 500, maximised: false, screen: on };
        assert_eq!(Place::read(&data, "ab"), Some(place.clone()));
        let mut whole = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        unsafe {
            SendMessageW(window, WM_SYSCOMMAND, Some(WPARAM(SC_MAXIMIZE as usize)), None);
            GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONULL), &mut whole).ok().unwrap();
        }
        let whole = (whole.rcWork.right - whole.rcWork.left, whole.rcWork.bottom - whole.rcWork.top);
        assert_eq!(inside(window), whole);
        assert_eq!(Place::read(&data, "ab"), Some(Place { maximised: true, ..place }));
        hand.laid_out();
        hand.touch(WM_POINTERDOWN, 1, 320, 165);
        hand.touch(WM_POINTERUP, 1, 320, 165);
        let since = Instant::now();
        while unsafe { IsWindow(Some(window)) }.as_bool() {
            hand.pump();
            assert!(since.elapsed() < Duration::from_secs(10), "the page cannot close its window");
        }
        assert!(unsafe { FindWindowW(&class("ab"), None) }.is_err());
        hand.pump();
        unsafe { UnregisterClassW(&class("ab"), None).unwrap() };
        let again = show(&data, &base, "ab").unwrap();
        assert_eq!(inside(again.window), whole, "it isn't as it was left");
        unsafe {
            assert!(GetActiveWindow() != again.window, "opening it took the keyboard");
            DestroyWindow(again.window).unwrap();
        }
        drop(again);

        // Nobody answers there yet.
        hand.pump();
        unsafe { UnregisterClassW(&class("ab"), None).unwrap() };
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let board = show(&data, &format!("http://127.0.0.1:{port}"), "ab").unwrap();
        let hand = Hand { board, ..hand };
        let since = Instant::now();
        while hand.ask("document.body?.innerText.trim()") != "\"Waiting for Praetorium\"" {
            assert!(since.elapsed() < Duration::from_secs(20), "it doesn't say that it waits");
            hand.wait(100);
        }
        let hand = Hand { told: page(port).1, ..hand };
        hand.hears("here function");
        unsafe { DestroyWindow(hand.board.window).unwrap() };
        drop(hand);
        // The browser lets go of its files a little later.
        while std::fs::remove_dir_all(&data).is_err() {
            assert!(since.elapsed() < Duration::from_secs(30), "{} stays", data.display());
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}
