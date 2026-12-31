use anyhow::{anyhow, Result};
use std::ffi::{c_void, CStr, CString};
use std::os::raw::c_char;
use std::path::Path;

type TrayCallback = extern "C" fn(*mut c_void);

unsafe extern "C" {
    fn dw_set_start_at_login(start_at_login: bool) -> bool;
    fn dw_set_wallpaper_all_screens(path: *const c_char) -> *mut c_char;
    fn dw_free_c_string(ptr: *mut c_char);
    fn dw_set_dock_visible(visible: bool);
    fn dw_init_tray_daemon();
    fn dw_run_tray_daemon(on_tick: TrayCallback, on_reopen: TrayCallback, ctx: *mut c_void);
    fn dw_stop_tray_daemon();
    fn dw_activate_pid(pid: i32) -> bool;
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

pub fn init_app_identity() {}

pub fn apply_app_icon_to_windows() {}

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

pub fn init_tray_daemon() {
    unsafe {
        dw_init_tray_daemon();
    }
}

pub fn run_tray_daemon<F, R>(on_tick: F, on_reopen: R)
where
    F: FnMut(),
    R: FnMut(),
{
    struct Context<F, R> {
        on_tick: F,
        on_reopen: R,
    }

    extern "C" fn trampoline_tick<F: FnMut(), R: FnMut()>(ptr: *mut c_void) {
        let ctx = unsafe { &mut *(ptr as *mut Context<F, R>) };
        (ctx.on_tick)();
    }

    extern "C" fn trampoline_reopen<F: FnMut(), R: FnMut()>(ptr: *mut c_void) {
        let ctx = unsafe { &mut *(ptr as *mut Context<F, R>) };
        (ctx.on_reopen)();
    }

    let mut ctx = Context { on_tick, on_reopen };
    let ptr = (&mut ctx as *mut Context<F, R>).cast::<c_void>();
    unsafe {
        dw_run_tray_daemon(
            trampoline_tick::<F, R>,
            trampoline_reopen::<F, R>,
            ptr,
        );
    }
}

pub fn stop_tray_daemon() {
    unsafe {
        dw_stop_tray_daemon();
    }
}

pub fn activate_pid(pid: u32) -> bool {
    unsafe { dw_activate_pid(pid as i32) }
}
