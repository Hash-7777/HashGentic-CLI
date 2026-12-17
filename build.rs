fn main() {
    println!("cargo:rerun-if-env-changed=HASHGENTIC_BUNDLE_VOICES");
    println!("cargo:rustc-check-cfg=cfg(bundled_voices)");
    if let Some(path) = std::env::var_os("HASHGENTIC_BUNDLE_VOICES") {
        let root = std::path::absolute(&path).expect("missing narration data");
        println!("cargo:rustc-env=NARRATOR_DATA={}", root.display());
        println!("cargo:rustc-cfg=bundled_voices");
    }
}
