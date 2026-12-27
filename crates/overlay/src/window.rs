#![allow(unsafe_code, reason = "wrapper around the Windows calls")]

use std::fmt;
use std::time::Duration;

use windows::Win32::Foundation::{
    HANDLE, HINSTANCE, HMODULE, HWND, LPARAM, LRESULT, WAIT_OBJECT_0, WPARAM,
};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_FLAG, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device,
    ID3D11DeviceContext, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ERROR_NOT_FOUND, DXGI_MWA_NO_ALT_ENTER, DXGI_PRESENT,
    DXGI_SCALING_NONE, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT,
    DXGI_SWAP_EFFECT_FLIP_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIAdapter1, IDXGIFactory2,
    IDXGIOutput, IDXGISwapChain2,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Threading::WaitForSingleObject;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetForegroundWindow, MSG,
    MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT, RegisterClassW, SW_SHOW,
    SetForegroundWindow, ShowCursor, ShowWindow, WM_KEYDOWN, WNDCLASSW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{Interface, Owned, PCWSTR, w};

use crate::picture::draw;
use crate::session::{Schedule, Session, Step, Target};

const CLASS: PCWSTR = w!("OpenFoveaTargets");
const LONGEST_WAIT_FOR_PICKUP_MS: u32 = 1000;

#[derive(Debug)]
pub enum Error {
    TargetOffScreen(Target),
    WindowNotInFront,
    TargetNeverAppeared(Target),
    Windows(windows::core::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TargetOffScreen(Target { x_px, y_px }) => {
                write!(f, "target at {x_px}, {y_px} is outside the screen")
            }
            Self::WindowNotInFront => f.write_str("Windows did not let the targets come to front"),
            Self::TargetNeverAppeared(Target { x_px, y_px }) => {
                write!(f, "target at {x_px}, {y_px} did not reach the screen")
            }
            Self::Windows(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

impl From<windows::core::Error> for Error {
    fn from(error: windows::core::Error) -> Self {
        Self::Windows(error)
    }
}

#[derive(Debug)]
pub struct Screen {
    output: IDXGIOutput,
    left_px: i32,
    top_px: i32,
    width_px: u32,
    height_px: u32,
}

impl Screen {
    pub fn width_px(&self) -> u32 {
        self.width_px
    }

    pub fn height_px(&self) -> u32 {
        self.height_px
    }
}

pub fn screens() -> Result<Vec<Screen>, Error> {
    let _physical_pixels = PhysicalPixels::for_this_thread()?;
    // SAFETY: takes no pointers and returns an owned interface.
    let factory: IDXGIFactory2 = unsafe { CreateDXGIFactory1() }?;
    let mut screens = Vec::new();
    // SAFETY: an index past the end gives an error, not undefined behaviour.
    for adapter in list(|index| unsafe { factory.EnumAdapters1(index) })? {
        // SAFETY: an index past the end gives an error, not undefined behaviour.
        for output in list(|index| unsafe { adapter.EnumOutputs(index) })? {
            // SAFETY: fills a struct that the binding owns.
            let area = unsafe { output.GetDesc() }?.DesktopCoordinates;
            screens.push(Screen {
                output,
                left_px: area.left,
                top_px: area.top,
                width_px: area.right.abs_diff(area.left),
                height_px: area.bottom.abs_diff(area.top),
            });
        }
    }
    Ok(screens)
}

fn list<T>(get: impl Fn(u32) -> windows::core::Result<T>) -> windows::core::Result<Vec<T>> {
    let mut found = Vec::new();
    for index in 0.. {
        match get(index) {
            Ok(item) => found.push(item),
            Err(error) if error.code() == DXGI_ERROR_NOT_FOUND => break,
            Err(error) => return Err(error),
        }
    }
    Ok(found)
}

pub fn show_targets(screen: &Screen, targets: &[Target]) -> Result<Session, Error> {
    let is_outside = |target: &&Target| !target.fits(screen.width_px, screen.height_px);
    if let Some(&target) = targets.iter().find(is_outside) {
        return Err(Error::TargetOffScreen(target));
    }
    let _physical_pixels = PhysicalPixels::for_this_thread()?;
    let clock = Clock::new()?;
    let window = Window::open(screen)?;
    let painter = Painter::new(screen, &window)?;
    window.bring_to_front()?;

    let mut schedule = Schedule::in_random_order(targets);
    loop {
        if window.was_left() {
            return Ok(Session::Ended);
        }
        match schedule.next(clock.now()?) {
            Step::Show(target) => {
                painter.show(target)?;
                schedule.appeared(target, clock.now()?);
            }
            Step::Wait(time) => window.wait_for_input(time),
            Step::Finish(shown) => return Ok(Session::Finished(shown)),
        }
    }
}

struct PhysicalPixels {
    before: DPI_AWARENESS_CONTEXT,
}

impl PhysicalPixels {
    fn for_this_thread() -> Result<Self, Error> {
        // SAFETY: changes only how this thread sees coordinates.
        let before =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        if before.is_invalid() {
            return Err(windows::core::Error::from_thread().into());
        }
        Ok(Self { before })
    }
}

impl Drop for PhysicalPixels {
    fn drop(&mut self) {
        // SAFETY: puts back the value Windows returned for this thread.
        unsafe { SetThreadDpiAwarenessContext(self.before) };
    }
}

struct Clock {
    ticks_per_second: i64,
}

impl Clock {
    fn new() -> Result<Self, Error> {
        let mut ticks_per_second = 0;
        // SAFETY: writes to the local variable only.
        unsafe { QueryPerformanceFrequency(&mut ticks_per_second) }?;
        Ok(Self { ticks_per_second })
    }

    fn now(&self) -> Result<Duration, Error> {
        let mut ticks = 0;
        // SAFETY: writes to the local variable only.
        unsafe { QueryPerformanceCounter(&mut ticks) }?;
        Ok(self.time_at(ticks))
    }

    fn time_at(&self, ticks: i64) -> Duration {
        let nanoseconds = i128::from(ticks) * 1_000_000_000 / i128::from(self.ticks_per_second);
        Duration::from_nanos(nanoseconds as u64)
    }
}

struct Window {
    handle: HWND,
}

impl Window {
    fn open(screen: &Screen) -> Result<Self, Error> {
        // SAFETY: asks for the running program itself, which stays loaded.
        let program: HINSTANCE = unsafe { GetModuleHandleW(None) }?.into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(handle_message),
            hInstance: program,
            lpszClassName: CLASS,
            ..Default::default()
        };
        // SAFETY: the class name and the handler live as long as the program.
        unsafe { RegisterClassW(&class) };
        // SAFETY: the name is static and no pointer is handed over.
        let handle = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST,
                CLASS,
                w!("OpenFovea targets"),
                WS_POPUP,
                screen.left_px,
                screen.top_px,
                screen.width_px as i32,
                screen.height_px as i32,
                None,
                None,
                Some(program),
                None,
            )
        }?;
        // SAFETY: counts for this thread only, and drop counts back.
        unsafe { ShowCursor(false) };
        Ok(Self { handle })
    }

