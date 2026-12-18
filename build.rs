fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("assets/icon.ico").set("ProductName", "Sidebar Dock").set("FileDescription", "Sidebar Dock");
    r.compile().unwrap();
}
