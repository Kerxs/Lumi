fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../../assets/lumi.ico")
            .set("FileDescription", "Lumi 课光 安装程序")
            .set("ProductName", "Lumi 课光")
            .set("LegalCopyright", "GPL-3.0")
            // asInvoker: a program named "*Setup*" without it gets an administrator prompt
            // (Windows installer detection); this one installs per user.
            .set_manifest(include_str!("setup.manifest"));
        res.compile().expect("windows resources");
    }
}