    fn bring_to_front(&self) -> Result<(), Error> {
        // SAFETY: the window is open for as long as self exists.
        let is_in_front = unsafe {
            let _was_visible = ShowWindow(self.handle, SW_SHOW);
            SetForegroundWindow(self.handle)
        };
        if is_in_front.as_bool() {
            Ok(())
        } else {
            Err(Error::WindowNotInFront)
        }
    }

    fn was_left(&self) -> bool {
        let mut message = MSG::default();
        let mut escape_pressed = false;
        // SAFETY: writes to the local message only.
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            escape_pressed |=
                message.message == WM_KEYDOWN && message.wParam.0 == usize::from(VK_ESCAPE.0);
            // SAFETY: the message was just filled in by Windows.
            unsafe { DispatchMessageW(&message) };
        }
        // SAFETY: only compares the handle.
        escape_pressed || unsafe { GetForegroundWindow() } != self.handle
    }

    fn wait_for_input(&self, longest: Duration) {
        let longest_ms = longest.as_millis() as u32 + 1;
        // SAFETY: waits for no handles, so no pointer is passed.
        unsafe { MsgWaitForMultipleObjects(None, false, longest_ms, QS_ALLINPUT) };
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: Windows checks the handle, so a closed window gives an error.
        unsafe {
            ShowCursor(true);
            let _already_closed = DestroyWindow(self.handle);
        }
    }
}

