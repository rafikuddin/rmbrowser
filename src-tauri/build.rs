fn main() {
    // Record which commit and repository this build was made from (GitHub Actions sets both).
    // Passing them through the build script makes cargo rebuild whenever they change, even when
    // an older build is restored from the cache.
    for (var, out) in [("GITHUB_SHA", "RMB_COMMIT"), ("GITHUB_REPOSITORY", "RMB_REPO")] {
        println!("cargo:rerun-if-env-changed={var}");
        println!("cargo:rustc-env={out}={}", std::env::var(var).unwrap_or_default());
    }
    tauri_build::build()
}
