use std::sync::{
    OnceLock,
    atomic::{AtomicU8, Ordering},
};

use gpui::{WindowAppearance, WindowKind};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{
            Dwm::*,
            Gdi::{ClientToScreen, CreateRoundRectRgn, DeleteObject, SetWindowRgn},
        },
        System::SystemInformation::OSVERSIONINFOW,
        UI::{Controls::MARGINS, HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
    },
    core::Result,
};

const FIRST_BUILD_WITH_CORNER_PREFERENCE: u32 = 22000;
const REGION_CORNER_RADIUS: i32 = 16;
const REGION_RESIZE_EDGE: i32 = 5;
const REGION_RESIZE_CORNER: i32 = 10;

const FRAME_MARGINS: MARGINS = MARGINS {
    cxLeftWidth: 0,
    cxRightWidth: 0,
    cyTopHeight: 0,
    cyBottomHeight: 1,
};

const FOLLOW_SYSTEM: u8 = 0;
const CHOSE_LIGHT: u8 = 1;
const CHOSE_DARK: u8 = 2;

static CHOSEN_CHROME: AtomicU8 = AtomicU8::new(FOLLOW_SYSTEM);

pub(crate) fn window_styles(
    kind: &WindowKind,
    is_resizable: bool,
    is_minimizable: bool,
    draws_own_title_bar: bool,
) -> (WINDOW_EX_STYLE, WINDOW_STYLE) {
    if *kind == WindowKind::PopUp {
        return (WS_EX_TOOLWINDOW | WS_EX_TOPMOST, WINDOW_STYLE(0));
    }
    let mut style = WS_SYSMENU;
    if is_resizable {
        style |= WS_THICKFRAME | WS_MAXIMIZEBOX;
    }
    if is_minimizable {
        style |= WS_MINIMIZEBOX;
    }
    if *kind == WindowKind::Dialog {
        return (WS_EX_DLGMODALFRAME, style | WS_POPUP | WS_CAPTION);
    }
    if draws_own_title_bar && keeps_system_frame(kind) {
        style |= WS_CAPTION;
    }
    (WS_EX_APPWINDOW, style)
}

pub(crate) fn keep_on_top_insert_after(on: bool) -> HWND {
    if on { HWND_TOPMOST } else { HWND_NOTOPMOST }
}

pub(crate) fn set_kept_on_top(hwnd: HWND, on: bool) -> windows::core::Result<()> {
    unsafe {
        SetWindowPos(
            hwnd,
            Some(keep_on_top_insert_after(on)),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        )
    }
}

pub(crate) fn is_kept_on_top(hwnd: HWND) -> bool {
    let extended = unsafe { crate::get_window_long(hwnd, GWL_EXSTYLE) } as u32;
    extended & WS_EX_TOPMOST.0 == WS_EX_TOPMOST.0
}

pub(crate) fn keeps_system_frame(kind: &WindowKind) -> bool {
    matches!(kind, WindowKind::Normal | WindowKind::Floating)
}

pub(crate) fn extend_frame(hwnd: HWND) -> Result<()> {
    unsafe { DwmExtendFrameIntoClientArea(hwnd, &FRAME_MARGINS) }
}

pub(crate) fn keep_client_top(
    hwnd: HWND,
    wparam: WPARAM,
    lparam: LPARAM,
    top_inset: i32,
) -> LRESULT {
    unsafe {
        let params = lparam.0 as *mut NCCALCSIZE_PARAMS;
        let saved_top = (*params).rgrc[0].top;
        let result = DefWindowProcW(hwnd, WM_NCCALCSIZE, wparam, lparam);
        (*params).rgrc[0].top = saved_top + top_inset;
        result
    }
}

pub(crate) fn windows_build() -> u32 {
    static BUILD: OnceLock<u32> = OnceLock::new();
    *BUILD.get_or_init(|| {
        let mut version = OSVERSIONINFOW {
            dwOSVersionInfoSize: std::mem::size_of::<OSVERSIONINFOW>() as u32,
            ..Default::default()
        };
        let status = unsafe { windows::Wdk::System::SystemServices::RtlGetVersion(&mut version) };
        if status.is_ok() {
            version.dwBuildNumber
        } else {
            0
        }
    })
}

pub(crate) fn supports_corner_preference() -> bool {
    windows_build() >= FIRST_BUILD_WITH_CORNER_PREFERENCE
}

