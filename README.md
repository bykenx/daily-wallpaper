# daily-wallpaper

> 🐟 每天自动切换桌面壁纸（Rust + GPUI 原生桌面应用）

- [x] 原生 GPUI 桌面界面 + 系统托盘常驻（无本地 HTTP 端口占用）
- [x] 支持 Bing 每日壁纸、Windows 聚焦（Microsoft Spotlight）与 Wallhaven 16:9 精选壁纸源
- [x] 支持 macOS / Windows / Linux 桌面壁纸切换与开机自启
- [x] 每日定时自动切换与休眠/锁屏漏更自动补检
- [x] 100% 兼容旧版 `~/.daily-wallpaper/config.yml` 与 `app.db` 数据

## 托盘交互

- **左键点击托盘图标**：打开 / 切换主窗口
- **右键点击托盘图标**：打开快捷菜单（开机自启、每日一图、立即更新、退出）

## 截图

![](screenshot-1.png)

## 开发与构建

需要 Rust 工具链（`rustc >= 1.101`）：

```sh
# 开发运行
cargo run

# 后台静默启动（仅系统托盘）
cargo run -- --background

# 打包发布
python3 scripts/build.py
```

若你曾使用旧版本开启「开机自启」，升级后首次开启自启时会自动清理旧的会话登录项；若仍出现重复启动，可在「系统设置 → 通用 → 登录项与扩展」中移除多余的旧条目。
