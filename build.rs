fn main() {
    println!("cargo:rerun-if-changed=assets/app-icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app-icon.ico")
            .set("ProductName", "VT Tag & Rename")
            .set("FileDescription", "VT Tag & Rename - Music Tag Editor & File Organizer")
            .set("CompanyName", "VPP Dang Ngoan")
            .set("LegalCopyright", "Vong Tinh Tan Nhan - http://vppdangngoan.shop");
        res.compile()
            .expect("failed to embed the Windows application icon");
    }
}
