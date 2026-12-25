//! Dark or light drop-down and right-click menus (Windows).
//!
//! The menu bar follows the window theme, but the drop-downs and the right-click menu are drawn by Windows itself,
//! which follows the *system* theme. uxtheme.dll has an (undocumented but widely used) per-program switch for that:
//! SetPreferredAppMode (ordinal 135) and FlushMenuThemes (136), the same library muda already uses for the menu bar.
//! Best effort: when anything is missing the menus simply keep following the system.

/// Night mode on: dark menus, off: light menus, whatever the system theme is.
#[cfg(windows)]
pub fn apply(night: bool) {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryA(name: *const u8) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    }

    const SET_PREFERRED_APP_MODE: usize = 135;
    const FLUSH_MENU_THEMES: usize = 136;
    const FORCE_DARK: i32 = 2;
    const FORCE_LIGHT: i32 = 3;

    // SAFETY: the ordinals are the documented-by-use ones of uxtheme.dll (Windows 10 1903 and newer); a missing
    // export gives a null pointer, which is checked before the call.
    unsafe {
        let module = LoadLibraryA(b"uxtheme.dll\0".as_ptr());
        if module.is_null() {
            return;
        }
        let set = GetProcAddress(module, SET_PREFERRED_APP_MODE as *const u8);
        if set.is_null() {
            return;
        }
        let set: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(set);
        set(if night { FORCE_DARK } else { FORCE_LIGHT });

        let flush = GetProcAddress(module, FLUSH_MENU_THEMES as *const u8);
        if !flush.is_null() {
            let flush: unsafe extern "system" fn() = std::mem::transmute(flush);
            flush();
        }
    }
}

#[cfg(not(windows))]
pub fn apply(_night: bool) {}
