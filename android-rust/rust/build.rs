// The version shown in Settings is the version of the whole browser (the APK takes the same one, see app/build.gradle).
fn main() {
    println!("cargo:rerun-if-changed=../../Cargo.toml");
    let text = std::fs::read_to_string("../../Cargo.toml").unwrap_or_default();
    let version = text.lines().find_map(|l| l.strip_prefix("version")?.trim_start().strip_prefix('='));
    if let Some(v) = version {
        println!("cargo:rustc-env=RM_VERSION={}", v.trim().trim_matches('"'));
    }
}