pub(crate) fn set_corner_preference(
    hwnd: HWND,
    preference: Option<DWM_WINDOW_CORNER_PREFERENCE>,
) -> Result<()> {
    let Some(preference) = preference else {
        return Ok(());
    };
    if !supports_corner_preference() {
        return Ok(());
    }
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const preference).cast(),
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        )
    }
}

pub(crate) fn rounds_by_region(rounds_corners: bool, hides_title_bar: bool) -> bool {
    rounds_corners && hides_title_bar && !supports_corner_preference()
}

pub(crate) fn scaled_for_dpi(value: i32, dpi: u32) -> i32 {
    value * dpi as i32 / USER_DEFAULT_SCREEN_DPI as i32
}

pub(crate) fn round_window_corners(hwnd: HWND) -> Result<()> {
    unsafe {
        let mut window = RECT::default();
        GetWindowRect(hwnd, &mut window)?;
        let mut client = RECT::default();
        GetClientRect(hwnd, &mut client)?;
        let mut origin = POINT::default();
        ClientToScreen(hwnd, &mut origin).ok()?;
        let left = origin.x - window.left;
        let top = origin.y - window.top;
        let diameter = 2 * scaled_for_dpi(REGION_CORNER_RADIUS, GetDpiForWindow(hwnd));
        let region = CreateRoundRectRgn(
            left,
            top,
            left + client.right + 1,
            top + client.bottom + 1,
            diameter,
            diameter,
        );
        if region.is_invalid() {
            return Err(windows::core::Error::from_thread());
        }
        if SetWindowRgn(hwnd, Some(region), true) == 0 {
            let _ = DeleteObject(region.into());
            return Err(windows::core::Error::from_thread());
        }
    }
    Ok(())
}

pub(crate) fn square_window_corners(hwnd: HWND) {
    unsafe { SetWindowRgn(hwnd, None, true) };
}

pub(crate) fn inner_resize_edge(client: RECT, point: POINT, dpi: u32) -> Option<u32> {
    let edge = scaled_for_dpi(REGION_RESIZE_EDGE, dpi);
    let corner = scaled_for_dpi(REGION_RESIZE_CORNER, dpi);
    let near_left = point.x < corner;
    let near_right = point.x >= client.right - corner;
    let near_top = point.y < corner;
    let near_bottom = point.y >= client.bottom - corner;
    let on_left = point.x < edge;
    let on_right = point.x >= client.right - edge;
    let on_top = point.y < edge;
    let on_bottom = point.y >= client.bottom - edge;
    let hit = if (on_top && near_left) || (on_left && near_top) {
        HTTOPLEFT
    } else if (on_top && near_right) || (on_right && near_top) {
        HTTOPRIGHT
    } else if (on_bottom && near_left) || (on_left && near_bottom) {
        HTBOTTOMLEFT
    } else if (on_bottom && near_right) || (on_right && near_bottom) {
        HTBOTTOMRIGHT
    } else if on_left {
        HTLEFT
    } else if on_right {
        HTRIGHT
    } else if on_bottom {
        HTBOTTOM
    } else {
        return None;
    };
    Some(hit)
}

pub(crate) fn choose_chrome_appearance(appearance: Option<WindowAppearance>) -> bool {
    let chosen = match appearance {
        None => FOLLOW_SYSTEM,
        Some(appearance) if is_dark(appearance) => CHOSE_DARK,
        Some(_) => CHOSE_LIGHT,
    };
    CHOSEN_CHROME.swap(chosen, Ordering::Relaxed) != chosen
}

pub(crate) fn chrome_is_dark(system: WindowAppearance) -> bool {
    dark_chrome(system, CHOSEN_CHROME.load(Ordering::Relaxed))
}

fn dark_chrome(system: WindowAppearance, chosen: u8) -> bool {
    match chosen {
        CHOSE_DARK => true,
        CHOSE_LIGHT => false,
        _ => is_dark(system),
    }
}

