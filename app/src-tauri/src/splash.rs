//! The start-up picture (Burak, 4 Dec 2026): while the window's web engine is still loading, the GRAVITAS logo shows in the middle of the
//! screen instead of an empty window. It is one see-through, click-through, never-active window (the same styles as the overlay windows,
//! see overlay.rs) with the app's own icon as its picture. It fades in, stays until the page says it has loaded (and at least MIN_SHOW),
//! fades out and is destroyed. A failsafe closes it after MAX_SHOW whatever happens. It never takes the focus or a click, never shows when the
//! app starts hidden in the tray, and its thread ends with it (nothing runs afterwards).
//! Turn it off with the environment switch GRAVITAS_NO_SPLASH=1 (tests, or if it ever misbehaves).

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{HINSTANCE, HWND};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetSystemMetrics, ShowWindow, SM_CXSCREEN, SM_CYSCREEN, SW_SHOWNOACTIVATE, WINDOW_EX_STYLE, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

/// The page has loaded (or something else wants the picture gone).
static CLOSE: AtomicBool = AtomicBool::new(false);
/// The picture is size x size pixels.
const SIZE_PX: i32 = 220;
const MIN_SHOW: Duration = Duration::from_millis(700);
const MAX_SHOW: Duration = Duration::from_secs(8);
const FADE_IN: Duration = Duration::from_millis(160);
const FADE_OUT: Duration = Duration::from_millis(240);
const STEP: Duration = Duration::from_millis(16);

/// Tell the picture to fade out and go (the main window's page finished loading).
pub fn close() {
    CLOSE.store(true, Ordering::SeqCst);
}

/// Show the picture on its own thread. Does nothing when switched off.
pub fn show() {
    if crate::devenv::var_os("GRAVITAS_NO_SPLASH").is_some() {
        return;
    }
    CLOSE.store(false, Ordering::SeqCst);
    let _ = std::thread::Builder::new().name("splash".into()).spawn(|| unsafe { run() });
}

/// The app's icon (512 px), scaled to size x size, with the corners cut to the icon's own rounded shape so nothing but the icon shows.
/// Premultiplied BGRA, as UpdateLayeredWindow wants it.
fn picture() -> Option<Vec<u8>> {
    use tiny_skia::{FillRule, Mask, PathBuilder, Pixmap, PixmapPaint, Transform};
    let icon = Pixmap::decode_png(include_bytes!("../icons/icon.png")).ok()?;
    let s = SIZE_PX as u32;
    let mut out = Pixmap::new(s, s)?;
    let k = s as f32 / icon.width() as f32;
    // the rounded square the icon is drawn in (a little inside its edge, so a stray edge pixel never shows)
    let (x, y, wd, r) = (s as f32 * 0.012, s as f32 * 0.012, s as f32 * 0.976, s as f32 * 0.2);
    let mut pb = PathBuilder::new();
    let q = 0.5522847_f32 * r;
    pb.move_to(x + r, y);
    pb.line_to(x + wd - r, y);
    pb.cubic_to(x + wd - r + q, y, x + wd, y + r - q, x + wd, y + r);
    pb.line_to(x + wd, y + wd - r);
    pb.cubic_to(x + wd, y + wd - r + q, x + wd - r + q, y + wd, x + wd - r, y + wd);
    pb.line_to(x + r, y + wd);
    pb.cubic_to(x + r - q, y + wd, x, y + wd - r + q, x, y + wd - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - q, x + r - q, y, x + r, y);
    pb.close();
    let path = pb.finish()?;
    let mut mask = Mask::new(s, s)?;
    mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
    out.draw_pixmap(0, 0, icon.as_ref(), &PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() }, Transform::from_scale(k, k), Some(&mask));
    // premultiplied RGBA -> premultiplied BGRA
    let mut bgra = out.take();
    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    Some(bgra)
}

unsafe fn run() {
    let Some(bgra) = picture() else { return };
    let hinst = GetModuleHandleW(None).map(|m| HINSTANCE(m.0)).ok();
    let ex = WINDOW_EX_STYLE(WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0 | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0 | WS_EX_TOPMOST.0);
    // (not titled "GRAVITAS HUD": the overlay code looks for windows by that title)
    let Ok(hwnd) = CreateWindowExW(ex, w!("STATIC"), w!("GRAVITAS SPLASH"), WS_POPUP, -32000, -32000, SIZE_PX, SIZE_PX, None, None, hinst, None) else { return };
    let mut win = crate::overlay::Win { hwnd, bgra, w: SIZE_PX, h: SIZE_PX, alpha: 0.0, shown: false, has_picture: false, at: (-32000, -32000, 0) };
    // the middle of the main screen (the app's window opens maximised on it)
    let x = (GetSystemMetrics(SM_CXSCREEN) - SIZE_PX) / 2;
    let y = (GetSystemMetrics(SM_CYSCREEN) - SIZE_PX) / 2;
    crate::overlay::picture(&mut win, x, y, 0);
    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    let t0 = Instant::now();
    // fade in
    while t0.elapsed() < FADE_IN && !CLOSE.load(Ordering::SeqCst) {
        let a = (255.0 * t0.elapsed().as_secs_f32() / FADE_IN.as_secs_f32()).clamp(0.0, 255.0) as u8;
        crate::overlay::place(&mut win, x, y, a);
        std::thread::sleep(STEP);
    }
    crate::overlay::place(&mut win, x, y, 255);
    // stay until the page is loaded (at least MIN_SHOW, at most MAX_SHOW)
    while t0.elapsed() < MAX_SHOW && !(CLOSE.load(Ordering::SeqCst) && t0.elapsed() >= MIN_SHOW) {
        std::thread::sleep(Duration::from_millis(30));
    }
    // fade out
    let t1 = Instant::now();
    while t1.elapsed() < FADE_OUT {
        let a = (255.0 * (1.0 - t1.elapsed().as_secs_f32() / FADE_OUT.as_secs_f32())).clamp(0.0, 255.0) as u8;
        crate::overlay::place(&mut win, x, y, a);
        std::thread::sleep(STEP);
    }
    let _ = DestroyWindow(hwnd);
    let _: HWND = hwnd;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_is_the_icon_with_see_through_corners() {
        let p = picture().expect("the icon decodes");
        assert_eq!(p.len(), (SIZE_PX * SIZE_PX * 4) as usize);
        let at = |x: i32, y: i32| { let i = ((y * SIZE_PX + x) * 4) as usize; p[i + 3] };
        assert_eq!(at(0, 0), 0, "the top-left corner is see-through");
        assert_eq!(at(SIZE_PX - 1, SIZE_PX - 1), 0, "the bottom-right corner is see-through");
        assert_eq!(at(SIZE_PX / 2, SIZE_PX / 2), 255, "the middle is solid");
    }
}
