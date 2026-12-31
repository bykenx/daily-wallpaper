use anyhow::{anyhow, Result};
use std::ffi::OsStr;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper, DWPOS_FILL};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER,
};

const SCHEDULED_TASK_NAME: &str = "DailyWallpaper_com.bykenx.daily-wallpaper";
const APP_USER_MODEL_ID: &str = "com.bykenx.daily-wallpaper";
const APP_ICON_RESOURCE_ID: usize = 1;
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Normalize path (strip `\\?\` verbatim prefix) and convert non-standard formats
/// (such as `.webp`) to standard JPEG so Windows Explorer persists the wallpaper across reboots.
fn prepare_windows_wallpaper_path(path: &Path) -> Result<PathBuf> {
    let abs = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let s = abs.to_string_lossy();
    let clean = PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(&s));

    let ext = clean
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();

    if matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "bmp") {
        return Ok(clean);
    }

    let stem = clean
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("wallpaper");
    let converted = clean.with_file_name(format!("{stem}_win.jpg"));
    if !converted.is_file() {
        let img = image::open(&clean)?;
        img.to_rgb8().save(&converted)?;
    }
    Ok(converted)
}

struct ComGuard(bool);

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

fn set_wallpaper_via_com(path: &Path) -> Result<()> {
    let wide = to_wide_null(&path.to_string_lossy());
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let should_uninit = if hr.is_ok() {
            true
        } else if hr == RPC_E_CHANGED_MODE {
            false
        } else {
            return Err(anyhow!("CoInitializeEx failed: {hr:?}"));
        };
        let _guard = ComGuard(should_uninit);

        let desktop: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)
            .map_err(|e| anyhow!("CoCreateInstance(DesktopWallpaper) failed: {e}"))?;

        let _ = desktop.SetPosition(DWPOS_FILL);
        desktop
            .SetWallpaper(PCWSTR::null(), PCWSTR(wide.as_ptr()))
            .map_err(|e| anyhow!("IDesktopWallpaper::SetWallpaper failed: {e}"))?;
    }
    Ok(())
}

fn set_wallpaper_via_spi(path: &Path) -> Result<()> {
    let wide = to_wide_null(&path.to_string_lossy());
    unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(wide.as_ptr() as *mut _),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
        .map_err(|e| anyhow!("SystemParametersInfoW failed: {e}"))?;
    }
    Ok(())
}

pub fn set_wallpaper(path: &Path) -> Result<()> {
    let effective = prepare_windows_wallpaper_path(path)?;
    if let Err(err) = set_wallpaper_via_com(&effective) {
        tracing::warn!("IDesktopWallpaper 失败，回退至 SystemParametersInfoW: {err}");
        set_wallpaper_via_spi(&effective)?;
    }
    Ok(())
}

pub fn set_start_at_login(start_at_login: bool) -> bool {
    if start_at_login {
        let Ok(exe) = resolved_executable() else {
            tracing::warn!("[autostart] could not resolve executable");
            return false;
        };
        if let Err(err) = create_scheduled_task(&exe) {
            tracing::warn!("[autostart] enable failed: {err}");
            return false;
        }
        return true;
    }

    if !scheduled_task_exists() {
        return true;
    }
    if let Err(err) = delete_scheduled_task() {
        tracing::warn!("[autostart] disable failed: {err}");
        return false;
    }
    true
}

pub fn prepare_tray_environment() {
    if shell_tray_ready() {
        std::thread::sleep(Duration::from_millis(500));
        return;
    }

    tracing::info!("[tray] waiting for Windows shell to initialize...");
    let deadline = Instant::now() + Duration::from_secs(120);
    while Instant::now() < deadline {
        if shell_tray_ready() {
            std::thread::sleep(Duration::from_secs(3));
            tracing::info!("[tray] Windows shell is ready");
            return;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    tracing::warn!("[tray] Windows shell wait timed out, continuing anyway");
}

pub fn set_dock_visible(_visible: bool) {}

pub fn init_app_identity() {
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;

    let app_id = to_wide_null(APP_USER_MODEL_ID);
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(PCWSTR(app_id.as_ptr()));
    }
}

pub fn apply_app_icon_to_windows() {
    use windows::Win32::Foundation::{BOOL, HANDLE, HINSTANCE, HWND, LPARAM, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetSystemMetrics, GetWindowThreadProcessId, LoadImageW, SendMessageW,
        ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_SHARED, SM_CXICON, SM_CXSMICON, SM_CYICON,
        SM_CYSMICON, WM_SETICON,
    };

    let Ok(hmodule) = (unsafe { GetModuleHandleW(PCWSTR::null()) }) else {
        return;
    };
    let hinst = HINSTANCE(hmodule.0);
    let icon_res = PCWSTR(APP_ICON_RESOURCE_ID as *const u16);

    let big_icon = unsafe {
        LoadImageW(
            hinst,
            icon_res,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXICON),
            GetSystemMetrics(SM_CYICON),
            LR_SHARED,
        )
    }
    .ok();
    let small_icon = unsafe {
        LoadImageW(
            hinst,
            icon_res,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_SHARED,
        )
    }
    .ok();

    if big_icon.is_none() && small_icon.is_none() {
        return;
    }

    struct IconState {
        pid: u32,
        big_icon: Option<HANDLE>,
        small_icon: Option<HANDLE>,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let state = unsafe { &*(lparam.0 as *const IconState) };
        let mut win_pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut win_pid));
        }
        if win_pid == state.pid {
            if let Some(icon) = state.big_icon {
                unsafe {
                    SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(icon.0 as isize));
                }
            }
            if let Some(icon) = state.small_icon {
                unsafe {
                    SendMessageW(
                        hwnd,
                        WM_SETICON,
                        WPARAM(ICON_SMALL as usize),
                        LPARAM(icon.0 as isize),
                    );
                }
            }
        }
        BOOL(1)
    }

    let state = IconState {
        pid: unsafe { GetCurrentProcessId() },
        big_icon,
        small_icon,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&state as *const IconState as isize));
    }
}

pub fn open_directory(path: &Path) {
    let _ = Command::new("explorer").arg(path).spawn();
}

pub fn reveal_file(path: &Path) {
    let arg = format!("/select,{}", path.display());
    let _ = Command::new("explorer").arg(arg).spawn();
}

static TRAY_RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn init_tray_daemon() {}

pub fn run_tray_daemon<F, R>(mut on_tick: F, _on_reopen: R)
where
    F: FnMut(),
    R: FnMut(),
{
    use std::sync::atomic::Ordering;
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE,
    };

    TRAY_RUNNING.store(true, Ordering::SeqCst);
    let mut msg = MSG::default();
    while TRAY_RUNNING.load(Ordering::SeqCst) {
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        on_tick();
        std::thread::sleep(Duration::from_millis(120));
    }
}

pub fn stop_tray_daemon() {
    TRAY_RUNNING.store(false, std::sync::atomic::Ordering::SeqCst);
}

pub fn activate_pid(pid: u32) -> bool {
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetForegroundWindow,
        ShowWindow, SW_RESTORE,
    };

    struct SearchState {
        pid: u32,
        found: Option<HWND>,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let state = unsafe { &mut *(lparam.0 as *mut SearchState) };
        let mut win_pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut win_pid));
        }
        if win_pid == state.pid && unsafe { IsWindowVisible(hwnd).as_bool() } {
            state.found = Some(hwnd);
            return BOOL(0);
        }
        BOOL(1)
    }

    let mut state = SearchState { pid, found: None };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut state as *mut SearchState as isize));
    }

    let Some(hwnd) = state.found else {
        return false;
    };

    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let _ = SetForegroundWindow(hwnd);
    }
    true
}

fn shell_tray_ready() -> bool {
    for class_name in ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"] {
        let wide = to_wide_null(class_name);
        let hwnd = unsafe { FindWindowW(PCWSTR(wide.as_ptr()), PCWSTR::null()) };
        if let Ok(h) = hwnd {
            if !h.0.is_null() {
                return true;
            }
        }
    }
    false
}

fn schtasks_exe() -> PathBuf {
    if let Ok(root) = std::env::var("SystemRoot").or_else(|_| std::env::var("windir")) {
        let p = PathBuf::from(root).join("System32").join("schtasks.exe");
        if p.is_file() {
            return p;
        }
    }
    PathBuf::from("schtasks.exe")
}

fn resolved_executable() -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    Ok(fs::canonicalize(&exe).unwrap_or(exe))
}

fn current_user_id() -> Result<String> {
    let domain = std::env::var("USERDOMAIN").unwrap_or_default();
    let user = std::env::var("USERNAME")?;
    if domain.is_empty() {
        Ok(user)
    } else {
        Ok(format!("{domain}\\{user}"))
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn scheduled_task_xml(exe: &Path, user_id: &str) -> String {
    let exe_str = xml_escape(&exe.to_string_lossy());
    let work_dir = xml_escape(&exe.parent().unwrap_or(Path::new(".")).to_string_lossy());
    let uid = xml_escape(user_id);
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Daily Wallpaper autostart</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <Delay>PT10S</Delay>
      <UserId>{uid}</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{uid}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>false</StartWhenAvailable>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <RunOnlyIfIdle>false</RunOnlyIfIdle>
    <WakeToRun>false</WakeToRun>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{exe_str}</Command>
      <Arguments>--background</Arguments>
      <WorkingDirectory>{work_dir}</WorkingDirectory>
    </Exec>
  </Actions>
</Task>"#
    )
}

fn write_utf16_xml(path: &Path, content: &str) -> Result<()> {
    let mut bytes = vec![0xFFu8, 0xFEu8];
    for unit in content.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    fs::write(path, bytes)?;
    Ok(())
}

fn run_schtasks(args: &[&str]) -> Result<()> {
    let output = Command::new(schtasks_exe())
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;
    if !output.status.success() {
        return Err(anyhow!("schtasks exited with {}", output.status));
    }
    Ok(())
}

fn scheduled_task_exists() -> bool {
    run_schtasks(&["/Query", "/TN", SCHEDULED_TASK_NAME, "/FO", "LIST"]).is_ok()
}

fn create_scheduled_task(exe: &Path) -> Result<()> {
    let user_id = current_user_id()?;
    let xml_path = std::env::temp_dir().join(format!("{SCHEDULED_TASK_NAME}.xml"));
    write_utf16_xml(&xml_path, &scheduled_task_xml(exe, &user_id))?;
    let xml_str = xml_path.to_string_lossy().into_owned();
    let res = run_schtasks(&["/Create", "/TN", SCHEDULED_TASK_NAME, "/XML", &xml_str, "/F"]);
    let _ = fs::remove_file(&xml_path);
    res
}

fn delete_scheduled_task() -> Result<()> {
    run_schtasks(&["/Delete", "/TN", SCHEDULED_TASK_NAME, "/F"])
}
