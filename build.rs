fn main() {
    println!("cargo:rerun-if-changed=src/guard.ico");
    println!("cargo:rerun-if-changed=app.manifest");
    winresource::WindowsResource::new()
        .set_icon("src/guard.ico")
        .set_manifest_file("app.manifest")
        .compile_for(env!("CARGO_PKG_NAME"))
        .expect("无法编译 Windows 资源");
}
