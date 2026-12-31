mod render;

use crate::service::AppService;
use crate::ui::image_decode::decode_display_image;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{Theme, WindowExt as _};
use gpui_kit::{Context, RenderImage, Subscription, Window};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;

const MAX_PREVIEW_CACHE: usize = 4;
const PREVIEW_MAX_WIDTH: u32 = 1920;
const PREVIEW_MAX_HEIGHT: u32 = 1200;

#[derive(Clone)]
pub struct PreviewRequest {
    pub apply_url: String,
    pub caption: String,
    pub thumb_path: Option<PathBuf>,
    pub original_path: Option<PathBuf>,
}

#[derive(Clone)]
pub struct PreviewSession {
    pub items: Vec<PreviewRequest>,
    pub index: usize,
}

impl PreviewSession {
    pub fn single(req: PreviewRequest) -> Self {
        Self {
            items: vec![req],
            index: 0,
        }
    }
}

pub struct PreviewView {
    pub(super) service: AppService,
    pub(super) items: Vec<PreviewRequest>,
    pub(super) index: usize,
    pub(super) load_gen: u64,
    pub(super) thumb_path: Option<PathBuf>,
    pub(super) full_image: Option<Arc<RenderImage>>,
    decoded_cache: HashMap<String, Arc<RenderImage>>,
    decoded_order: VecDeque<String>,
    pub(super) loading_full: bool,
    pub(super) applying: bool,
    _appearance_sub: Subscription,
}

impl PreviewView {
    pub fn new(
        service: AppService,
        session: PreviewSession,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Theme::sync_system_appearance(Some(window), cx);
        let appearance_sub = cx.observe_window_appearance(window, |_, window, cx| {
            Theme::sync_system_appearance(Some(window), cx);
            cx.notify();
        });

        let mut view = Self {
            service,
            items: Vec::new(),
            index: 0,
            load_gen: 0,
            thumb_path: None,
            full_image: None,
            decoded_cache: HashMap::new(),
            decoded_order: VecDeque::new(),
            loading_full: false,
            applying: false,
            _appearance_sub: appearance_sub,
        };
        view.set_session(session, cx);
        view
    }

    pub fn set_session(&mut self, session: PreviewSession, cx: &mut Context<Self>) {
        self.items = session.items;
        self.index = if self.items.is_empty() {
            0
        } else {
            session.index.min(self.items.len() - 1)
        };
        self.load_current(cx);
    }

    pub(super) fn current(&self) -> Option<&PreviewRequest> {
        self.items.get(self.index)
    }

    pub(super) fn prev(&mut self, cx: &mut Context<Self>) {
        if self.items.len() <= 1 {
            return;
        }
        self.index = if self.index == 0 {
            self.items.len() - 1
        } else {
            self.index - 1
        };
        self.load_current(cx);
    }

    pub(super) fn next(&mut self, cx: &mut Context<Self>) {
        if self.items.len() <= 1 {
            return;
        }
        self.index = (self.index + 1) % self.items.len();
        self.load_current(cx);
    }

    fn load_current(&mut self, cx: &mut Context<Self>) {
        self.applying = false;
        self.load_gen = self.load_gen.wrapping_add(1);
        let generation = self.load_gen;

        let Some(req) = self.current().cloned() else {
            self.thumb_path = None;
            self.full_image = None;
            self.loading_full = false;
            cx.notify();
            return;
        };

        // Keep thumbnail immediately visible underneath while HD decodes/downloads
        self.thumb_path = req.thumb_path.clone();

        // 1. In-memory decoded cache hit -> 0ms instant switch, zero loading
        if let Some(cached_img) = self.decoded_cache.get(&req.apply_url).cloned() {
            self.full_image = Some(cached_img);
            self.loading_full = false;
            cx.notify();
            return;
        }

        self.full_image = None;

        let local_orig = req
            .original_path
            .filter(|p| p.is_file())
            .or_else(|| self.service.cached_original_path(&req.apply_url));

        if local_orig.is_none() && req.apply_url.trim().is_empty() {
            self.loading_full = false;
            cx.notify();
            return;
        }

        // 2. Only show loading veil/spinner when a network download is required
        self.loading_full = local_orig.is_none();
        cx.notify();

        let target_url = req.apply_url;
        let service = self.service.clone();

        cx.spawn(async move |this, cx| {
            let svc_bg = service.clone();
            let url_bg = target_url.clone();
            let decoded = service
                .spawn_bg(async move {
                    let path = if let Some(p) = local_orig {
                        p
                    } else {
                        svc_bg.resolve_original(&url_bg).await?
                    };
                    tokio::task::spawn_blocking(move || {
                        decode_display_image(&path, PREVIEW_MAX_WIDTH, PREVIEW_MAX_HEIGHT)
                    })
                    .await?
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                if let Ok(Ok(render_img)) = decoded {
                    // Keep a small bounded FIFO cache of decoded previews to cap RAM usage
                    if !view.decoded_cache.contains_key(&target_url) {
                        while view.decoded_order.len() >= MAX_PREVIEW_CACHE {
                            if let Some(oldest) = view.decoded_order.pop_front() {
                                view.decoded_cache.remove(&oldest);
                            }
                        }
                        view.decoded_order.push_back(target_url.clone());
                    }
                    view.decoded_cache
                        .insert(target_url.clone(), render_img.clone());

                    if view.load_gen == generation {
                        view.loading_full = false;
                        view.full_image = Some(render_img);
                        cx.notify();
                    }
                } else if view.load_gen == generation {
                    view.loading_full = false;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn apply_wallpaper(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(url) = self.current().map(|r| r.apply_url.clone()) else {
            return;
        };
        if url.trim().is_empty() || self.applying {
            return;
        }
        self.applying = true;
        cx.notify();

        let service = self.service.clone();
        cx.spawn_in(window, async move |this, cx| {
            let url_bg = url.clone();
            let svc_bg = service.clone();
            let res = service
                .spawn_bg(async move { svc_bg.apply_wallpaper_now(url_bg).await })
                .await;

            let _ = this.update_in(cx, |view, window, cx| {
                view.applying = false;
                match res {
                    Ok(Ok(())) => {
                        window.push_notification(Notification::success("壁纸设置成功"), cx);
                    }
                    Ok(Err(err)) => {
                        window.push_notification(
                            Notification::error(format!("设置壁纸失败: {err}")),
                            cx,
                        );
                    }
                    Err(err) => {
                        window.push_notification(
                            Notification::error(format!("任务异常: {err}")),
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
