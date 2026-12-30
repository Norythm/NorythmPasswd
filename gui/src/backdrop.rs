//! Native OS frosted-glass backdrop hooks.
//!
//! - On Windows 11 (22H2+): hooks `DwmSetWindowAttribute` (`DWMWA_SYSTEMBACKDROP_TYPE` = 38)
//!   to enable real native Acrylic (`DWMSBT_TRANSIENTWINDOW` = 3) when Glass Mode is active,
//!   or revert cleanly to standard backdrop (`DWMSBT_NONE` = 1) when disabled, plus syncs
//!   `DWMWA_USE_IMMERSIVE_DARK_MODE` (20) so the titlebar matches dark/light themes.
//! - On Linux: Iced creates a transparent surface (`transparent: true, blur: true`) so
//!   compositors (Hyprland, KWin, Picom, Mutter) blur behind low-alpha regions cleanly.

#[cfg(target_os = "windows")]
mod win32 {
    use core::ffi::c_void;

    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
    const DWMSBT_NONE: u32 = 1;
    const DWMSBT_TRANSIENTWINDOW: u32 = 3; // Acrylic frosted glass

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            dw_attribute: u32,
            pv_attribute: *const c_void,
            cb_attribute: u32,
        ) -> i32;
    }

    pub fn apply(raw_hwnd: u64, enable_acrylic: bool, dark_mode: bool) {
        if raw_hwnd == 0 {
            return;
        }
        let hwnd = raw_hwnd as usize as *mut c_void;
        let dark: u32 = if dark_mode { 1 } else { 0 };
        let backdrop: u32 = if enable_acrylic {
            DWMSBT_TRANSIENTWINDOW
        } else {
            DWMSBT_NONE
        };
        // SAFETY: `hwnd` is a live top-level HWND returned by winit/iced `window::raw_id`,
        // and `pv_attribute` points to a valid stack `u32` of size 4 bytes.
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&dark as *const u32).cast::<c_void>(),
                core::mem::size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                (&backdrop as *const u32).cast::<c_void>(),
                core::mem::size_of::<u32>() as u32,
            );
        }
    }
}

/// Apply native OS backdrop effect for the active window (Windows 11 Acrylic / Dark titlebar;
/// no-op on Linux where compositor blur operates directly on transparent surfaces).
#[allow(unused_variables)]
pub fn apply_window_backdrop(raw_id: u64, enable_blur: bool, dark_mode: bool) {
    #[cfg(target_os = "windows")]
    win32::apply(raw_id, enable_blur, dark_mode);
}
