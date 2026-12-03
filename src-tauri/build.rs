fn main() {
    #[cfg(windows)]
    {
        if std::env::var("RC").is_err() {
            let possible_paths = [
                r"C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\rc.exe",
                r"C:\Program Files (x86)\Windows Kits\10\bin\10.0.22621.0\x64\rc.exe",
                r"C:\Program Files (x86)\Windows Kits\10\bin\10.0.19041.0\x64\rc.exe",
            ];
            for p in &possible_paths {
                if std::path::Path::new(p).exists() {
                    std::env::set_var("RC", p);
                    break;
                }
            }
        }

        let bin_dir = std::path::Path::new("binaries");
        let sidecar = bin_dir.join("turboget-host-x86_64-pc-windows-msvc.exe");
        if !sidecar.exists() {
            let status = std::process::Command::new("cargo")
                .args(["build", "--release", "--manifest-path", "../native-host/Cargo.toml"])
                .status();
            if status.map(|s| s.success()).unwrap_or(false) {
                let _ = std::fs::create_dir_all(bin_dir);
                let _ = std::fs::copy("../native-host/target/release/turboget-host.exe", &sidecar);
            }
        }
    }
    tauri_build::build()
}
