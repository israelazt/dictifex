//! Puts the icon and the version information into `dictifex.exe`.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    // The build script runs on the host; only a Windows target gets resources.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("assets/icon.ico")
        .set("ProductName", "Dictifex")
        // The name Windows shows for the program (Task Manager).
        .set("FileDescription", "Dictifex")
        .set("LegalCopyright", "MIT License");
    // Without the Windows SDK's resource compiler the program still builds,
    // only with no icon: a contributor should not be blocked by that.
    if let Err(e) = resource.compile() {
        println!("cargo:warning=could not embed the icon: {e}");
    }
}
