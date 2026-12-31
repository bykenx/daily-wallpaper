#!/usr/bin/env python3
"""Cross-platform build script for daily-wallpaper (GPUI / Rust)."""

from __future__ import annotations

import argparse
import platform
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent
ASSETS_DIR = ROOT / "assets"
DIST_DIR = ROOT / "dist"
APP_NAME = "Daily Wallpaper"
BUNDLE_NAME = "com.bykenx.daily-wallpaper"
EXEC_NAME = "daily_wallpaper"
APP_ICON_SIZES = [
    ("16", "16x16"),
    ("32", "16x16@2x"),
    ("32", "32x32"),
    ("64", "32x32@2x"),
    ("128", "128x128"),
    ("256", "128x128@2x"),
    ("256", "256x256"),
    ("512", "256x256@2x"),
    ("512", "512x512"),
    ("1024", "512x512@2x"),
]

MACOS_TARGETS = {
    "arm64": "aarch64-apple-darwin",
    "amd64": "x86_64-apple-darwin",
}


def run(command: list[str], *, cwd: Path = ROOT) -> None:
    print("+", " ".join(command))
    subprocess.run(command, cwd=cwd, check=True)


def require(command: str) -> str:
    path = shutil.which(command)
    if path is None:
        raise SystemExit(f"Missing required command: {command}")
    return path


def version() -> str:
    cargo_toml = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    return str(cargo_toml["package"]["version"]).strip()


def clean_dist() -> None:
    if DIST_DIR.exists():
        shutil.rmtree(DIST_DIR)
    DIST_DIR.mkdir(parents=True)


def cargo_build_release(target: str | None = None) -> Path:
    command = ["cargo", "build", "--release"]
    if target:
        command.extend(["--target", target])
    run(command)

    exe_suffix = ".exe" if current_platform() == "windows" else ""
    if target:
        return ROOT / "target" / target / "release" / f"{EXEC_NAME}{exe_suffix}"
    return ROOT / "target" / "release" / f"{EXEC_NAME}{exe_suffix}"


def archive(source: Path, output: Path) -> None:
    if shutil.which("7z"):
        if output.exists():
            output.unlink()
        run(["7z", "a", str(output), source.name], cwd=source.parent)
    else:
        zip_output = output.with_suffix(".zip")
        if zip_output.exists():
            zip_output.unlink()
        shutil.make_archive(str(zip_output.with_suffix("")), "zip", source.parent, source.name)


def plist_template(app_version: str) -> str:
    return f"""<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
\t<key>CFBundleExecutable</key>
\t<string>{EXEC_NAME}</string>
\t<key>CFBundleIconFile</key>
\t<string>AppIcon.icns</string>
\t<key>CFBundleIdentifier</key>
\t<string>{BUNDLE_NAME}</string>
\t<key>CFBundleName</key>
\t<string>{APP_NAME}</string>
\t<key>CFBundlePackageType</key>
\t<string>APPL</string>
\t<key>CFBundleShortVersionString</key>
\t<string>{app_version}</string>
\t<key>CFBundleVersion</key>
\t<string>{app_version}</string>
\t<key>NSHighResolutionCapable</key>
\t<true/>
\t<key>LSUIElement</key>
\t<true/>
</dict>
</plist>
"""


def host_arch() -> str:
    machine = platform.machine().lower()
    if machine in ("arm64", "aarch64"):
        return "arm64"
    return "amd64"


