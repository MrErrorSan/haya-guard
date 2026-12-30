fn main() {
    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into());
    slint_build::compile_with_config("ui/app.slint", config).unwrap();

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/haya-guard.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/haya-guard.ico")
            .set("ProductName", "Haya Guard")
            .set("FileDescription", "Haya Guard");
        if let Err(e) = res.compile() {
            println!("cargo:warning=no icon in the exe: {e}");
        }
    }
}
