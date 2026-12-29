/// Puts the icon, the name and a description into the Windows program. Used by build.rs.
pub fn describe(name: &str, about: &str) {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if std::env::var("CARGO_CFG_TARGET_POINTER_WIDTH").as_deref() == Ok("32") {
        // 4 GB of addresses instead of 2 on 64-bit Windows.
        println!("cargo:rustc-link-arg-bins=/LARGEADDRESSAWARE");
    }
    let mut r = winresource::WindowsResource::new();
    r.set_icon("assets/icon.ico").set("ProductName", name).set("FileDescription", about);
    // The icon needs the Windows SDK; the program works without it.
    if let Err(e) = r.compile() {
        println!("cargo:warning=no icon in the program: {e}");
    }
}
