//! Gives the program its icon and its name in the properties of the file.
fn main() {
    println!("cargo::rerun-if-changed=../../packaging/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut about = winresource::WindowsResource::new();
    about
        .set_icon("../../packaging/icon.ico")
        .set("ProductName", "NekoSlime")
        .set("FileDescription", "NekoSlime")
        .set("CompanyName", "Caliginous")
        .set("LegalCopyright", "Caliginous");
    if let Err(e) = about.compile() {
        println!("cargo::warning=the program stays without an icon: {e}");
    }
}
