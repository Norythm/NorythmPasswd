fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/icon.ico");
            res.set("ProductName", "NorythmPasswd");
            res.set("FileDescription", "NorythmPasswd Encrypted Vault");
            if let Err(e) = res.compile() {
                println!("cargo:warning=failed to embed Windows icon resource: {e}");
            }
        }
    }
}
