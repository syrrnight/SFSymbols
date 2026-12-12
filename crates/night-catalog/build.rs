fn main() {
    const BUILD_NUMBER: u16 = 2;
    println!("cargo:rerun-if-changed=assets/app-icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // FileVersion carries the build number as its fourth part.
        let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
        let file_version = [
            "CARGO_PKG_VERSION_MAJOR",
            "CARGO_PKG_VERSION_MINOR",
            "CARGO_PKG_VERSION_PATCH",
        ]
        .into_iter()
        .map(|component| {
            std::env::var(component)
                .unwrap()
                .parse::<u16>()
                .expect("Windows version fields must fit in 16 bits")
        })
        .chain([BUILD_NUMBER])
        .fold(0_u64, |version, part| (version << 16) | u64::from(part));
        winresource::WindowsResource::new()
            .set_icon("assets/app-icon.ico")
            .set_version_info(winresource::VersionInfo::FILEVERSION, file_version)
            .set("FileVersion", &format!("{version}.{BUILD_NUMBER}"))
            .set("ProductVersion", &version)
            .set("ProductName", "SFSymbols")
            .compile()
            .expect("failed to embed the SFSymbols app icon");
    }
}
