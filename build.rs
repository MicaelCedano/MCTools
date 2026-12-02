fn main() {
    println!("cargo:rerun-if-changed=logo.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("logo.ico");
        res.set("ProductName", "McTools");
        res.set("FileDescription", "McTools - Herramientas de IMEI y Etiquetas");
        res.set("CompanyName", "Micael Cedano");
        if let Err(e) = res.compile() {
            println!("cargo:warning=No se pudo incrustar el icono: {e}");
        }
    }
}
