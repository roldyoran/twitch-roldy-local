fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if matches!(
        std::env::var("CARGO_CFG_TARGET_OS").as_deref(),
        Ok("windows")
    ) {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("assets/icon.ico");
        resource.set("ProductName", "Twitch Roldy Local");
        resource.set(
            "FileDescription",
            "Twitch Roldy Local - overlays locales para OBS sin navegador",
        );
        resource.set("OriginalFilename", "twitch-roldy-local.exe");
        resource.set("LegalCopyright", "MIT - roldyoran");
        resource
            .compile()
            .expect("no se pudo compilar el recurso de Windows");
    }
}
