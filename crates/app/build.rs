fn main() {
    // Cargo only takes three-part versions, so a fourth part is written as build
    // metadata ("0.9.2+1"); the app shows and compares it as "0.9.2.1".
    let version = std::env::var("CARGO_PKG_VERSION").unwrap().replace('+', ".");
    println!("cargo:rustc-env=TELINHA_VERSION={version}");
    println!("cargo:rerun-if-changed=assets/brand.png");
    println!("cargo:rerun-if-changed=assets/app.rc");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let ico = out.join("brand.ico");
    image::open("assets/brand.png")
        .unwrap()
        .resize_exact(32, 32, image::imageops::FilterType::Triangle)
        .save_with_format(&ico, image::ImageFormat::Ico)
        .unwrap();
    let rc = out.join("icon.rc");
    std::fs::write(
        &rc,
        format!(
            "1 ICON \"{}\"\r\n{}",
            ico.display().to_string().replace('\\', "/"),
            include_str!("assets/app.rc")
        ),
    )
    .unwrap();
    embed_resource::compile(&rc, embed_resource::NONE)
        .manifest_optional()
        .unwrap();
}
