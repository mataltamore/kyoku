//! Dark or light drop-down and right-click menus (Windows).
//!
//! The menu bar follows the window theme, but the drop-downs and the right-click menu are drawn by Windows itself,
//! which follows the *system* theme. uxtheme.dll has an (undocumented but widely used) per-program switch for that:
//! SetPreferredAppMode (ordinal 135) and FlushMenuThemes (136), the same library muda already uses for the menu bar.
//! Best effort: when anything is missing the menus simply keep following the system.

/// Dark interface: dark menus, otherwise light menus, whatever the system theme is.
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

/// True when Windows is set to dark apps (Settings > Personalization > Colors), None when that cannot be read.
#[cfg(windows)]
pub fn system_is_dark() -> Option<bool> {
    use std::ffi::c_void;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(hkey: *mut c_void, subkey: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, size: *mut u32) -> i32;
    }
    const HKEY_CURRENT_USER: usize = 0x8000_0001;
    const RRF_RT_REG_DWORD: u32 = 0x10;

    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (subkey, value) = (wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), wide("AppsUseLightTheme"));
    let (mut data, mut size) = (1u32, std::mem::size_of::<u32>() as u32);
    // SAFETY: plain registry read into a u32 of the size that is passed.
    let status = unsafe {
        RegGetValueW(HKEY_CURRENT_USER as *mut c_void, subkey.as_ptr(), value.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), &mut data as *mut u32 as *mut c_void, &mut size)
    };
    (status == 0).then_some(data == 0)
}

#[cfg(not(windows))]
pub fn system_is_dark() -> Option<bool> {
    None
}
