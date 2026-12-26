fn main() {
    println!("cargo:rerun-if-changed=brand.ico");
    tauri_winres::WindowsResource::new()
        .set_icon("brand.ico")
        .set_manifest(r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
            <application xmlns="urn:schemas-microsoft-com:asm.v3">
              <windowsSettings>
                <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
                <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2, PerMonitor</dpiAwareness>
              </windowsSettings>
            </application>
          </assembly>"#)
        .set("ProductName", "洛雪音乐下载器")
        .set("FileDescription", "洛雪音乐下载器 Rust")
        .compile()
        .unwrap();
}
