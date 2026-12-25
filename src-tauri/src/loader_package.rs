use serde::Serialize;

#[derive(Serialize)]
pub struct LoaderZipInspection {
    is_valid: bool,
    has_manifest: bool,
    has_bridge: bool,
    has_bepinex_core: bool,
    has_doorstop: bool,
    has_private_admin_tool: bool,
    entries: usize,
    errors: Vec<String>,
}

fn normalize_zip_entry(name: &str) -> String {
    name.replace('\\', "/")
        .trim_start_matches("./")
        .to_ascii_lowercase()
}

impl LoaderZipInspection {
    fn new(entries: usize) -> Self {
        LoaderZipInspection {
            is_valid: false,
            has_manifest: false,
            has_bridge: false,
            has_bepinex_core: false,
            has_doorstop: false,
            has_private_admin_tool: false,
            entries,
            errors: Vec::new(),
        }
    }

    fn add(&mut self, name: &str) {
        let entry = normalize_zip_entry(name);
        self.has_manifest |=
            entry == "bepinex/plugins/openacailoader/openacai-loader.manifest.json";
        // Packages built before the Modstoke rename ship the core under its old assembly name.
        self.has_bridge |= entry == "bepinex/plugins/openacailoader/modstoke.loader.dll"
            || entry == "bepinex/plugins/openacailoader/openacai.endnight.loader.core.dll";
        self.has_bepinex_core |= entry == "bepinex/core/bepinex.core.dll";
        self.has_doorstop |= entry == "winhttp.dll" || entry == "doorstop_config.ini";
        self.has_private_admin_tool |= entry.contains("openacaiadmintool")
            || entry.contains("anti-cheat")
            || entry.contains("anticheat");
    }

    fn finish(mut self) -> Self {
        if !self.has_manifest {
            self.errors.push(
                "Missing BepInEx/plugins/OpenACAILoader/openacai-loader.manifest.json".to_string(),
            );
        }

        if !self.has_bridge {
            self.errors.push(
                "Missing Modstoke Loader core assembly at BepInEx/plugins/OpenACAILoader/Modstoke.Loader.dll".to_string(),
            );
        }

        if !self.has_bepinex_core {
            self.errors
                .push("Missing BepInEx/core/BepInEx.Core.dll".to_string());
        }

        if !self.has_doorstop {
            self.errors.push(
                "Missing Doorstop bootstrap files (winhttp.dll or doorstop_config.ini)."
                    .to_string(),
            );
        }

        if self.has_private_admin_tool {
            self.errors.push("Package appears to contain private Modstoke Admin/anti-cheat files; public loader installs must not include them.".to_string());
        }

        self.is_valid = self.errors.is_empty();
        self
    }

    /// The problems that make this package unsafe or incomplete to install, or none.
    pub(crate) fn problems(&self) -> Option<String> {
        (!self.is_valid).then(|| self.errors.join("\n"))
    }
}

/// The same checks as a Loader ZIP gets, for a package given as its list of file paths.
pub(crate) fn inspect_paths<'a>(
    paths: impl ExactSizeIterator<Item = &'a str>,
) -> LoaderZipInspection {
    let mut inspection = LoaderZipInspection::new(paths.len());
    for path in paths {
        inspection.add(path);
    }
    inspection.finish()
}

#[cfg(feature = "app")]
#[tauri::command(async)]
pub fn inspect_openacai_loader_zip(source: String) -> Result<LoaderZipInspection, String> {
    let reader = std::fs::File::open(source).map_err(|e| e.to_string())?;
    let mut archive = zip::read::ZipArchive::new(reader).map_err(|e| e.to_string())?;
    let mut inspection = LoaderZipInspection::new(archive.len());

    for i in 0..archive.len() {
        let file = archive.by_index(i).map_err(|e| e.to_string())?;
        if file.enclosed_name().is_none() {
            inspection
                .errors
                .push(format!("Unsafe path in zip entry: {}", file.name()));
            continue;
        }
        inspection.add(file.name());
    }

    Ok(inspection.finish())
}
