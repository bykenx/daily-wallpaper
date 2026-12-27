use anyhow::{anyhow, Result};
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::Path;

unsafe extern "C" {
    fn dw_set_start_at_login(start_at_login: bool) -> bool;
    fn dw_set_wallpaper_all_screens(path: *const c_char) -> *mut c_char;
    fn dw_free_c_string(ptr: *mut c_char);
    fn dw_set_dock_visible(visible: bool);
}

pub fn set_start_at_login(start_at_login: bool) -> bool {
    unsafe { dw_set_start_at_login(start_at_login) }
}

pub fn set_wallpaper(path: &Path) -> Result<()> {
    let path_str = path.to_string_lossy();
    let c_path = CString::new(path_str.as_ref())?;
    unsafe {
        let err_ptr = dw_set_wallpaper_all_screens(c_path.as_ptr());
        if !err_ptr.is_null() {
            let msg = CStr::from_ptr(err_ptr).to_string_lossy().into_owned();
            dw_free_c_string(err_ptr);
            return Err(anyhow!(msg));
        }
    }
    Ok(())
}

pub fn prepare_tray_environment() {}

pub fn set_dock_visible(visible: bool) {
    unsafe {
        dw_set_dock_visible(visible);
    }
}

pub fn open_directory(path: &Path) {
    let _ = std::process::Command::new("open").arg(path).spawn();
}

pub fn reveal_file(path: &Path) {
    let _ = std::process::Command::new("open")
        .arg("-R")
        .arg(path)
        .spawn();
}
