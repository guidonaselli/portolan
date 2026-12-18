fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/icon.ico");
        winresource::WindowsResource::new().set_icon("assets/icon.ico").set("ProductName", "Portolan").set("FileDescription", "Portolan").compile().expect("embed icon");
    }
}