def generate_macos_icns(resources_dir: Path) -> None:
    require("iconutil")
    iconset = resources_dir / "AppIcon.iconset"
    if iconset.exists():
        shutil.rmtree(iconset)
    iconset.mkdir(parents=True)

    svg_path = ASSETS_DIR / "AppIcon.svg"
    png_path = ASSETS_DIR / "AppIcon.png"

    if shutil.which("svg2png") and svg_path.exists():
        for size, label in APP_ICON_SIZES:
            run(
                [
                    "svg2png",
                    "-w",
                    size,
                    "-h",
                    size,
                    str(svg_path),
                    str(iconset / f"icon_{label}.png"),
                ]
            )
    elif shutil.which("rsvg-convert") and svg_path.exists():
        for size, label in APP_ICON_SIZES:
            run(
                [
                    "rsvg-convert",
                    "-w",
                    size,
                    "-h",
                    size,
                    str(svg_path),
                    "-o",
                    str(iconset / f"icon_{label}.png"),
                ]
            )
    elif shutil.which("sips") and png_path.exists():
        for size, label in APP_ICON_SIZES:
            run(
                [
                    "sips",
                    "-z",
                    size,
                    size,
                    str(png_path),
                    "--out",
                    str(iconset / f"icon_{label}.png"),
                ]
            )
    else:
        raise SystemExit(
            "Unable to generate AppIcon.icns: need svg2png/rsvg-convert with AppIcon.svg, "
            "or macOS sips with assets/AppIcon.png"
        )

    run(["iconutil", "-c", "icns", str(iconset)])
    shutil.rmtree(iconset)


def build_macos(arches: list[str]) -> None:
    require("codesign")
    clean_dist()
    app_version = version()

    for arch in arches:
        target = None if arch == host_arch() else MACOS_TARGETS[arch]
        built_bin = cargo_build_release(target)

        arch_dir = DIST_DIR / arch
        package_dir = arch_dir / f"{APP_NAME}.app"
        contents_dir = package_dir / "Contents"
        resources_dir = contents_dir / "Resources"
        executable_dir = contents_dir / "MacOS"
        resources_dir.mkdir(parents=True, exist_ok=True)
        executable_dir.mkdir(parents=True, exist_ok=True)

        (contents_dir / "Info.plist").write_text(plist_template(app_version))
        generate_macos_icns(resources_dir)

        executable = executable_dir / EXEC_NAME
        shutil.copy2(built_bin, executable)
        run(["codesign", "--force", "--sign", "-", str(executable)])
        run(["codesign", "--force", "--sign", "-", str(package_dir)])
        archive(package_dir, DIST_DIR / f"daily-wallpaper-mac-{arch}-v{app_version}.7z")


def build_linux(arch: str) -> None:
    clean_dist()
    app_version = version()
    built_bin = cargo_build_release()
    package_dir = DIST_DIR / "daily_wallpaper"
    package_dir.mkdir(parents=True, exist_ok=True)
    shutil.copy2(built_bin, package_dir / f"daily_wallpaper_linux_{arch}")
    archive(package_dir, DIST_DIR / f"daily-wallpaper-linux-{arch}-v{app_version}.7z")


def build_windows(arch: str) -> None:
    clean_dist()
    app_version = version()
    built_bin = cargo_build_release()
    package_dir = DIST_DIR / "daily_wallpaper"
    package_dir.mkdir(parents=True, exist_ok=True)
    shutil.copy2(built_bin, package_dir / "daily_wallpaper.exe")
    archive(package_dir, DIST_DIR / f"daily-wallpaper-windows-{arch}-v{app_version}.7z")


def current_platform() -> str:
    name = platform.system().lower()
    if name == "darwin":
        return "darwin"
    if name == "linux":
        return "linux"
    if name == "windows":
        return "windows"
    raise SystemExit(f"Unsupported platform: {platform.system()}")


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Build daily-wallpaper GPUI packages.")
    parser.add_argument(
        "--arch",
        choices=("amd64", "arm64", "host", "all"),
        default="host",
        help="target architecture (default: host)",
    )
    return parser.parse_args()


def main() -> None:
    require("cargo")
    args = parse_args()
    target = current_platform()
    if target == "darwin":
        if args.arch == "all":
            arches = ["amd64", "arm64"]
        elif args.arch == "host":
            arches = [host_arch()]
        else:
            arches = [args.arch]
        build_macos(arches)
    elif target == "linux":
        build_linux(host_arch() if args.arch in ("host", "all") else args.arch)
    elif target == "windows":
        build_windows(host_arch() if args.arch in ("host", "all") else args.arch)
    else:
        raise SystemExit(f"Unsupported platform: {target}")


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as exc:
        sys.exit(exc.returncode)
