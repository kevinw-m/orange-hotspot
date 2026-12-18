fn main() {
    println!("cargo:rerun-if-changed=assets/app.manifest");

    #[cfg(target_os = "windows")]
    {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("assets/app.ico");
        resource.set_manifest_file("assets/app.manifest");
        resource.set("ProductName", "热橙");
        resource.set("FileDescription", "热橙 - Windows 无线热点与文件互传工具");
        resource.set("LegalCopyright", "Copyright (c) 2026");
        if let Err(error) = resource.compile() {
            println!("cargo:warning=failed to compile Windows resources: {error}");
        }
    }
}
