// Linux sound uses ALSA. Many systems ship only the runtime library
// (libasound.so.2) without the developer link name (libasound.so), which the
// linker needs. If the link name is missing, point the linker at a symlink to
// the runtime library inside the build folder; nothing outside the project changes.
//
// On Windows (built with the MinGW toolchain) the app icon and version details are
// compiled into the .exe with windres, when windres is available.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        windows_icon();
        return;
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        return;
    }
    let dirs = ["/usr/lib64", "/usr/lib", "/usr/lib/x86_64-linux-gnu", "/usr/lib/aarch64-linux-gnu", "/lib/x86_64-linux-gnu", "/lib64"];
    if dirs.iter().any(|d| std::path::Path::new(d).join("libasound.so").exists()) {
        return;
    }
    let Some(real) = dirs.iter().map(|d| std::path::Path::new(d).join("libasound.so.2")).find(|p| p.exists()) else {
        return;
    };
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("alsa-link");
    let _ = std::fs::create_dir_all(&out);
    let link = out.join("libasound.so");
    let _ = std::fs::remove_file(&link);
    #[cfg(unix)]
    {
        let _ = std::os::unix::fs::symlink(&real, &link);
    }
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rerun-if-changed=build.rs");
}

fn windows_icon() {
    println!("cargo:rerun-if-changed=packaging/horizon-breaker-2.rc");
    println!("cargo:rerun-if-changed=packaging/horizon-breaker-2.ico");
    let windres = ["x86_64-w64-mingw32-windres", "windres"].into_iter().find(|w| std::process::Command::new(w).arg("--version").output().is_ok());
    let Some(windres) = windres else {
        println!("cargo:warning=windres not found: the .exe gets no icon");
        return;
    };
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("horizon-breaker-2-res.o");
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let nums: Vec<&str> = version.split('.').collect();
    let comma = format!("{},{},{},0", nums.first().unwrap_or(&"0"), nums.get(1).unwrap_or(&"0"), nums.get(2).unwrap_or(&"0"));
    let ok = std::process::Command::new(windres)
        .args(["--include-dir", "packaging", "-D", &format!("VER_COMMA={}", comma), "-D", &format!("VER_STR=\\\"{}\\\"", version)])
        .arg("packaging/horizon-breaker-2.rc")
        .args(["-O", "coff", "-o"])
        .arg(&out)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        println!("cargo:rustc-link-arg-bins={}", out.display());
    } else {
        println!("cargo:warning=windres failed: the .exe gets no icon");
    }
}
