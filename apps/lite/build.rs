fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return Ok(());
    }
    for file in ["app.rc", "app.manifest", "assets/icon.ico"] {
        println!("cargo::rerun-if-changed={file}");
    }
    let part = |name: &str| std::env::var(format!("CARGO_PKG_VERSION_{name}"));
    let numbers = format!("{},{},{},0", part("MAJOR")?, part("MINOR")?, part("PATCH")?);
    let macros = [
        format!("VERSION_NUMBERS={numbers}"),
        format!("VERSION_TEXT=\"{}\"", std::env::var("CARGO_PKG_VERSION")?),
    ];
    embed_resource::compile("app.rc", &macros).manifest_required()?;
    Ok(())
}
