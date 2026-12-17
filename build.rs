fn main() {
    println!("cargo:rerun-if-changed=assets/gads.ico");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("assets/gads.ico").set("ProductName", "Gads").set("FileDescription", "Gads desktop dock");
    r.compile().unwrap();
}
