use anyhow::Result;
#[cfg(not(target_os = "macos"))]
use image::GenericImageView;
use std::sync::{mpsc, Arc, Mutex};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[cfg(not(target_os = "macos"))]
const ICON_PNG_BYTES: &[u8] = include_bytes!("../../assets/icon.png");

const MENU_OPEN_ID: &str = "open_window";
const MENU_AUTOSTART_ID: &str = "toggle_autostart";
const MENU_AUTO_UPDATE_ID: &str = "toggle_auto_update";
const MENU_REFRESH_NOW_ID: &str = "refresh_now";
const MENU_QUIT_ID: &str = "quit_app";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    OpenOrToggleWindow,
    OpenWindow,
    ToggleAutoStart,
    ToggleAutoUpdate,
    RefreshTodayNow,
    Quit,
}

pub struct TrayController {
    _tray: TrayIcon,
    autostart_item: CheckMenuItem,
    auto_update_item: CheckMenuItem,
}

impl TrayController {
    pub fn new(
        auto_run_at_boot: bool,
        auto_update: bool,
    ) -> Result<(Self, mpsc::Receiver<TrayCommand>)> {
        let (tx, rx) = mpsc::channel::<TrayCommand>();

        let open_item = MenuItem::with_id(MENU_OPEN_ID, "打开每日壁纸", true, None);
        let autostart_item = CheckMenuItem::with_id(
            MENU_AUTOSTART_ID,
            "开机自启",
            true,
            auto_run_at_boot,
            None,
        );
        let auto_update_item = CheckMenuItem::with_id(
            MENU_AUTO_UPDATE_ID,
            "每日一图（自动更新）",
            true,
            auto_update,
            None,
        );
        let refresh_item = MenuItem::with_id(MENU_REFRESH_NOW_ID, "立即更新今日壁纸", true, None);
        let quit_item = MenuItem::with_id(MENU_QUIT_ID, "退出", true, None);

        let menu = Menu::new();
        menu.append(&open_item)?;
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&autostart_item)?;
        menu.append(&auto_update_item)?;
        menu.append(&refresh_item)?;
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&quit_item)?;

        let icon = load_tray_icon()?;

        let builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("Daily Wallpaper — 每日壁纸");

        #[cfg(target_os = "macos")]
        let builder = builder.with_icon_templated(icon);

        #[cfg(not(target_os = "macos"))]
        let builder = builder.with_icon(icon);

        let tray = builder.build()?;

        // Forward left-click on tray icon to open/toggle main window
        let tx_click = Arc::new(Mutex::new(tx.clone()));
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                if let Ok(guard) = tx_click.lock() {
                    let _ = guard.send(TrayCommand::OpenOrToggleWindow);
                }
            }
        }));

        // Forward context menu item selections
        let tx_menu = Arc::new(Mutex::new(tx));
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            let id: &MenuId = event.id();
            let cmd = match id.as_ref() {
                MENU_OPEN_ID => Some(TrayCommand::OpenWindow),
                MENU_AUTOSTART_ID => Some(TrayCommand::ToggleAutoStart),
                MENU_AUTO_UPDATE_ID => Some(TrayCommand::ToggleAutoUpdate),
                MENU_REFRESH_NOW_ID => Some(TrayCommand::RefreshTodayNow),
                MENU_QUIT_ID => Some(TrayCommand::Quit),
                _ => None,
            };
            if let Some(cmd) = cmd {
                if let Ok(guard) = tx_menu.lock() {
                    let _ = guard.send(cmd);
                }
            }
        })));

        Ok((
            Self {
                _tray: tray,
                autostart_item,
                auto_update_item,
            },
            rx,
        ))
    }

    pub fn sync_checked(&self, auto_run_at_boot: bool, auto_update: bool) {
        self.autostart_item.set_checked(auto_run_at_boot);
        self.auto_update_item.set_checked(auto_update);
    }

    pub fn is_autostart_checked(&self) -> bool {
        self.autostart_item.is_checked()
    }

    pub fn is_auto_update_checked(&self) -> bool {
        self.auto_update_item.is_checked()
    }
}

fn load_tray_icon() -> Result<Icon> {
    #[cfg(target_os = "macos")]
    {
        // Render a crisp Retina (@2x) 36x28px icon with explicit scale_factor = 2.0
        // so macOS draws it at exact 18x14pt (1:1 Retina pixels, matching neighbor icons).
        let (w, h, raw) = render_macos_template_icon();
        return Ok(Icon::from_rgba_with_scale(raw, w, h, 2.0)?);
    }

    #[cfg(not(target_os = "macos"))]
    {
        let img = image::load_from_memory(ICON_PNG_BYTES)?;
        let (w, h) = img.dimensions();
        let raw = img.to_rgba8().into_raw();
        Ok(Icon::from_rgba(raw, w, h)?)
    }
}

#[cfg(target_os = "macos")]
fn render_macos_template_icon() -> (u32, u32, Vec<u8>) {
    const W: u32 = 36;
    const H: u32 = 28;
    const SAMPLES: usize = 4;

    let mut rgba = Vec::with_capacity((W * H * 4) as usize);

    for py in 0..H {
        for px in 0..W {
            let mut hits = 0.0f32;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let x = px as f32 + (sx as f32 + 0.5) / SAMPLES as f32;
                    let y = py as f32 + (sy as f32 + 0.5) / SAMPLES as f32;
                    if sample_wallpaper_glyph(x, y) {
                        hits += 1.0;
                    }
                }
            }
            let alpha = ((hits / (SAMPLES * SAMPLES) as f32) * 255.0)
                .round()
                .clamp(0.0, 255.0) as u8;
            rgba.extend_from_slice(&[0, 0, 0, alpha]);
        }
    }

    (W, H, rgba)
}

#[cfg(target_os = "macos")]
fn sample_wallpaper_glyph(x: f32, y: f32) -> bool {
    // 36x28px @2x = 18x14pt.
    // Rounded landscape frame: half-size (16.5, 12.5), corner radius 4.8px (2.4pt),
    // stroke 2.6px (1.3pt, matching Apple SF Symbols menu bar icons).
    let cx = 18.0;
    let cy = 14.0;
    let hx = 16.5;
    let hy = 12.5;
    let r = 4.8;
    let stroke = 2.6;

    let outer_sdf = sdf_rounded_rect(x - cx, y - cy, hx, hy, r);
    if outer_sdf > 0.0 {
        return false;
    }

    // Frame border ring
    let inner_sdf = sdf_rounded_rect(
        x - cx,
        y - cy,
        hx - stroke,
        hy - stroke,
        (r - stroke).max(1.2),
    );
    if inner_sdf >= 0.0 {
        return true;
    }

    // Sun dot in upper-right sky
    let sun_dx = x - 25.2;
    let sun_dy = y - 9.8;
    if sun_dx * sun_dx + sun_dy * sun_dy <= 2.2 * 2.2 {
        return true;
    }

    // Clean twin-peak mountain silhouette anchored to the bottom of the frame
    let p1 = 12.6 + ((x - 13.2).abs() * 1.15);
    let p2 = 16.2 + ((x - 23.6).abs() * 1.05);
    let ridge_y = smooth_min(p1, p2, 2.0);

    y >= ridge_y
}

#[cfg(target_os = "macos")]
fn sdf_rounded_rect(px: f32, py: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = px.abs() - (hx - r);
    let qy = py.abs() - (hy - r);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    outside + inside - r
}

#[cfg(target_os = "macos")]
fn smooth_min(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}
