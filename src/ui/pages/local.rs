use crate::platform;
use crate::service::AppService;
use crate::settings::Settings;
use crate::ui::components::image_card::render_card_action_icon;
use crate::ui::pages::{
    compute_gallery_layout, entries_to_preview_session, render_gallery_grid, GalleryEntry,
    GridSelectionState,
};
use crate::ui::palette::AppPalette;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{IconName, WindowExt as _};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, PromptButton, PromptLevel, SharedString, Window};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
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
    select_mode: bool,
    selected_ids: HashSet<String>,
    batch_deleting: bool,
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
            select_mode: false,
            selected_ids: HashSet::new(),
            batch_deleting: false,
        }
    }

    pub fn is_loading(&self) -> bool {
        self.loading
    }

    pub fn loaded_count(&self) -> usize {
        self.items.len()
    }

    pub fn is_select_mode(&self) -> bool {
        self.select_mode
    }

    pub fn selected_count(&self) -> usize {
        self.selected_ids.len()
    }

    pub fn all_selected(&self) -> bool {
        !self.items.is_empty() && self.selected_ids.len() == self.items.len()
    }

    pub fn is_batch_deleting(&self) -> bool {
        self.batch_deleting
    }

    pub fn enter_select_mode(&mut self, cx: &mut Context<Self>) {
        if self.items.is_empty() {
            return;
        }
        self.select_mode = true;
        self.selected_ids.clear();
        cx.notify();
    }

    pub fn exit_select_mode(&mut self, cx: &mut Context<Self>) {
        if !self.select_mode && self.selected_ids.is_empty() {
            return;
        }
        self.select_mode = false;
        self.selected_ids.clear();
        cx.notify();
    }

    pub fn toggle_select_all(&mut self, cx: &mut Context<Self>) {
        if !self.select_mode {
            return;
        }
        if self.all_selected() {
            self.selected_ids.clear();
        } else {
            self.selected_ids = self.items.iter().map(|e| e.id.clone()).collect();
        }
        cx.notify();
    }

    fn toggle_select_item(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.selected_ids.remove(id) {
            self.selected_ids.insert(id.to_string());
        }
        cx.notify();
    }

    pub fn trigger_batch_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.batch_deleting || self.selected_ids.is_empty() {
            return;
        }
        let targets: Vec<(String, String, PathBuf)> = self
            .items
            .iter()
            .filter(|e| self.selected_ids.contains(&e.id))
            .filter_map(|e| {
                e.original_path
                    .clone()
                    .map(|p| (e.id.clone(), e.apply_url.clone(), p))
            })
            .collect();

        if targets.is_empty() {
            return;
        }

        let count = targets.len();
        let prompt = window.prompt(
            PromptLevel::Warning,
            &format!("删除选中的 {count} 张本地壁纸？"),
            Some("将移除这些壁纸的本地缓存文件，不影响在线图库。"),
            &[PromptButton::ok("删除"), PromptButton::cancel("取消")],
            cx,
        );

        let service = self.service.clone();
        cx.spawn_in(window, async move |this, cx| {
            if prompt.await != Ok(0) {
                return;
            }
            let _ = this.update(cx, |view, cx| {
                view.batch_deleting = true;
                cx.notify();
            });

            let svc_bg = service.clone();
            let res = service
                .spawn_bg(async move {
                    let mut removed_ids = HashSet::new();
                    for (id, url, orig) in targets {
                        if svc_bg.delete_local_wallpaper(url, orig).await.is_ok() {
                            removed_ids.insert(id);
                        }
                    }
                    removed_ids
                })
                .await;

            let _ = this.update_in(cx, |view, window, cx| {
                view.batch_deleting = false;
                match res {
                    Ok(removed_ids) => {
                        let removed = removed_ids.len();
                        view.items.retain(|e| !removed_ids.contains(&e.id));
                        view.selected_ids.retain(|id| !removed_ids.contains(id));
                        if view.items.is_empty() || view.selected_ids.is_empty() {
                            view.select_mode = false;
                        }
                        if removed > 0 {
                            window.push_notification(
                                Notification::success(format!("已删除 {removed} 张本地壁纸")),
                                cx,
                            );
                        }
                    }
                    Err(err) => {
                        window.push_notification(
                            Notification::error(format!("批量删除失败: {err}")),
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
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
        self.select_mode = false;
        self.selected_ids.clear();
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

    fn confirm_delete_wallpaper(
        &mut self,
        entry_id: String,
        url: String,
        original_path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let prompt = window.prompt(
            PromptLevel::Warning,
            "删除这张本地壁纸？",
            Some("将移除本地缓存文件，不影响在线图库。"),
            &[PromptButton::ok("删除"), PromptButton::cancel("取消")],
            cx,
        );
        let service = self.service.clone();
        cx.spawn_in(window, async move |this, cx| {
            if prompt.await != Ok(0) {
                return;
            }
            let svc_bg = service.clone();
            let res = service
                .spawn_bg(async move { svc_bg.delete_local_wallpaper(url, original_path).await })
                .await;

            let _ = this.update_in(cx, |view, window, cx| match res {
                Ok(Ok(())) => {
                    view.items.retain(|e| e.id != entry_id);
                    window.push_notification(Notification::success("已删除本地壁纸缓存"), cx);
                    cx.notify();
                }
                Ok(Err(err)) => {
                    window.push_notification(
                        Notification::error(format!("删除失败: {err}")),
                        cx,
                    );
                }
                Err(err) => {
                    window.push_notification(
                        Notification::error(format!("任务异常: {err}")),
                        cx,
                    );
                }
            });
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
        let palette = AppPalette::from_window(window);
        let layout = compute_gallery_layout(window);
        let entity = cx.entity().clone();
        let entity_del = entity.clone();
        let entity_select = entity.clone();
        let entity_more = entity.clone();
        let entries_snapshot = self.items.clone();
        let select_mode = self.select_mode;

        render_gallery_grid(
            &self.items,
            &self.settings.current_image,
            &self.applying_urls,
            Some(GridSelectionState {
                select_mode,
                selected_ids: &self.selected_ids,
            }),
            layout,
            palette,
            "暂无本地收藏",
            self.loading,
            self.end,
            "load-more-local",
            move |entry| {
                let mut btns = Vec::new();
                if let Some(orig) = entry.original_path.clone() {
                    let reveal_id = SharedString::from(format!("reveal-{}", entry.id));
                    let orig_reveal = orig.clone();
                    btns.push(render_card_action_icon(
                        reveal_id,
                        IconName::Folder,
                        "在访达中显示",
                        move |_, _| {
                            platform::reveal_file(&orig_reveal);
                        },
                    ));

                    let del_id = SharedString::from(format!("del-{}", entry.id));
                    let entry_id = entry.id.clone();
                    let url = entry.apply_url.clone();
                    let entity_del = entity_del.clone();
                    btns.push(render_card_action_icon(
                        del_id,
                        IconName::CircleX,
                        "删除本地缓存",
                        move |window, cx| {
                            let id = entry_id.clone();
                            let u = url.clone();
                            let p = orig.clone();
                            entity_del.update(cx, |this, cx| {
                                this.confirm_delete_wallpaper(id, u, p, window, cx);
                            });
                        },
                    ));
                }
                btns
            },
            move |idx| {
                if select_mode {
                    let entry_id = entries_snapshot[idx].id.clone();
                    let entity_select = entity_select.clone();
                    Rc::new(move |_, cx| {
                        let id = entry_id.clone();
                        entity_select.update(cx, |this, cx| {
                            this.toggle_select_item(&id, cx);
                        });
                    })
                } else {
                    let session = entries_to_preview_session(&entries_snapshot, idx);
                    Rc::new(move |_, cx| {
                        crate::ui::open_preview_window(session.clone(), cx);
                    })
                }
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
