//! Puts the icon and the name in the Windows program.

fn main() {
    println!("cargo:rerun-if-changed=icon/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        let mut it = winresource::WindowsResource::new();
        it.set_icon("icon/icon.ico").set("ProductName", "Zoomer").set("FileDescription", "Zoomer");
        if let Err(e) = it.compile() {
            // The game runs just as well without one.
            println!("cargo:warning=no icon: {e}");
        }
    }
}
