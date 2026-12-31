fn main() {
    println!("cargo:rerun-if-changed=web");
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon("web/icon.ico");
    resource.set("ProductName", "iPhone-posisjon");
    resource.set("FileDescription", "iPhone-posisjon");
    resource.compile().expect("kunne ikke legge inn ikonet");
}