extern "system" fn handle_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: passes on what Windows sent, unchanged.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

struct Painter {
    context: ID3D11DeviceContext,
    swap_chain: IDXGISwapChain2,
    picture_picked_up: Owned<HANDLE>,
    output: IDXGIOutput,
    width_px: u32,
    height_px: u32,
}

impl Painter {
    fn new(screen: &Screen, window: &Window) -> Result<Self, Error> {
        // SAFETY: takes no pointers and returns owned interfaces.
        let (adapter, factory) = unsafe {
            let adapter: IDXGIAdapter1 = screen.output.GetParent()?;
            let factory: IDXGIFactory2 = adapter.GetParent()?;
            (adapter, factory)
        };
        let mut device: Option<ID3D11Device> = None;
        let mut context = None;
        // SAFETY: writes to the two local variables only.
        unsafe {
            D3D11CreateDevice(
                &adapter,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_FLAG(0),
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
        }?;
        let device = device.ok_or_else(windows::core::Error::empty)?;
        let description = DXGI_SWAP_CHAIN_DESC1 {
            Width: screen.width_px,
            Height: screen.height_px,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_NONE,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            Flags: DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 as u32,
            ..Default::default()
        };
        // SAFETY: the description outlives the call and the window is open.
        let (swap_chain, picture_picked_up) = unsafe {
            let swap_chain: IDXGISwapChain2 = factory
                .CreateSwapChainForHwnd(&device, window.handle, &description, None, None)?
                .cast()?;
            factory.MakeWindowAssociation(window.handle, DXGI_MWA_NO_ALT_ENTER)?;
            swap_chain.SetMaximumFrameLatency(1)?;
            let picture_picked_up = Owned::new(swap_chain.GetFrameLatencyWaitableObject());
            (swap_chain, picture_picked_up)
        };
        let painter = Self {
            context: context.ok_or_else(windows::core::Error::empty)?,
            swap_chain,
            picture_picked_up,
            output: screen.output.clone(),
            width_px: screen.width_px,
            height_px: screen.height_px,
        };
        // WHY: the signal starts out set, and the first target would count as shown too early.
        painter.wait_for_pickup();
        Ok(painter)
    }

    fn show(&self, target: Target) -> Result<(), Error> {
        let picture = draw(self.width_px, self.height_px, target);
        // SAFETY: the picture has height_px rows of width_px pixels.
        unsafe {
            let screen: ID3D11Texture2D = self.swap_chain.GetBuffer(0)?;
            let row_bytes = self.width_px * size_of::<u32>() as u32;
            let pixels = picture.as_ptr().cast();
            self.context
                .UpdateSubresource(&screen, 0, None, pixels, row_bytes, 0);
            self.swap_chain.Present(1, DXGI_PRESENT(0)).ok()?;
        }
        if !self.wait_for_pickup() {
            return Err(Error::TargetNeverAppeared(target));
        }
        // SAFETY: takes no pointers.
        unsafe { self.output.WaitForVBlank() }?;
        Ok(())
    }

    fn wait_for_pickup(&self) -> bool {
        // SAFETY: the handle stays open for as long as self exists.
        let result =
            unsafe { WaitForSingleObject(*self.picture_picked_up, LONGEST_WAIT_FOR_PICKUP_MS) };
        result == WAIT_OBJECT_0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_ticks_become_time_without_rounding_or_overflow() {
        let clock = |ticks_per_second| Clock { ticks_per_second };
        let ten_years_s = 315_360_000;
        assert_eq!(
            clock(10_000_000).time_at(ten_years_s * 10_000_000 + 1),
            Duration::new(ten_years_s as u64, 100)
        );
        assert_eq!(
            clock(3_000_000).time_at(4_500_000),
            Duration::from_millis(1500)
        );
    }
}
