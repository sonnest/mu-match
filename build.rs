//! Gắn icon, tên và số bản vào tệp exe.
fn main() {
    println!("cargo:rerun-if-changed=icon.ico");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("icon.ico").set("ProductName", "MU Match").set("FileDescription", "MU Match").set("OriginalFilename", "MU-Match.exe").set("LegalCopyright", "");
    r.compile().expect("không gắn được icon");
}
