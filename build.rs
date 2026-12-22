fn main() {
    println!("cargo:rerun-if-changed=assets/app.manifest");

    #[cfg(target_os = "windows")]
    {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("assets/app.ico");
        // GNU 工具链会自动链接 default-manifest.o；winit 已在运行时启用 PerMonitorV2 DPI，
        // 再嵌入自定义 manifest 会产生重复资源，因此仅在非 GNU 目标显式写入。
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("gnu") {
            resource.set_manifest_file("assets/app.manifest");
        }
        resource.set("ProductName", "热橙");
        resource.set("FileDescription", "热橙 - Windows 无线热点与文件互传工具");
        resource.set("LegalCopyright", "Copyright (c) 2026");
        if let Err(error) = resource.compile() {
            println!("cargo:warning=failed to compile Windows resources: {error}");
        }
    }
}
