use std::ffi::c_void;

use cef::{ImplWindow, Window};

#[repr(C)]
struct Margins {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
}

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(
        window: *mut c_void,
        attribute: u32,
        value: *const c_void,
        size: u32,
    ) -> i32;
    fn DwmExtendFrameIntoClientArea(window: *mut c_void, margins: *const Margins) -> i32;
}

const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWA_BORDER_COLOR: u32 = 34;
const DWMWA_COLOR_NONE: u32 = 0xffff_fffe;
const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
const DWMWCP_ROUND: u32 = 2;
const DWMSBT_NONE: u32 = 1;
const DWMSBT_MAINWINDOW: u32 = 2;
const DWMSBT_TABBEDWINDOW: u32 = 4;

pub(crate) fn apply(window: &Window, dark: bool, material: usize) {
    let handle = window.window_handle().0.cast::<c_void>();
    if handle.is_null() {
        return;
    }
    set_attribute(handle, DWMWA_USE_IMMERSIVE_DARK_MODE, u32::from(dark));
    set_attribute(handle, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND);
    let backdrop = match material {
        1 => DWMSBT_TABBEDWINDOW,
        2 => DWMSBT_NONE,
        _ => DWMSBT_MAINWINDOW,
    };
    if set_attribute(handle, DWMWA_SYSTEMBACKDROP_TYPE, backdrop) >= 0 {
        let edge = i32::from(backdrop != DWMSBT_NONE);
        let margins = Margins {
            left: edge,
            right: edge,
            top: 30 * edge,
            bottom: edge,
        };
        // CEF owns the live HWND. DWM reads the margins during this call.
        unsafe { DwmExtendFrameIntoClientArea(handle, &margins) };
    }
}

fn set_attribute(handle: *mut c_void, attribute: u32, value: u32) -> i32 {
    // Each of these DWM attributes takes a four-byte value.
    unsafe { DwmSetWindowAttribute(handle, attribute, std::ptr::from_ref(&value).cast(), 4) }
}

pub(crate) fn popup(window: &Window, dark: bool) {
    apply(window, dark, 2);
    let handle = window.window_handle().0.cast::<c_void>();
    if !handle.is_null() {
        // Let DWM clip the corners without painting its contrasting border.
        set_attribute(handle, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE);
    }
}
