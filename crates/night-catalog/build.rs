fn main() {
    println!("cargo:rerun-if-changed=assets/app-icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // FileVersion carries the build number as its fourth part.
        let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
        winresource::WindowsResource::new()
            .set_icon("assets/app-icon.ico")
            .set("FileVersion", &format!("{version}.1"))
            .set("ProductVersion", &version)
            .set("ProductName", "SFSymbols")
            .compile()
            .expect("failed to embed the SFSymbols app icon");
    }
}
