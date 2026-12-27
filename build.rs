fn main() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "macos" {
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
}
