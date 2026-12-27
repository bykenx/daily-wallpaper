use crate::service::AppService;
use crate::settings::Settings;
use crate::ui::pages::{compute_gallery_columns, render_gallery_grid, GalleryEntry};
use crate::ui::preview_window::PreviewRequest;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::WindowExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Window};
use std::collections::HashMap;
use std::rc::Rc;

pub struct LocalPage {
    service: AppService,
    settings: Settings,
    items: Vec<GalleryEntry>,
    page: usize,
    end: bool,
    loading: bool,
    loaded_once: bool,
    applying_urls: HashMap<String, bool>,
}

impl LocalPage {
    pub fn new(service: AppService) -> Self {
        let settings = service.settings();
        Self {
            service,
            settings,
            items: Vec::new(),
            page: 0,
            end: false,
            loading: false,
            loaded_once: false,
            applying_urls: HashMap::new(),
        }
    }

    pub fn is_loading(&self) -> bool {
        self.loading
    }

    pub fn loaded_count(&self) -> usize {
        self.items.len()
    }

    pub fn ensure_loaded(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.loaded_once && !self.loading {
            self.load_next(window, cx);
        }
    }

    pub fn on_settings_updated(&mut self, settings: Settings, cx: &mut Context<Self>) {
        self.settings = settings;
        cx.notify();
    }

    pub fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.items.clear();
        self.page = 0;
        self.end = false;
        self.loaded_once = false;
        self.load_next(window, cx);
    }

    pub fn load_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.loading || self.end {
            return;
        }
        self.loading = true;
        cx.notify();

        let page = self.page;
        let limit = 12;
        let service = self.service.clone();

        cx.spawn_in(window, async move |this, cx| {
            let res = service
                .spawn_bg({
                    let service = service.clone();
                    async move { service.list_local(page, limit).await }
                })
                .await;

            match res {
                Ok(Ok(records)) => {
                    let end = records.len() < limit;
                    let mut pending_thumbs = Vec::new();
                    let entries: Vec<GalleryEntry> = records
                        .into_iter()
                        .enumerate()
                        .map(|(idx, item)| {
                            let id = format!("local-{page}-{idx}");
                            if item.cached_thumb.is_none() {
                                pending_thumbs.push((id.clone(), item.original_path.clone()));
                            }
                            GalleryEntry {
                                id,
                                apply_url: item.url,
                                preview_url: String::new(),
                                caption: String::new(),
                                thumb_path: item.cached_thumb,
                                original_path: Some(item.original_path),
                            }
                        })
                        .collect();

                    let _ = this.update(cx, |view, cx| {
                        view.items.extend(entries);
                        view.page = page + 1;
                        view.end = end;
                        view.loading = false;
                        view.loaded_once = true;
                        cx.notify();
                    });

                    for (entry_id, orig_path) in pending_thumbs {
                        let svc = service.clone();
                        let this_card = this.clone();
                        cx.spawn(async move |cx| {
                            let svc_inner = svc.clone();
                            let thumb_res = svc
                                .spawn_bg(async move {
                                    svc_inner.ensure_local_thumbnail(orig_path).await
                                })
                                .await;
                            if let Ok(Ok(path)) = thumb_res {
                                let _ = this_card.update(cx, |view, cx| {
                                    if let Some(entry) =
                                        view.items.iter_mut().find(|e| e.id == entry_id)
                                    {
                                        entry.thumb_path = Some(path);
                                        cx.notify();
                                    }
                                });
                            }
                        })
                        .detach();
                    }
                }
                Ok(Err(err)) => {
                    let msg = format!("读取本地图片失败: {err}");
                    let _ = this.update_in(cx, |view, window, cx| {
                        view.loading = false;
                        view.loaded_once = true;
                        window.push_notification(Notification::error(msg), cx);
                        cx.notify();
                    });
                }
                Err(err) => {
                    let msg = format!("任务异常: {err}");
                    let _ = this.update_in(cx, |view, window, cx| {
                        view.loading = false;
                        window.push_notification(Notification::error(msg), cx);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn apply_wallpaper(&mut self, url: String, window: &mut Window, cx: &mut Context<Self>) {
        if url.trim().is_empty() || self.applying_urls.get(&url).copied().unwrap_or(false) {
            return;
        }
        self.applying_urls.insert(url.clone(), true);
        cx.notify();

        let service = self.service.clone();
        cx.spawn_in(window, async move |this, cx| {
            let url_bg = url.clone();
            let res = service
                .spawn_bg({
                    let service = service.clone();
                    async move { service.apply_wallpaper_now(url_bg).await }
                })
                .await;

            let _ = this.update_in(cx, |view, window, cx| {
                view.applying_urls.remove(&url);
                match res {
                    Ok(Ok(())) => {
                        view.settings = view.service.settings();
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

impl Render for LocalPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let columns = compute_gallery_columns(window);
        let entity = cx.entity().clone();
        let entity_more = entity.clone();

        render_gallery_grid(
            &self.items,
            &self.settings.current_image,
            &self.applying_urls,
            columns,
            "暂无本地缓存图片，先在「今日精选」或「在线图库」中浏览吧",
            self.loading,
            self.end,
            "load-more-local",
            |entry| {
                let req = PreviewRequest {
                    apply_url: entry.apply_url.clone(),
                    caption: entry.caption.clone(),
                    thumb_path: entry.thumb_path.clone(),
                    original_path: entry.original_path.clone(),
                };
                Rc::new(move |_, cx| {
                    crate::ui::open_preview_window(req.clone(), cx);
                })
            },
            move |entry| {
                let url = entry.apply_url.clone();
                let entity = entity.clone();
                Rc::new(move |window, cx| {
                    let u = url.clone();
                    entity.update(cx, |this, cx| {
                        this.apply_wallpaper(u, window, cx);
                    });
                })
            },
            Rc::new(move |window: &mut Window, cx: &mut App| {
                entity_more.update(cx, |this, cx| {
                    this.load_next(window, cx);
                });
            }),
        )
    }
}