fn is_dark(appearance: WindowAppearance) -> bool {
    matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Once;
    use windows::Win32::{
        Graphics::Gdi::ClientToScreen, System::LibraryLoader::GetModuleHandleW, UI::HiDpi::*,
    };
    use windows::core::{PCWSTR, w};

    const CLASS: PCWSTR = w!("ArdiaWindowFrameTest");

    unsafe extern "system" fn frame_test_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_NCCALCSIZE && wparam.0 != 0 {
            return keep_client_top(hwnd, wparam, lparam, 0);
        }
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    fn register_class() {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            let instance = unsafe { GetModuleHandleW(None) }.expect("the test module");
            let class = WNDCLASSW {
                lpfnWndProc: Some(frame_test_proc),
                lpszClassName: CLASS,
                hInstance: instance.into(),
                ..Default::default()
            };
            unsafe { RegisterClassW(&class) };
        });
    }

    struct AppWindow(HWND);

    impl Drop for AppWindow {
        fn drop(&mut self) {
            unsafe { DestroyWindow(self.0) }.ok();
        }
    }

    fn app_window() -> AppWindow {
        register_class();
        let (extended, style) = window_styles(&WindowKind::Normal, true, true, true);
        let instance = unsafe { GetModuleHandleW(None) }.expect("the test module");
        let hwnd = unsafe {
            CreateWindowExW(
                extended | WS_EX_NOREDIRECTIONBITMAP,
                CLASS,
                None,
                style,
                80,
                80,
                640,
                420,
                None,
                None,
                Some(instance.into()),
                None,
            )
        }
        .expect("a test app window");
        unsafe {
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
        }
        .expect("the frame recalculated");
        AppWindow(hwnd)
    }

    fn composition_enabled() -> bool {
        unsafe { DwmIsCompositionEnabled() }.is_ok_and(|enabled| enabled.as_bool())
    }

    #[test]
    fn choosing_the_same_chrome_appearance_again_reports_no_change() {
        choose_chrome_appearance(Some(WindowAppearance::Dark));
        assert!(!choose_chrome_appearance(Some(
            WindowAppearance::VibrantDark
        )));
        assert!(choose_chrome_appearance(Some(WindowAppearance::Light)));
        assert!(!choose_chrome_appearance(Some(WindowAppearance::Light)));
        assert!(choose_chrome_appearance(None));
        assert!(!choose_chrome_appearance(None));
    }

    #[test]
    fn app_windows_with_their_own_title_bar_keep_the_system_caption_frame() {
        for kind in [WindowKind::Normal, WindowKind::Floating] {
            let (extended, style) = window_styles(&kind, true, true, true);
            assert_eq!(style & WS_CAPTION, WS_CAPTION, "{kind:?}");
            assert_eq!(style & WS_THICKFRAME, WS_THICKFRAME, "{kind:?}");
            assert_eq!(extended, WS_EX_APPWINDOW, "{kind:?}");
        }
        let (_, system_title_bar) = window_styles(&WindowKind::Normal, true, true, false);
        assert_eq!(system_title_bar & WS_CAPTION, WINDOW_STYLE(0));
        let (popup_extended, popup) = window_styles(&WindowKind::PopUp, true, true, true);
        assert_eq!(popup, WINDOW_STYLE(0));
        assert_eq!(popup_extended, WS_EX_TOOLWINDOW | WS_EX_TOPMOST);
        let (dialog_extended, dialog) = window_styles(&WindowKind::Dialog, false, false, true);
        assert_eq!(dialog & (WS_POPUP | WS_CAPTION), WS_POPUP | WS_CAPTION);
        assert_eq!(dialog_extended, WS_EX_DLGMODALFRAME);
        let (_, fixed) = window_styles(&WindowKind::Normal, false, false, true);
        assert_eq!(
            fixed & (WS_THICKFRAME | WS_MAXIMIZEBOX | WS_MINIMIZEBOX),
            WINDOW_STYLE(0)
        );
    }

    #[test]
    fn keep_on_top_moves_a_real_app_window_into_and_out_of_the_topmost_band() {
        assert_eq!(keep_on_top_insert_after(true), HWND_TOPMOST);
        assert_eq!(keep_on_top_insert_after(false), HWND_NOTOPMOST);
        let window = app_window();
        assert!(!is_kept_on_top(window.0));
        set_kept_on_top(window.0, true).expect("the window joins the topmost band");
        assert!(is_kept_on_top(window.0));
        set_kept_on_top(window.0, false).expect("the window leaves the topmost band");
        assert!(!is_kept_on_top(window.0));
    }

    #[test]
    fn a_real_app_window_has_a_caption_style_and_no_native_title_bar_above_its_content() {
        let window = app_window();
        let style = unsafe { GetWindowLongPtrW(window.0, GWL_STYLE) } as u32;
        assert_eq!(style & WS_CAPTION.0, WS_CAPTION.0);
        let mut frame = RECT::default();
        unsafe { GetWindowRect(window.0, &mut frame) }.expect("the window rect");
        let mut client_origin = POINT::default();
        unsafe { ClientToScreen(window.0, &mut client_origin) }
            .ok()
            .expect("the client origin");
        assert_eq!(
            client_origin.y, frame.top,
            "the content starts at the window's top edge"
        );
        let mut client = RECT::default();
        unsafe { GetClientRect(window.0, &mut client) }.expect("the client rect");
        assert!(client.bottom > 0 && client.right > 0);
        assert!(
            frame.bottom - frame.top >= client.bottom,
            "the bottom resize frame stays outside the content"
        );
    }

    #[test]
    fn keeping_the_client_top_restores_the_proposed_top_plus_any_inset() {
        let window = app_window();
        let dpi = unsafe { GetDpiForWindow(window.0) };
        let inset = unsafe { GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) };
        for top_inset in [0, inset] {
            let mut frame = RECT::default();
            unsafe { GetWindowRect(window.0, &mut frame) }.expect("the window rect");
            let mut position = WINDOWPOS {
                hwnd: window.0,
                x: frame.left,
                y: frame.top,
                cx: frame.right - frame.left,
                cy: frame.bottom - frame.top,
                flags: SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOACTIVATE,
                ..Default::default()
            };
            let mut params = NCCALCSIZE_PARAMS {
                rgrc: [frame, frame, frame],
                lppos: &raw mut position,
            };
            keep_client_top(
                window.0,
                WPARAM(1),
                LPARAM(&raw mut params as isize),
                top_inset,
            );
            assert_eq!(params.rgrc[0].top, frame.top + top_inset);
            assert!(params.rgrc[0].bottom <= frame.bottom);
            assert!(params.rgrc[0].left >= frame.left);
            assert!(params.rgrc[0].right <= frame.right);
        }
    }

    #[test]
    fn a_real_app_window_extends_the_dwm_frame_and_rounds_its_corners() {
        let window = app_window();
        if composition_enabled() {
            extend_frame(window.0).expect("DWM extends the frame into the client area");
        }
        set_corner_preference(window.0, Some(DWMWCP_ROUND)).expect("DWM takes rounded corners");
        if !supports_corner_preference() {
            return;
        }
        let mut preference = DWMWCP_DEFAULT;
        let read = unsafe {
            DwmGetWindowAttribute(
                window.0,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&raw mut preference).cast(),
                std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
            )
        };
        if read.is_ok() {
            assert_eq!(preference, DWMWCP_ROUND);
        }
        set_corner_preference(window.0, Some(DWMWCP_DONOTROUND))
            .expect("DWM takes square corners for full screen");
        set_corner_preference(window.0, None).expect("no preference is a no-op");
    }

    fn sources() -> Vec<(std::path::PathBuf, String)> {
        let mut found = Vec::new();
        let mut folders = vec![std::path::PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src"
        ))];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).expect("the gpui_windows sources") {
                let path = entry.expect("a source entry").path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|extension| extension == "rs") {
                    let text = std::fs::read_to_string(&path).expect("a readable source");
                    found.push((path, text));
                }
            }
        }
        found
    }

    #[test]
    fn app_windows_are_made_in_one_place_that_rounds_them_and_shows_the_picked_icon() {
        let app_window = concat!("WS_EX_", "APPWINDOW");
        let styled = concat!("window_frame::", "window_styles(");
        for (path, text) in sources() {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            let shown = path.display();
            if name != "window_frame.rs" {
                assert!(
                    !text.contains(app_window),
                    "{shown} makes its own taskbar window"
                );
            }
            if name != "window.rs" {
                assert!(
                    !text.contains(styled),
                    "{shown} styles an app window elsewhere"
                );
            }
        }
        let window = include_str!("window.rs");
        let start = window.find(styled).expect("window.rs styles app windows");
        let made = &window[start..];
        let made = &made[..made.find("Ok(Self(this))").expect("the window is returned")];
        assert_eq!(made.matches(concat!("CreateWindow", "ExW(")).count(), 1);
        for step in [
            concat!("set_corner_preference(", "hwnd, window_corner_preference("),
            concat!("extend_frame(", "hwnd)"),
            concat!("window_icon.show(", "hwnd, params.icon)"),
        ] {
            assert!(made.contains(step), "a new app window skips {step}");
        }
        let icon = include_str!("window_icon.rs");
        assert!(icon.contains(concat!("taskbar_icon::show(", "hwnd, image.is_some())")));
        let events = include_str!("events.rs").replace("\r\n", "\n");
        let destroyed = &events[events
            .find(concat!("fn handle_destroy", "_msg("))
            .expect("the destroy handler")..];
        let destroyed = &destroyed[..destroyed.find("\n    }\n").expect("its end")];
        assert!(
            destroyed.contains(concat!("window_icon.forget", "_taskbar(handle)")),
            "a closed window keeps its taskbar details"
        );
        let platform = include_str!("platform.rs");
        assert!(platform.contains(concat!("taskbar_icon::use", "_app_id(identifier)")));
    }

    #[test]
    fn only_custom_framed_windows_without_dwm_corners_round_by_region() {
        assert_eq!(rounds_by_region(true, true), !supports_corner_preference());
        assert!(!rounds_by_region(false, true));
        assert!(!rounds_by_region(true, false));
    }

    #[test]
    fn a_region_rounded_window_resizes_from_inside_its_edges() {
        let client = RECT {
            left: 0,
            top: 0,
            right: 800,
            bottom: 600,
        };
        let at = |x, y| inner_resize_edge(client, POINT { x, y }, USER_DEFAULT_SCREEN_DPI);
        assert_eq!(at(400, 300), None);
        assert_eq!(at(400, 2), None, "the top edge keeps its own hit test");
        assert_eq!(at(1, 300), Some(HTLEFT));
        assert_eq!(at(798, 300), Some(HTRIGHT));
        assert_eq!(at(400, 598), Some(HTBOTTOM));
        assert_eq!(at(2, 2), Some(HTTOPLEFT));
        assert_eq!(at(797, 8), Some(HTTOPRIGHT));
        assert_eq!(at(8, 597), Some(HTBOTTOMLEFT));
        assert_eq!(at(798, 592), Some(HTBOTTOMRIGHT));
        assert_eq!(at(6, 300), None);
        let doubled =
            inner_resize_edge(client, POINT { x: 8, y: 300 }, 2 * USER_DEFAULT_SCREEN_DPI);
        assert_eq!(
            doubled,
            Some(HTLEFT),
            "the grip grows with the display scale"
        );
    }

    #[test]
    fn a_real_app_window_takes_and_drops_a_rounded_region() {
        let window = app_window();
        round_window_corners(window.0).expect("the window takes a rounded region");
        use windows::Win32::Graphics::Gdi::{GetWindowRgnBox, RGN_ERROR};
        let mut bounds = RECT::default();
        assert_ne!(unsafe { GetWindowRgnBox(window.0, &mut bounds) }, RGN_ERROR);
        let mut client = RECT::default();
        unsafe { GetClientRect(window.0, &mut client) }.expect("the client rect");
        let width = bounds.right - bounds.left;
        assert!(
            (client.right..=client.right + 1).contains(&width),
            "the region covers the content, not the resize frame: {width} vs {}",
            client.right
        );
        square_window_corners(window.0);
        assert_eq!(unsafe { GetWindowRgnBox(window.0, &mut bounds) }, RGN_ERROR);
    }

    #[test]
    fn the_windows_build_is_read_from_the_kernel() {
        assert!(windows_build() > 0);
        assert_eq!(
            supports_corner_preference(),
            windows_build() >= FIRST_BUILD_WITH_CORNER_PREFERENCE
        );
    }

    #[test]
    fn the_chrome_follows_the_app_appearance_over_the_system_one() {
        assert!(dark_chrome(WindowAppearance::Light, CHOSE_DARK));
        assert!(!dark_chrome(WindowAppearance::Dark, CHOSE_LIGHT));
        assert!(dark_chrome(WindowAppearance::VibrantDark, FOLLOW_SYSTEM));
        assert!(!dark_chrome(WindowAppearance::Light, FOLLOW_SYSTEM));
        assert!(is_dark(WindowAppearance::VibrantDark));
        assert!(!is_dark(WindowAppearance::VibrantLight));
    }
}
