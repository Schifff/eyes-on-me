//! Gives the program file its picture and its name. They are made by `cargo test pack_resources -- --ignored`.

fn main() {
    let file = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default()).join("model/eyes-on-me.res");
    println!("cargo:rerun-if-changed={}", file.display());
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") {
        println!("cargo:rustc-link-arg-bins={}", file.display());
    }
}
