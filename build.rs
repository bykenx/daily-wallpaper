fn main() {
    #[cfg(target_os = "macos")]
    {
        println!("cargo:rerun-if-changed=src/platform/macos.m");
        cc::Build::new()
            .file("src/platform/macos.m")
            .flag("-x")
            .flag("objective-c")
            .compile("daily_wallpaper_macos");

        for framework in [
            "Cocoa",
            "ServiceManagement",
            "CoreServices",
            "AppKit",
            "Foundation",
            "ApplicationServices",
        ] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }

    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=assets/AppIcon.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon_with_id("assets/AppIcon.ico", "1");
        res.set("ProductName", "Daily Wallpaper");
        res.set("FileDescription", "Daily Wallpaper");
        res.set("OriginalFilename", "daily_wallpaper.exe");
        res.set("InternalName", "daily_wallpaper");
        res.compile()
            .expect("failed to compile Windows resource file");
    }
}
