//! What Vortex has deployed into a game. It keeps a list in every folder it deploys to: vortex.deployment.json, or
//! vortex.deployment.<type>.json for mods that go somewhere else than the game's usual place.
use crate::mod_update::path_key;
use crate::safe_fs;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const MAX_LIST: usize = 64 << 20;

/// Deployed files by their lowercase path in the game's or its home's folder.
pub(crate) struct Deployed(BTreeSet<String>);

#[derive(Default, Deserialize)]
#[serde(default)]
struct List {
    files: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    rel_path: String,
}

impl Deployed {
    /// Whether the file at `path` is Vortex's, or anything in the folder there.
    pub fn holds(&self, path: &Path) -> bool {
        let path = path_key(path);
        let inside = format!("{path}/");
        let mut files = self.0.iter();
        files.any(|file| *file == path || file.starts_with(&inside))
    }
}

/// Reads the lists in these folders of `root`. One that can't be read counts as empty.
pub(crate) fn deployed(root: &Path, folders: &[&str]) -> Deployed {
    let mut found = BTreeSet::new();
    for folder in folders {
        let folder: PathBuf = folder.split('/').collect();
        let entries = fs::read_dir(root.join(&folder));
        for entry in entries.into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if !name.starts_with("vortex.deployment.") || !name.ends_with("json") {
                continue;
            }
            let list = safe_fs::read_bounded(root, &folder.join(entry.file_name()), MAX_LIST);
            let list = list.ok().flatten();
            let list: List = list
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .unwrap_or_default();
            let files = list.files.into_iter();
            found.extend(files.map(|file| {
                let file = file.rel_path.trim_start_matches(['/', '\\']);
                path_key(&folder.join(file))
            }));
        }
    }
    Deployed(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_files_of_every_list() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        fs::create_dir(root.join("gps5_mods")).unwrap();
        let list =
            |file: &str| format!(r#"{{ "version": 1, "files": [{{ "relPath": "{file}" }}] }}"#);
        let mods = root.join("gps5_mods");
        fs::write(
            mods.join("vortex.deployment.json"),
            list("Interface\\\\mod.json"),
        )
        .unwrap();
        fs::write(
            root.join("vortex.deployment.loader.json"),
            list("avicap32.dll"),
        )
        .unwrap();
        fs::write(mods.join("vortex.deployment.broken.json"), "{").unwrap();
        let deployed = deployed(root, &["", "gps5_mods", "not/there"]);
        assert!(deployed.holds(Path::new("gps5_mods/interface")));
        assert!(deployed.holds(Path::new("avicap32.dll")));
        assert!(!deployed.holds(Path::new("gps5_mods/inter")));
    }
}
