//! Gives the Windows program its icon and its name in Explorer and Task Manager.

fn main() {
    println!("cargo::rerun-if-changed=tete.ico");
    println!("cargo::rerun-if-env-changed=WINDRES");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("tete.ico")
        .set("ProductName", "Tê Tê")
        .set("FileDescription", "Tê Tê")
        .set("LegalCopyright", "GPL-3.0");
    // The program works without them, so a missing resource compiler is no
    // reason to fail.
    if let Err(error) = resource.compile() {
        println!("cargo::warning=built without an icon: {error}");
    }
}
