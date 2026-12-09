//! Screen capture with `xcap`: the monitor under the cursor, or the primary monitor when the
//! cursor position is unknown (for example on Wayland). On macOS, checks Screen Recording access
//! first.

use crate::geometry::physical_to_logical;
use image::RgbaImage;

/// A captured monitor.
pub struct Captured {
    /// Physical pixels.
    pub image: RgbaImage,
    /// Monitor position in logical points.
    pub origin: (f32, f32),
    /// Monitor size in logical points.
    pub size: (f32, f32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureError {
    /// macOS: Screen Recording access is missing or capture failed.
    PermissionDenied,
    Failed(String),
}

/// Captures the monitor under the cursor.
pub fn capture_under_cursor() -> Result<Captured, CaptureError> {
    #[cfg(target_os = "macos")]
    if !mac::has_access() {
        return Err(CaptureError::PermissionDenied);
    }
    let result = capture_inner();
    if cfg!(target_os = "macos") {
        return result.map_err(|_| CaptureError::PermissionDenied);
    }
    result.map_err(CaptureError::Failed)
}

fn capture_inner() -> Result<Captured, String> {
    let monitor = match cursor_position().and_then(|(x, y)| xcap::Monitor::from_point(x, y).ok()) {
        Some(m) => m,
        None => {
            let all = xcap::Monitor::all().map_err(|e| e.to_string())?;
            let primary = all.iter().position(|m| m.is_primary().unwrap_or(false));
            let index = primary.unwrap_or(0);
            all.into_iter()
                .nth(index)
                .ok_or_else(|| "no monitor found".to_string())?
        }
    };
    let image = monitor.capture_image().map_err(|e| e.to_string())?;
    if image.width() == 0 || image.height() == 0 {
        return Err("the captured image is empty".into());
    }
    let scale = monitor.scale_factor().unwrap_or(1.0).max(0.1);
    let x = monitor.x().unwrap_or(0) as f32;
    let y = monitor.y().unwrap_or(0) as f32;
    let w = monitor.width().unwrap_or(image.width()) as f32;
    let h = monitor.height().unwrap_or(image.height()) as f32;
    // macOS reports monitors in points; Windows and X11 in physical pixels.
    let (origin, size) = if cfg!(target_os = "macos") {
        ((x, y), (w, h))
    } else {
        (
            (physical_to_logical(x, scale), physical_to_logical(y, scale)),
            (physical_to_logical(w, scale), physical_to_logical(h, scale)),
        )
    };
    Ok(Captured {
        image,
        origin,
        size,
    })
}

/// The global cursor position in the units `xcap::Monitor::from_point` expects.
fn cursor_position() -> Option<(i32, i32)> {
    #[cfg(target_os = "macos")]
    {
        mac::cursor()
    }
    #[cfg(windows)]
    {
        let mut p = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
        // SAFETY: GetCursorPos writes into the POINT we pass.
        let ok = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) };
        (ok != 0).then_some((p.x, p.y))
    }
    #[cfg(target_os = "linux")]
    {
        if crate::hotkey::is_wayland() {
            return None;
        }
        use x11rb::connection::Connection;
        use x11rb::protocol::xproto::ConnectionExt;
        let (conn, screen) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots.get(screen)?.root;
        let reply = conn.query_pointer(root).ok()?.reply().ok()?;
        Some((reply.root_x as i32, reply.root_y as i32))
    }
    #[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
    {
        None
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[repr(C)]
    struct CGPoint {
        x: f64,
        y: f64,
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGPreflightScreenCaptureAccess() -> bool;
        fn CGRequestScreenCaptureAccess() -> bool;
        fn CGEventCreate(source: *const c_void) -> *mut c_void;
        fn CGEventGetLocation(event: *mut c_void) -> CGPoint;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(cf: *const c_void);
    }

    static REQUESTED: AtomicBool = AtomicBool::new(false);

    /// True when Screen Recording access is granted. On the first denial, asks macOS once to
    /// show its permission prompt.
    pub fn has_access() -> bool {
        // SAFETY: plain CoreGraphics calls without arguments.
        if unsafe { CGPreflightScreenCaptureAccess() } {
            return true;
        }
        if !REQUESTED.swap(true, Ordering::SeqCst) {
            // SAFETY: as above.
            return unsafe { CGRequestScreenCaptureAccess() };
        }
        false
    }

    pub fn cursor() -> Option<(i32, i32)> {
        // SAFETY: a null source is allowed; the event is released after reading its location.
        unsafe {
            let event = CGEventCreate(std::ptr::null());
            if event.is_null() {
                return None;
            }
            let p = CGEventGetLocation(event);
            CFRelease(event);
            Some((p.x as i32, p.y as i32))
        }
    }
}
