use crate::service::AppService;
use crate::settings::{FieldChanged, Settings};
use crate::ui::pages::{compute_gallery_columns, render_gallery_grid, GalleryEntry};
use crate::ui::preview_window::PreviewRequest;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::WindowExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Window};
use std::collections::HashMap;
use std::rc::Rc;

pub struct GalleryPage {
    service: AppService,
    settings: Settings,
    items: Vec<GalleryEntry>,
    page: usize,
    end: bool,
    loading: bool,
    loaded_once: bool,
    applying_urls: HashMap<String, bool>,
}

impl GalleryPage {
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

    pub fn ensure_loaded(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.loaded_once && !self.loading {
            self.load_next(window, cx);
        }
    }

    pub fn on_settings_updated(
        &mut self,
        settings: Settings,
        changed: FieldChanged,
        is_active: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settings = settings;
        if changed.contains(FieldChanged::CURRENT_SOURCE) {
            self.items.clear();
            self.page = 0;
            self.end = false;
            self.loaded_once = false;
            if is_active {
                self.load_next(window, cx);
            }
        }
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

        let next_page = self.page + 1;
        let service = self.service.clone();
        let quality_first = self.settings.quality_first;

        cx.spawn_in(window, async move |this, cx| {
            let res = service
                .spawn_bg({
                    let service = service.clone();
                    async move { service.fetch_archive(next_page, 9).await }
                })
                .await;

            match res {
                Ok(Ok(archive)) => {
                    let mut new_entries = Vec::with_capacity(archive.items.len());
                    for (idx, item) in archive.items.into_iter().enumerate() {
                        let apply_url = item.preferred_url(quality_first).to_string();
                        let preview_url = item.preview_url(quality_first).to_string();
                        new_entries.push(GalleryEntry {
                            id: format!("archive-{next_page}-{idx}"),
                            apply_url,
                            preview_url,
                            caption: item.display_caption(),
                            thumb_path: None,
                            original_path: None,
                        });
                    }

                    let fetch_list: Vec<(String, String)> = new_entries
                        .iter()
                        .map(|e| (e.id.clone(), e.preview_url.clone()))
                        .collect();

                    let _ = this.update(cx, |view, cx| {
                        view.items.extend(new_entries);
                        view.page = archive.current.max(next_page);
                        view.end = archive.end;
                        view.loading = false;
                        view.loaded_once = true;
                        cx.notify();
                    });

                    for (entry_id, url) in fetch_list {
                        if url.is_empty() {
                            continue;
                        }
                        let svc = service.clone();
                        let this_card = this.clone();
                        cx.spawn(async move |cx| {
                            let svc_inner = svc.clone();
                            let thumb_res = svc
                                .spawn_bg(async move { svc_inner.resolve_thumbnail(&url).await })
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
                    let msg = format!("获取在线图库失败: {err}");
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

impl Render for GalleryPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let columns = compute_gallery_columns(window);
        let entity = cx.entity().clone();
        let entity_more = entity.clone();

        render_gallery_grid(
            &self.items,
            &self.settings.current_image,
            &self.applying_urls,
            columns,
            "暂无历史推荐图片",
            self.loading,
            self.end,
            "load-more-archive",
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
