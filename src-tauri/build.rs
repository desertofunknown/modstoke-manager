fn main() {
    // Imported system DLLs such as version.dll and dwmapi.dll resolve from System32 only, so a copy
    // planted next to the portable exe in Downloads is never loaded.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
    embed_runner();
    #[cfg(feature = "app")]
    tauri_build::build()
}

// MODSTOKE_RUNNER names a folder with modstoke-run.exe and, in boot\, the Native Host's winhttp.dll, both from the
// Loader's build. The Manager carries them, so the portable exe can move a game's mods out of its folder too. A build
// without them looks for a runner folder beside the exe.
fn embed_runner() {
    println!("cargo:rerun-if-env-changed=MODSTOKE_RUNNER");
    let files = std::env::var("MODSTOKE_RUNNER").map(|folder| {
        let folder = std::path::PathBuf::from(folder);
        [
            folder.join("modstoke-run.exe"),
            folder.join("boot").join("winhttp.dll"),
        ]
    });
    let code = match files {
        Ok([runner, host]) => {
            for file in [&runner, &host] {
                assert!(file.is_file(), "MODSTOKE_RUNNER has no {}", file.display());
                println!("cargo:rerun-if-changed={}", file.display());
            }
            format!("Some((include_bytes!({runner:?}), include_bytes!({host:?})))")
        }
        Err(_) => "None".into(),
    };
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("runner.rs"), code).unwrap();
}
