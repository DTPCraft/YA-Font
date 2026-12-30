//! Windows: puts YA! Font's icon and name into YAFont.exe (Explorer, taskbar, installer).
//! macOS: puts a small Info.plist into the program itself (its __TEXT,__info_plist section), the
//! way command-line programs carry one, so the program run on its own (outside the app bundle, as
//! during development) is called YA! Font in the menu bar and has the app's id. In the app bundle
//! the bundle's own Info.plist (packaging/macos/Info.plist, the same name and id) is the one used.
fn main() {
    println!("cargo:rerun-if-changed=assets/icons/yafont.ico");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=BUILD.txt");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        // The version as people read it ("1.0") and the build's day and count as the number macOS
        // compares ("20261229.1" for the build A20261229-1 in BUILD.txt).
        let full = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
        let short = full.strip_suffix(".0").filter(|s| s.contains('.')).unwrap_or(&full).to_string();
        let build = std::fs::read_to_string("BUILD.txt").unwrap_or_default();
        let number = build.trim().get(1..).unwrap_or("").replace('-', ".");
        let number = if number.is_empty() { full.clone() } else { number };
        let (version, build_number) = (short, number);
        let plist = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n\
\t<key>CFBundleName</key>\n\t<string>YA! Font</string>\n\
\t<key>CFBundleDisplayName</key>\n\t<string>YA! Font</string>\n\
\t<key>CFBundleIdentifier</key>\n\t<string>app.yafont</string>\n\
\t<key>CFBundleShortVersionString</key>\n\t<string>{version}</string>\n\
\t<key>CFBundleVersion</key>\n\t<string>{build_number}</string>\n\
\t<key>CFBundleInfoDictionaryVersion</key>\n\t<string>6.0</string>\n\
</dict>\n</plist>\n"
        );
        if let Ok(out) = std::env::var("OUT_DIR") {
            let path = std::path::Path::new(&out).join("Info.plist");
            if std::fs::write(&path, plist).is_ok() {
                println!("cargo:rustc-link-arg-bins=-Wl,-sectcreate,__TEXT,__info_plist,{}", path.display());
            }
        }
    }
    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/icons/yafont.ico");
            res.set("ProductName", "YA! Font");
            res.set("FileDescription", "YA! Font");
            res.set("CompanyName", "YA! Font");
            if let Err(e) = res.compile() {
                println!("cargo:warning=icon not embedded: {e}");
            }
        }
    }
}
