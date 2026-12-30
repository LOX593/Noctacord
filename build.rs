fn main() {
    // Embeds assets/rustcord.ico as icon resource 1 (exe, window, balloons) and
    // assets/rustcord-tray.ico as 2 (notification-area icon in notify.rs).
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=Cargo.toml");
        println!("cargo:rerun-if-changed=assets/rustcord.rc");
        println!("cargo:rerun-if-changed=assets/rustcord.ico");
        println!("cargo:rerun-if-changed=assets/rustcord-tray.ico");
        println!("cargo:rerun-if-changed=LICENSE");
        println!("cargo:rerun-if-changed=licenses/nnnoiseless.txt");
        println!("cargo:rerun-if-changed=licenses/deepfilternet.txt");
        // Win32 stores four WORDs plus separate display strings. Keep the full
        // Cargo version (including any prerelease suffix) in the strings.
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        let [major, minor, patch] = [
            env!("CARGO_PKG_VERSION_MAJOR"),
            env!("CARGO_PKG_VERSION_MINOR"),
            env!("CARGO_PKG_VERSION_PATCH"),
        ].map(|part| part.parse::<u16>().expect("Windows version component must fit in a WORD"));
        let version = env!("CARGO_PKG_VERSION");
        std::fs::write(
            out.join("noctacord-version.h"),
            format!(
                "#define NOCTACORD_VERSION {major},{minor},{patch},0\n\
                 #define NOCTACORD_VERSION_STR \"{version}\\0\"\n"
            ),
        ).expect("writing Windows version header");
        embed_resource::compile("assets/rustcord.rc", embed_resource::ParamsIncludeDirs([out]))
            .manifest_required()
            .expect("compiling assets/rustcord.rc");
        static_vcruntime();
    }
}

/// With `+crt-static` (.cargo/config.toml) rustc links the static CRT, but prebuilt C++ objects
/// (WebView2's loader) still name the DLL runtime; this swaps all of it for the static libs, the
/// way Tauri's `static_vcruntime` does. Result: no `vcruntime140*.dll` import.
#[cfg(windows)]
fn static_vcruntime() {
    let features = std::env::var("CARGO_CFG_TARGET_FEATURE").unwrap_or_default();
    if !features.split(',').any(|f| f == "crt-static") || std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    for lib in ["libvcruntimed", "vcruntime", "vcruntimed", "libcmtd", "msvcrt", "msvcrtd", "libucrt", "libucrtd"] {
        println!("cargo:rustc-link-arg-bins=/NODEFAULTLIB:{lib}.lib");
    }
    for lib in ["libcmt", "libvcruntime", "ucrt"] {
        println!("cargo:rustc-link-arg-bins=/DEFAULTLIB:{lib}.lib");
    }
}
