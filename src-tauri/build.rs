fn main() {
    // macOS: JDK runtime 文件带 com.apple.provenance xattr，target/{debug,release}/agent
    // 下的旧副本会让 fs::copy 覆盖时报 Permission denied (os error 13)。
    // 每次 build 前删除旧副本，确保 tauri_build 从干净状态复制。
    #[cfg(target_os = "macos")]
    {
        if let Ok(manifest_dir) = std::env::var("CARGO_MANIFEST_DIR") {
            let target = std::path::Path::new(&manifest_dir).join("target");
            for profile in ["debug", "release"] {
                let stale = target.join(profile).join("agent");
                if stale.exists() {
                    eprintln!("[dsh-build] removing stale {}", stale.display());
                    if let Err(e) = std::fs::remove_dir_all(&stale) {
                        eprintln!("[dsh-build] remove failed: {}", e);
                    }
                }
            }
        }
    }

    tauri_build::build();
}
