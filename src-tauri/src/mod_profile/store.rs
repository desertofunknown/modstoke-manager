//! The Modstoke store. A channel's index on modstoke.com lists the Loader's files and every mod's files by SHA-256,
//! and each file is an immutable blob named by its hash. A check compares the index with an installation without
//! changing it. An install lays the Loader out from blobs and installs it as a Loader package, then installs the mods
//! as one native pack under one recovery point, each from a ZIP built from its blobs.
//!
//! Copies the Manager didn't install are replaced only when the player asks: their files are backed up to a dated
//! folder outside the game first, and their settings, and Virginia's private content, carried into the store's copy.
use super::native_archive::{self, NativeArchive};
use super::native_pack::{self, NativePackDependency};
use super::*;
use crate::native_inventory::{NativeInventory, NativePackage};
use crate::{loader_package, modstoke_home, native_inventory, native_root};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::OpenOptions;
use std::sync::Mutex;
use std::time::{Duration, Instant};

// Test builds point at a local mirror through MODSTOKE_STORE_URL at compile time; release builds never set it.
pub(crate) const STORE_URL: &str = match option_env!("MODSTOKE_STORE_URL") {
    Some(url) => url,
    None => "https://modstoke.com/store/",
};
pub(crate) const MAX_INDEX_BYTES: u64 = 16 * 1024 * 1024;
const SCHEMA: &str = "modstoke.store/1";
const LOADER_ID: &str = "openacai.loader.sotf";
const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const MAX_FILES: usize = 20_000;
// What one native archive may hold.
const MAX_MOD_FILES: usize = 8192;
// Beside the Loader's own folders, so it moves with them into a Modstoke home and back.
const RECORD: &str = "Modstoke/store.json";

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct StoreFile {
    path: String,
    sha256: String,
    size: u64,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoreLoader {
    id: String,
    version: String,
    files: Vec<StoreFile>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoreMod {
    id: String,
    name: String,
    version: String,
    folder: String,
    #[serde(default)]
    dependencies: Vec<NativePackDependency>,
    files: Vec<StoreFile>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct StoreIndex {
    schema: String,
    channel: String,
    published: String,
    #[serde(default)]
    notes: String,
    loader: StoreLoader,
    mods: Vec<StoreMod>,
    #[serde(skip)]
    sha256: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PackageCheck {
    id: String,
    name: String,
    version: String,
    installed: Option<String>,
    // new, update, rebuilt (the store's own copy, with new files under the same version), current, unmanaged (a copy
    // placed without the Manager, replaced only when asked) or blocked, with a reason.
    status: &'static str,
    reason: Option<String>,
    // Installed but disabled. An install enables it only when asked.
    disabled: bool,
    // The IDs of the mods it requires, which an install of it brings along.
    requires: Vec<String>,
    files: usize,
    size: u64,
    download: u64,
    removes: usize,
    // What replacing an unmanaged copy backs up and takes away, and the size of that backup.
    replaces: Vec<String>,
    backup_bytes: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct KeptMod {
    id: String,
    name: String,
    version: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StoreCheck {
    channel: String,
    published: String,
    notes: String,
    index_sha256: String,
    loader: PackageCheck,
    mods: Vec<PackageCheck>,
    // Installed mods the channel doesn't have. The store leaves them alone.
    kept: Vec<KeptMod>,
    notices: Vec<String>,
    download_bytes: u64,
    total_bytes: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StoreInstall {
    loader: Option<String>,
    mods: Vec<String>,
    enabled: Vec<String>,
    // The copies installed without the Manager that the store's replaced, and where their backup is.
    replaced: Vec<String>,
    backup: Option<String>,
    skipped: Vec<String>,
    check: StoreCheck,
    pub(crate) duration_ms: Durations,
}

/// How long each part of an install took, in milliseconds. `verify` checks the installation and the cache before and
/// after; `build` lays each mod's ZIP out from its blobs, checking every blob's SHA-256 as it is copied, and inspects
/// it; `backup` copies what a replacement takes away; `install` puts the Loader and the mods in place; `lock` writes
/// the profile and the store's record. The command line adds `download`.
#[derive(Clone, Copy, Default, Serialize)]
pub(crate) struct Durations {
    pub(crate) download: u64,
    verify: u64,
    build: u64,
    backup: u64,
    install: u64,
    lock: u64,
    pub(crate) total: u64,
}

// Times the parts of an install one after another.
struct Stopwatch {
    started: Instant,
    lap: Instant,
}

impl Stopwatch {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            started: now,
            lap: now,
        }
    }

    fn lap(&mut self) -> u64 {
        let now = Instant::now();
        let elapsed = now - self.lap;
        self.lap = now;
        elapsed.as_millis() as u64
    }
}

/// What an install may do beyond installing and updating.
#[derive(Clone, Copy, Default)]
pub(crate) struct Choices {
    /// Back up copies of the channel's Loader and mods installed without the Manager, then replace them.
    pub(crate) replace_unmanaged: bool,
    /// Enable the channel's mods that are installed but disabled.
    pub(crate) enable_disabled: bool,
}

// What the store installed. A copy counts as the store's while it is still exactly what the store put there: the
// Loader by its file manifest, a mod by the archive the profile records for it.
#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoreRecord {
    schema: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    loader: Option<RecordedLoader>,
    // By lowercase mod ID.
    #[serde(default)]
    mods: BTreeMap<String, RecordedMod>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecordedLoader {
    channel: String,
    version: String,
    files_sha256: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecordedMod {
    channel: String,
    version: String,
    archive_sha256: String,
}

pub(crate) fn validate_channel(channel: &str) -> Result<(), String> {
    if channel.is_empty()
        || channel.len() > 32
        || !channel
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err("A store channel is 1–32 lowercase letters, digits or hyphens.".into());
    }
    Ok(())
}

/// Reads a channel's index.json, refusing anything the format doesn't allow. `channel`, when given, is the channel
/// the index must name.
pub(crate) fn parse_index(bytes: &[u8], channel: Option<&str>) -> Result<StoreIndex, String> {
    if bytes.len() as u64 > MAX_INDEX_BYTES {
        return Err("The store index exceeds 16 MiB.".into());
    }
    let text = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    let mut index: StoreIndex =
        serde_json::from_slice(text).map_err(|error| format!("Invalid store index: {error}"))?;
    index.sha256 = sha256_hex(bytes);
    if index.schema != SCHEMA {
        return Err(format!(
            "The store index uses {}; this Manager reads {SCHEMA}.",
            index.schema
        ));
    }
    validate_channel(&index.channel)?;
    if channel.is_some_and(|channel| channel != index.channel) {
        return Err(format!(
            "The index for the {} channel names the {} channel.",
            channel.unwrap_or_default(),
            index.channel
        ));
    }
    if index.published.trim().is_empty()
        || index.published.len() > 64
        || index.published.chars().any(char::is_control)
    {
        return Err("The store index has no readable publish time.".into());
    }
    if index.notes.chars().count() > 4096
        || index
            .notes
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err("The store notes must be plain text of at most 4096 characters.".into());
    }

    let loader = &index.loader;
    if loader.id != LOADER_ID {
        return Err(format!("The store's Loader must be {LOADER_ID}."));
    }
    native_archive::validate_version(&loader.version)?;
    validate_files(&loader.files, "", "The Loader")?;
    if let Some(problems) =
        loader_package::inspect_paths(loader.files.iter().map(|file| file.path.as_str())).problems()
    {
        return Err(format!(
            "The store's Loader is not a complete Loader package:\n{problems}"
        ));
    }

    let mut count = loader.files.len();
    let mut ids = HashSet::new();
    let mut folders = HashSet::new();
    for item in &index.mods {
        native_archive::validate_id(&item.id)?;
        native_archive::validate_name(&item.name)?;
        native_archive::validate_version(&item.version)?;
        native_archive::validate_package_folder(&item.folder)?;
        if !ids.insert(item.id.to_ascii_lowercase()) {
            return Err(format!("The store lists {} more than once.", item.id));
        }
        if !folders.insert(item.folder.to_ascii_lowercase()) {
            return Err(format!(
                "Two mods in the store use the folder {}.",
                item.folder
            ));
        }
        let mut dependencies = HashSet::new();
        for dependency in &item.dependencies {
            native_archive::validate_id(&dependency.id)?;
            native_archive::validate_version(&dependency.version)?;
            if dependency.id.eq_ignore_ascii_case(&item.id)
                || !dependencies.insert(dependency.id.to_ascii_lowercase())
            {
                return Err(format!(
                    "{} lists itself or a repeated dependency.",
                    item.id
                ));
            }
        }
        if dependencies.len() > 64 || item.files.len() > MAX_MOD_FILES {
            return Err(format!(
                "{} has more than 64 dependencies or {MAX_MOD_FILES} files.",
                item.id
            ));
        }
        let owner = format!("Mod {}", item.id);
        validate_files(
            &item.files,
            &format!("{}/Mods/{}/", native_root::ROOT, item.folder),
            &owner,
        )?;
        if !item
            .files
            .iter()
            .any(|file| file.path.eq_ignore_ascii_case("openacai.mod.json"))
        {
            return Err(format!("{owner} has no openacai.mod.json."));
        }
        // The mod is installed from a ZIP that stores these bytes as they are.
        if item.files.iter().map(|file| file.size).sum::<u64>() > native_archive::MAX_ARCHIVE_BYTES
        {
            return Err(format!(
                "{owner} is larger than the 2 GiB the Manager installs per mod."
            ));
        }
        count += item.files.len();
    }
    if count > MAX_FILES {
        return Err(format!(
            "The store index lists more than {MAX_FILES} files."
        ));
    }
    index.mods = dependency_order(std::mem::take(&mut index.mods))?;
    Ok(index)
}

fn validate_files(files: &[StoreFile], prefix: &str, owner: &str) -> Result<(), String> {
    if files.is_empty() {
        return Err(format!("{owner} lists no files."));
    }
    let mut paths = HashSet::new();
    for file in files {
        // Index paths use forward slashes only, so one path can't mean two places.
        if file.path.contains('\\')
            || native_archive::validate_path(&format!("{prefix}{}", file.path)).is_err()
        {
            return Err(format!("{owner} lists an unsafe path: {}", file.path));
        }
        if !is_sha256_hex(&file.sha256) {
            return Err(format!(
                "{owner} lists {} without a lowercase SHA-256.",
                file.path
            ));
        }
        if file.size > MAX_FILE_BYTES {
            return Err(format!("{owner} lists {} at over 4 GiB.", file.path));
        }
        if !paths.insert(file.path.to_lowercase()) {
            return Err(format!("{owner} lists {} more than once.", file.path));
        }
    }
    for path in &paths {
        let mut ancestor = path.as_str();
        while let Some((parent, _)) = ancestor.rsplit_once('/') {
            if paths.contains(parent) {
                return Err(format!("{owner} uses the file {parent} as a folder."));
            }
            ancestor = parent;
        }
    }
    Ok(())
}

// Dependencies first, as a native pack orders them; every dependency must be in the channel at its exact version.
fn dependency_order(mods: Vec<StoreMod>) -> Result<Vec<StoreMod>, String> {
    let ids: HashMap<String, usize> = mods
        .iter()
        .enumerate()
        .map(|(index, item)| (item.id.to_ascii_lowercase(), index))
        .collect();
    let mut remaining = vec![0usize; mods.len()];
    let mut dependents = vec![Vec::new(); mods.len()];
    let mut ready = BTreeSet::new();
    for (index, item) in mods.iter().enumerate() {
        for dependency in &item.dependencies {
            let Some(&found) = ids.get(&dependency.id.to_ascii_lowercase()) else {
                return Err(format!(
                    "{} requires {} {}, which the channel doesn't have.",
                    item.id, dependency.id, dependency.version
                ));
            };
            if mods[found].version != dependency.version {
                return Err(format!(
                    "{} requires {} {}, but the channel has {}.",
                    item.id, dependency.id, dependency.version, mods[found].version
                ));
            }
            dependents[found].push(index);
        }
        remaining[index] = item.dependencies.len();
        if remaining[index] == 0 {
            ready.insert(item.id.to_ascii_lowercase());
        }
    }
    let mut slots: Vec<Option<StoreMod>> = mods.into_iter().map(Some).collect();
    let mut ordered = Vec::with_capacity(slots.len());
    while let Some(id) = ready.pop_first() {
        let index = ids[&id];
        for &dependent in &dependents[index] {
            remaining[dependent] -= 1;
            if remaining[dependent] == 0 {
                let name = slots[dependent]
                    .as_ref()
                    .expect("unordered mod")
                    .id
                    .as_str();
                ready.insert(name.to_ascii_lowercase());
            }
        }
        ordered.push(slots[index].take().expect("mod ordered once"));
    }
    if ordered.len() != slots.len() {
        let blocked: Vec<_> = slots
            .iter()
            .flatten()
            .map(|item| item.id.as_str())
            .collect();
        return Err(format!(
            "The channel's mods depend on each other in a cycle: {}.",
            blocked.join(", ")
        ));
    }
    Ok(ordered)
}

fn relative(path: &str) -> PathBuf {
    path.split('/').collect()
}

fn blocked(reason: String) -> (&'static str, Option<String>) {
    ("blocked", Some(reason))
}

// What an install does to an installed mod before its pack runs.
#[derive(Default)]
struct Prior {
    // The folders a copy installed without the Manager occupies, the one holding its manifest first.
    aside: Vec<PathBuf>,
    // A disabled Manager-owned mod's folder, and where enabling it puts it back.
    enable: Option<(PathBuf, PathBuf)>,
}

struct Survey {
    check: StoreCheck,
    // Installed copies an install can read instead of a blob, by SHA-256.
    installed: HashMap<String, PathBuf>,
    // By position in the index's mods.
    prior: Vec<Prior>,
    // Loader files placed or changed without the Manager, where the folder holds them, and those of them the
    // installed Loader listed but the store's no longer ships.
    loader_backup: Vec<PathBuf>,
    loader_obsolete: Vec<PathBuf>,
}

fn read_record(root: &Path) -> StoreRecord {
    safe_fs::read_bounded(root, Path::new(RECORD), 1024 * 1024)
        .ok()
        .flatten()
        .and_then(|bytes| serde_json::from_slice::<StoreRecord>(&bytes).ok())
        .filter(|record| record.schema == 1)
        .unwrap_or_default()
}

// Whether the store installed this archive: rebuilt files under its version may replace it.
fn from_store(record: &StoreRecord, archive: &NativeArchive) -> bool {
    record
        .mods
        .get(&archive.id.to_ascii_lowercase())
        .is_some_and(|entry| entry.archive_sha256 == archive.sha256)
}

// Files and bytes in `paths`, each a file or folder under `root`. Links, and files Vortex deployed, stop it.
fn measure(
    root: &Path,
    paths: &[PathBuf],
    vortex: &HashSet<String>,
) -> Result<(Vec<PathBuf>, u64), String> {
    let mut files = Vec::new();
    for path in paths {
        let full = root.join(path);
        let metadata = fs::symlink_metadata(&full).map_err(|error| error.to_string())?;
        if metadata.is_dir() {
            let mut found = Vec::new();
            safe_fs::collect_files(&full, &mut found)?;
            for file in found {
                let inside = file.strip_prefix(root).map_err(|error| error.to_string())?;
                files.push(inside.to_owned());
            }
        } else if metadata.is_file() {
            files.push(path.clone());
        } else {
            return Err(format!(
                "{} is not an ordinary file or folder.",
                path.display()
            ));
        }
    }
    let mut bytes = 0;
    for file in &files {
        if vortex.contains(&mod_update::vortex_key(file)) {
            return Err(format!(
                "Vortex deployed {}. Remove the mod in Vortex first, then check again.",
                file.display()
            ));
        }
        bytes += fs::metadata(root.join(file))
            .map_err(|error| error.to_string())?
            .len();
    }
    Ok((files, bytes))
}

// The folders replacing a copy installed without the Manager takes away: the one holding its manifest, and the store's
// destination when something else is there. Each sits directly in the Mods folder or its _Disabled folder and holds no
// other mod.
fn unmanaged_folders(
    root: &Path,
    inventory: &NativeInventory,
    entry: Option<&NativePackage>,
    package_path: &str,
    mods_folder: &str,
) -> Result<Vec<PathBuf>, String> {
    let mut folders = Vec::new();
    if let Some(entry) = entry {
        folders.push(super::relative(root, &entry.package_path)?);
    }
    let destination = PathBuf::from(package_path);
    if fs::symlink_metadata(root.join(&destination)).is_ok()
        && folders
            .first()
            .is_none_or(|held| mod_update::path_key(held) != mod_update::path_key(&destination))
    {
        folders.push(destination);
    }
    let prefix = format!("{}/", mods_folder.to_lowercase());
    for folder in &folders {
        let at = mod_update::path_key(folder);
        let parts: Vec<_> = at
            .strip_prefix(&prefix)
            .map(|inside| inside.split('/').collect())
            .unwrap_or_default();
        if !(parts.len() == 1 || parts.len() == 2 && parts[0] == "_disabled") {
            return Err(format!(
                "It was installed without the Manager in {}, which the store doesn't replace. Move it out of the game folder, then check again.",
                folder.display()
            ));
        }
        for other in &inventory.packages {
            if entry.is_some_and(|entry| std::ptr::eq(entry, other)) {
                continue;
            }
            let path = mod_update::path_key(&super::relative(root, &other.package_path)?);
            if path == at || path.starts_with(&format!("{at}/")) {
                return Err(format!(
                    "{} also holds {}. Move them apart, then check again.",
                    folder.display(),
                    other.id
                ));
            }
        }
    }
    Ok(folders)
}

// Where a disabled Manager-owned mod is, if enabling can move it back: its folder renamed .disabled, or moved into
// _Disabled.
fn disabled_folder(
    root: &Path,
    entry: &NativePackage,
    record: &NativeArchive,
) -> Result<(PathBuf, PathBuf), String> {
    let at = super::relative(root, &entry.package_path)?;
    let active = record.package_path.to_lowercase();
    let (parent, name) = active.rsplit_once('/').unwrap_or_default();
    let key = mod_update::path_key(&at);
    if key != format!("{active}.disabled") && key != format!("{parent}/_disabled/{name}") {
        return Err(
            "It is disabled in a way the store doesn't undo. Enable it in Installed mods, then check again."
                .into(),
        );
    }
    if fs::symlink_metadata(root.join(&record.package_path)).is_ok() {
        return Err(format!(
            "Both {} and {} exist. Remove one by hand first.",
            record.package_path,
            at.display()
        ));
    }
    Ok((at, PathBuf::from(&record.package_path)))
}

// A Manager-owned mod's status against the store's copy of it.
fn owned_status(
    record: &NativeArchive,
    item: &StoreMod,
    store: &StoreRecord,
) -> Result<&'static str, String> {
    if record.version != item.version {
        Ok("update")
    } else if same_files(record, item) {
        Ok("current")
    } else if from_store(store, record) {
        Ok("rebuilt")
    } else {
        // The profile ties each version to one archive; only the store's own copy may take new files under it.
        Err("The store has new files under this version, but this copy wasn't installed from the store, so it can't be replaced without a new version number.".into())
    }
}

// Compares the index with the installation as `state` records it. The Loader's files are hashed where they are; a
// Manager-owned mod is taken to hold the files its record lists, which its install checks again.
fn survey(
    root: &Path,
    index: &StoreIndex,
    blobs: &Path,
    state: &ProfileState,
) -> Result<Survey, String> {
    let mut installed = HashMap::new();
    let mut notices = Vec::new();
    let home = modstoke_home::is_home(root);
    let placed = |path: &Path| {
        if home {
            modstoke_home::package_path(path)
        } else {
            path.to_owned()
        }
    };
    let store = read_record(root);
    let vortex = mod_update::vortex_paths(root);

    let loader = &index.loader;
    let current = mod_update::installed_loader(root)?;
    let shipped: HashMap<String, &str> = current
        .iter()
        .flat_map(|current| &current.files)
        .map(|(path, sha256)| (mod_update::path_key(path), sha256.as_str()))
        .collect();
    let mut changed = 0;
    let mut foreign = Vec::new();
    for file in &loader.files {
        let path = relative(&file.path);
        let hash = modstoke_home::package_file_sha256(root, &path)?;
        if hash.as_deref() == Some(file.sha256.as_str()) {
            // A home's boot config reads differently on disk, so it can't stand in for the blob.
            if !(home && modstoke_home::is_boot_config(&path)) {
                installed.insert(file.sha256.clone(), root.join(placed(&path)));
            }
            continue;
        }
        let kept = mod_update::is_kept_loader_file(&path);
        if hash.is_none() || !kept {
            changed += 1;
        }
        // Not as the installed Loader's manifest lists it: placed or changed by hand.
        if let Some(hash) = hash {
            if !kept
                && !mod_update::is_loader_metadata(&path)
                && shipped.get(&mod_update::path_key(&path)) != Some(&hash.as_str())
            {
                foreign.push(placed(&path));
            }
        }
    }
    let listed: HashSet<String> = loader
        .files
        .iter()
        .map(|file| file.path.to_lowercase())
        .collect();
    let mut removes = 0;
    let mut obsolete = Vec::new();
    for (path, sha256) in current.iter().flat_map(|current| &current.files) {
        if listed.contains(&mod_update::path_key(path))
            || mod_update::is_kept_loader_file(path)
            || native_root::is_player_data(path)
        {
            continue;
        }
        removes += 1;
        // An update stops at an obsolete file changed since its install.
        if modstoke_home::package_file_sha256(root, path)?.is_some_and(|hash| hash != *sha256) {
            obsolete.push(placed(path));
        }
    }
    let loader_backup: Vec<PathBuf> = foreign.iter().chain(&obsolete).cloned().collect();
    let from_store_loader = current.as_ref().is_some_and(|current| {
        store
            .loader
            .as_ref()
            .is_some_and(|recorded| recorded.files_sha256 == current.manifest_sha256)
    });
    let (mut status, mut reason) = match &current {
        _ if !loader_backup.is_empty() => (
            "unmanaged",
            Some(match loader_backup.len() {
                1 => "One of its files was placed or changed without the Manager.".to_owned(),
                count => {
                    format!("{count} of its files were placed or changed without the Manager.")
                }
            }),
        ),
        None => ("new", None),
        Some(_) if changed == 0 && removes == 0 => ("current", None),
        Some(current) if from_store_loader && current.version == loader.version => {
            ("rebuilt", None)
        }
        Some(_) => ("update", None),
    };
    let mut backup_bytes = 0;
    if status == "unmanaged" {
        match measure(root, &loader_backup, &vortex) {
            Ok((_, bytes)) => backup_bytes = bytes,
            Err(error) => (status, reason) = blocked(error),
        }
    }
    let loader_check = PackageCheck {
        id: loader.id.clone(),
        name: "Modstoke Loader".into(),
        version: loader.version.clone(),
        installed: current.map(|current| current.version),
        status,
        reason,
        disabled: false,
        requires: Vec::new(),
        files: loader.files.len(),
        size: loader.files.iter().map(|file| file.size).sum(),
        download: 0,
        removes,
        replaces: display(&loader_backup),
        backup_bytes,
    };

    let inventory = native_inventory::read_inventory(&root.to_string_lossy())?;
    notices.extend(
        inventory
            .notices
            .iter()
            .filter(|notice| *notice != native_inventory::MISSING_MODS_NOTICE)
            .cloned(),
    );
    let profile = state.profile.as_ref();
    if let Some(plan) = profile.and_then(|profile| profile.pending_plan.as_ref()) {
        let name = plan
            .native_pack
            .as_ref()
            .map_or("An install", |pack| pack.name.as_str());
        notices.push(format!("{name} did not finish. Roll it back (Pack recovery in the Manager, recover in modstoke-native) before installing from the store."));
    }
    let mods_folder = format!("{}/Mods", native_local::mods_layout(root));
    let mut mods = Vec::new();
    let mut prior = Vec::new();
    for item in &index.mods {
        let package_path = format!("{mods_folder}/{}", item.folder);
        let found: Vec<_> = inventory
            .packages
            .iter()
            .filter(|package| package.id.eq_ignore_ascii_case(&item.id))
            .collect();
        let record = native_local::known_package(profile, &item.id)
            .and_then(|package| package.native.as_ref());
        let mut removes = 0;
        if let Some(record) = record {
            let prefix = format!("{}/", record.package_path.to_lowercase());
            let listed: HashSet<String> = item
                .files
                .iter()
                .map(|file| file.path.to_lowercase())
                .collect();
            // Settings change after the install, so they never stand in for a blob and are never removed.
            for file in &record.files {
                if mod_update::is_native_user_file(Path::new(&file.path)) {
                    continue;
                }
                let inside = file.path.to_lowercase();
                let inside = inside.strip_prefix(&prefix).unwrap_or(&inside);
                if listed.contains(inside) {
                    installed.insert(file.sha256.clone(), root.join(&file.path));
                } else {
                    removes += 1;
                }
            }
        }
        let disabled = found.first().is_some_and(|entry| entry.state == "disabled");
        let mut plan = Prior::default();
        let outcome = match (found.as_slice(), record) {
            ([], Some(_)) => Err("The Manager's record of it doesn't match what is installed. Check it in Installed mods.".into()),
            ([], None) if fs::symlink_metadata(root.join(&package_path)).is_ok() => {
                unmanaged_folders(root, &inventory, None, &package_path, &mods_folder)
                    .map(|folders| plan.aside = folders)
                    .map(|_| "unmanaged")
            }
            ([], None) => Ok("new"),
            ([_, _, ..], _) => Err("More than one installed manifest uses this ID.".into()),
            ([entry], None) => {
                unmanaged_folders(root, &inventory, Some(entry), &package_path, &mods_folder)
                    .map(|folders| plan.aside = folders)
                    .map(|_| "unmanaged")
            }
            ([_], Some(record)) if !record.package_path.eq_ignore_ascii_case(&package_path) => {
                Err(format!(
                    "It is installed in {}, but the store puts it in {package_path}.",
                    record.package_path
                ))
            }
            ([entry], Some(record)) if disabled => disabled_folder(root, entry, record)
                .map(|folders| plan.enable = Some(folders))
                .and_then(|_| owned_status(record, item, &store)),
            ([entry], Some(_)) if entry.state != "candidate" => {
                Err("It needs attention in Installed mods.".into())
            }
            ([_], Some(record)) => owned_status(record, item, &store),
        };
        let (mut status, mut reason) = match outcome {
            Ok(status) => (status, None),
            Err(reason) => blocked(reason),
        };
        let mut backup_bytes = 0;
        if status == "unmanaged" {
            match measure(root, &plan.aside, &vortex) {
                Ok((files, bytes)) => {
                    backup_bytes = bytes;
                    reason = Some("It was installed without the Manager.".into());
                    // Its files can stand in for blobs once their bytes are checked, settings aside.
                    let held = mod_update::path_key(&plan.aside[0]);
                    let sizes: HashMap<String, PathBuf> = files
                        .into_iter()
                        .filter_map(|file| {
                            let key = mod_update::path_key(&file);
                            let inside = key.strip_prefix(&format!("{held}/"))?.to_owned();
                            Some((inside, file))
                        })
                        .collect();
                    for file in &item.files {
                        let Some(path) = sizes.get(&file.path.to_lowercase()) else {
                            continue;
                        };
                        if !mod_update::is_native_user_file(Path::new(&file.path))
                            && fs::metadata(root.join(path))
                                .is_ok_and(|meta| meta.len() == file.size)
                        {
                            installed
                                .entry(file.sha256.clone())
                                .or_insert_with(|| root.join(path));
                        }
                    }
                }
                Err(error) => (status, reason) = blocked(error),
            }
        }
        mods.push(PackageCheck {
            id: item.id.clone(),
            name: item.name.clone(),
            version: item.version.clone(),
            installed: found.first().and_then(|entry| entry.version.clone()),
            status,
            reason,
            disabled,
            requires: item
                .dependencies
                .iter()
                .map(|dependency| dependency.id.clone())
                .collect(),
            files: item.files.len(),
            size: item.files.iter().map(|file| file.size).sum(),
            download: 0,
            removes,
            replaces: if status == "unmanaged" {
                display(&plan.aside)
            } else {
                Vec::new()
            },
            backup_bytes,
        });
        prior.push(plan);
    }
    let kept = inventory
        .packages
        .iter()
        .filter(|package| {
            !index
                .mods
                .iter()
                .any(|item| item.id.eq_ignore_ascii_case(&package.id))
        })
        .map(|package| KeptMod {
            id: package.id.clone(),
            name: package.name.clone(),
            version: package.version.clone(),
        })
        .collect();

    // Download what neither the cache nor the installation already has, once per blob.
    let missing = |file: &StoreFile| {
        !installed.contains_key(&file.sha256) && !blobs.join(&file.sha256).is_file()
    };
    let mut counted = HashSet::new();
    let mut download_bytes = 0;
    let mut loader_check = loader_check;
    let packages = std::iter::once((&mut loader_check, &loader.files)).chain(
        mods.iter_mut()
            .zip(index.mods.iter().map(|item| &item.files)),
    );
    for (check, files) in packages {
        let mut own = HashSet::new();
        for file in files.iter().filter(|&file| missing(file)) {
            if own.insert(&file.sha256) {
                check.download += file.size;
            }
            if matches!(check.status, "new" | "update" | "rebuilt" | "unmanaged")
                && counted.insert(&file.sha256)
            {
                download_bytes += file.size;
            }
        }
    }
    let total_bytes = loader_check.size + mods.iter().map(|check| check.size).sum::<u64>();
    Ok(Survey {
        check: StoreCheck {
            channel: index.channel.clone(),
            published: index.published.clone(),
            notes: index.notes.clone(),
            index_sha256: index.sha256.clone(),
            loader: loader_check,
            mods,
            kept,
            notices,
            download_bytes,
            total_bytes,
        },
        installed,
        prior,
        loader_backup,
        loader_obsolete: obsolete,
    })
}

fn display(paths: &[PathBuf]) -> Vec<String> {
    paths
        .iter()
        .map(|path| path.to_string_lossy().replace('\\', "/"))
        .collect()
}

// Whether a Manager-owned mod's record lists exactly the store's files, settings aside.
fn same_files(record: &NativeArchive, item: &StoreMod) -> bool {
    let prefix = format!("{}/", record.package_path.to_lowercase());
    let recorded: HashMap<String, &str> = record
        .files
        .iter()
        .filter(|file| !mod_update::is_native_user_file(Path::new(&file.path)))
        .map(|file| {
            let path = file.path.to_lowercase();
            let inside = path.strip_prefix(&prefix).unwrap_or(&path).to_owned();
            (inside, file.sha256.as_str())
        })
        .collect();
    let listed: HashMap<String, &str> = item
        .files
        .iter()
        .filter(|file| !mod_update::is_native_user_file(Path::new(&file.path)))
        .map(|file| (file.path.to_lowercase(), file.sha256.as_str()))
        .collect();
    recorded == listed
}

/// Compares a channel's index with an installation, changing nothing.
pub(crate) fn check(root: &Path, index: &StoreIndex, blobs: &Path) -> Result<StoreCheck, String> {
    Ok(survey(root, index, blobs, &read_locked(root)?)?.check)
}

struct Selection {
    loader: bool,
    // Positions in the index's mods, dependencies first: what to install, and what to enable first.
    install: Vec<usize>,
    enable: Vec<usize>,
    skipped: Vec<String>,
}

const REPLACE_HINT: &str = "Choose to replace copies installed without the Manager to back them up and install the store's copies.";

// Why the store can't install `item` with these choices, if it can't.
fn refusal(item: &PackageCheck, choices: Choices) -> Option<String> {
    let reason = item.reason.as_deref().unwrap_or_default();
    match item.status {
        "blocked" => Some(reason.to_owned()),
        "unmanaged" if !choices.replace_unmanaged => Some(format!("{reason} {REPLACE_HINT}")),
        _ if item.disabled && !choices.enable_disabled => {
            Some("It is disabled. Choose to enable it, or enable it in Installed mods.".into())
        }
        _ => None,
    }
}

// Everything new, updated or rebuilt, or the one mod `only`, each with the mods it requires: a pack carries its
// dependencies. What the choices allow joins in: copies to replace, mods to enable. A mod that can't be installed
// stops the install only when something selected needs it; the Loader always does.
fn select(
    index: &StoreIndex,
    check: &StoreCheck,
    only: Option<&str>,
    choices: Choices,
) -> Result<Selection, String> {
    let mut wanted: Vec<bool> = match only {
        Some(id) => {
            let position = index
                .mods
                .iter()
                .position(|item| item.id.eq_ignore_ascii_case(id))
                .ok_or_else(|| format!("The {} channel has no mod {id}.", index.channel))?;
            (0..index.mods.len()).map(|at| at == position).collect()
        }
        None => check
            .mods
            .iter()
            .map(|item| {
                refusal(item, choices).is_none() && (item.status != "current" || item.disabled)
            })
            .collect(),
    };
    with_dependencies(index, &mut wanted);
    let mut refusals = Vec::new();
    let mut skipped = Vec::new();
    let loader = &check.loader;
    let with_loader = only.is_none() && loader.status != "current";
    if with_loader {
        if let Some(reason) = refusal(loader, choices) {
            refusals.push(format!("The Loader: {reason}"));
        }
    }
    for (at, item) in check.mods.iter().enumerate() {
        if let Some(reason) = refusal(item, choices) {
            let line = format!("{}: {reason}", item.id);
            if wanted[at] {
                refusals.push(line);
            } else {
                skipped.push(line);
            }
        }
    }
    if !refusals.is_empty() {
        return Err(format!(
            "These can't be installed from the store yet:\n{}",
            refusals.join("\n")
        ));
    }
    // A mod installed as the store has it joins the pack only when something in it requires that mod.
    let mut install: Vec<bool> = (0..wanted.len())
        .map(|at| wanted[at] && check.mods[at].status != "current")
        .collect();
    with_dependencies(index, &mut install);
    let positions =
        |keep: &dyn Fn(usize) -> bool| (0..wanted.len()).filter(|&at| keep(at)).collect();
    Ok(Selection {
        loader: with_loader,
        install: positions(&|at| install[at]),
        // A replaced copy is installed enabled.
        enable: positions(&|at| {
            wanted[at] && check.mods[at].disabled && check.mods[at].status != "unmanaged"
        }),
        skipped,
    })
}

// Marks what the marked mods require. Mods come dependencies first, so one pass from the end reaches every
// requirement.
fn with_dependencies(index: &StoreIndex, marked: &mut [bool]) {
    for at in (0..index.mods.len()).rev() {
        if marked[at] {
            for dependency in &index.mods[at].dependencies {
                if let Some(found) = index
                    .mods
                    .iter()
                    .position(|item| item.id.eq_ignore_ascii_case(&dependency.id))
                {
                    marked[found] = true;
                }
            }
        }
    }
}

fn selected_files<'a>(index: &'a StoreIndex, selection: &Selection) -> Vec<&'a StoreFile> {
    let loader = selection.loader.then_some(&index.loader.files);
    loader
        .into_iter()
        .chain(selection.install.iter().map(|&at| &index.mods[at].files))
        .flatten()
        .collect()
}

/// The blobs an install of everything, or of `only`, still has to download: neither in `blobs` nor installed already
/// with the same bytes. Each comes once, with its size.
pub(crate) fn missing_blobs(
    root: &Path,
    index: &StoreIndex,
    blobs: &Path,
    only: Option<&str>,
    choices: Choices,
) -> Result<Vec<(String, u64)>, String> {
    let surveyed = survey(root, index, blobs, &read_locked(root)?)?;
    let selection = select(index, &surveyed.check, only, choices)?;
    let mut seen = HashSet::new();
    Ok(selected_files(index, &selection)
        .into_iter()
        .filter(|file| {
            !blobs.join(&file.sha256).is_file()
                && !surveyed.installed.get(&file.sha256).is_some_and(|path| {
                    safe_fs::hash_file(path).is_ok_and(|hash| hash == file.sha256)
                })
                && seen.insert(&file.sha256)
        })
        .map(|file| (file.sha256.clone(), file.size))
        .collect())
}

/// How many blobs download at once. A small one is mostly waiting for the server to answer, so many of them go together;
/// large ones would only share the player's line.
const PARALLEL_DOWNLOADS: usize = 16;
const PARALLEL_LARGE: usize = 4;
const LARGE_BLOB: u64 = 4 * 1024 * 1024;
/// The pauses before each new try of a blob whose download failed. Connections through the store's CDN drop now and
/// then; a partial copy is continued on the next try.
pub(crate) const RETRY_DELAYS: [Duration; 5] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
    Duration::from_secs(15),
];

/// Saves one blob in the cache, continuing a partial copy, and tells the callback how many of its bytes it has.
pub(crate) type FetchBlob<'a> =
    &'a (dyn Fn(&str, u64, &mut (dyn FnMut(u64) + Send)) -> Result<(), String> + Sync);

enum Fetched {
    Bytes(u64),
    Done,
    Failed(String, usize),
}

/// Downloads `missing` with `fetch`, several at a time, trying a blob again after each of `delays` while it fails.
/// `progress` hears how many blobs are done, the bytes saved so far and the bytes in all. Finished blobs stay in the
/// cache when another fails, and the error says how many there are, so running the install again carries on.
pub(crate) fn download_all(
    missing: &[(String, u64)],
    delays: &[Duration],
    fetch: FetchBlob,
    progress: &mut dyn FnMut(usize, u64, u64),
) -> Result<(usize, u64), String> {
    let total: u64 = missing.iter().map(|(_, size)| size).sum();
    let (large, small): (Vec<usize>, Vec<usize>) =
        (0..missing.len()).partition(|at| missing[*at].1 >= LARGE_BLOB);
    let (large, small) = (Mutex::new(large.into_iter()), Mutex::new(small.into_iter()));
    let stop = std::sync::atomic::AtomicBool::new(false);
    let (sender, receiver) = std::sync::mpsc::channel();
    let (mut done, mut saved, mut failure) = (0, 0, None);
    std::thread::scope(|scope| {
        for worker in 0..PARALLEL_DOWNLOADS.min(missing.len()) {
            let sender = sender.clone();
            let (large, small, stop) = (&large, &small, &stop);
            let next = move || {
                let large = (worker < PARALLEL_LARGE).then(|| large.lock().unwrap().next());
                large.flatten().or_else(|| small.lock().unwrap().next())
            };
            scope.spawn(move || {
                use std::sync::atomic::Ordering::SeqCst;
                // After one blob gives up, no new one starts; those under way finish.
                while !stop.load(SeqCst) {
                    let Some(at) = next() else {
                        break;
                    };
                    let (sha256, size) = &missing[at];
                    let mut tries = 0;
                    let outcome = loop {
                        tries += 1;
                        let report = &mut |bytes| {
                            let _ = sender.send((at, Fetched::Bytes(bytes)));
                        };
                        match fetch(sha256, *size, report) {
                            Ok(()) => break Fetched::Done,
                            Err(error) if tries > delays.len() || stop.load(SeqCst) => {
                                stop.store(true, SeqCst);
                                break Fetched::Failed(error, tries);
                            }
                            Err(_) => std::thread::sleep(delays[tries - 1]),
                        }
                    };
                    let _ = sender.send((at, outcome));
                }
            });
        }
        drop(sender);
        let mut partial = HashMap::new();
        for (at, message) in receiver {
            match message {
                Fetched::Bytes(bytes) => {
                    partial.insert(at, bytes);
                }
                Fetched::Done => {
                    partial.remove(&at);
                    done += 1;
                    saved += missing[at].1;
                }
                Fetched::Failed(error, tries) => {
                    partial.remove(&at);
                    failure.get_or_insert((at, error, tries));
                }
            }
            progress(done, saved + partial.values().sum::<u64>(), total);
        }
    });
    match failure {
        None => Ok((done, saved)),
        Some((at, error, tries)) => Err(format!(
            "Downloaded {done} of {} files from the store. They are kept, so installing again carries on from there. {} failed {tries} times: {error}",
            missing.len(),
            missing[at].0
        )),
    }
}

// Copies the bytes of `file` from `source` into `output`, and refuses them unless they have its size and SHA-256.
fn copy_verified(source: &Path, file: &StoreFile, output: &mut impl Write) -> Result<(), String> {
    let mut input = File::open(source)
        .map_err(|error| format!("Could not read {}: {error}", source.display()))?
        .take(file.size + 1);
    let mut hash = Sha256::new();
    let mut size = 0u64;
    let mut buffer = vec![0u8; 1024 * 1024];
    loop {
        let count = input
            .read(&mut buffer)
            .map_err(|error| format!("Could not read {}: {error}", source.display()))?;
        if count == 0 {
            break;
        }
        size += count as u64;
        hash.update(&buffer[..count]);
        output
            .write_all(&buffer[..count])
            .map_err(|error| format!("Could not stage {}: {error}", file.path))?;
    }
    if size != file.size || format!("{:x}", hash.finalize()) != file.sha256 {
        return Err(format!(
            "{} is not the file the store lists for {}: its size or SHA-256 differs.",
            source.display(),
            file.path
        ));
    }
    Ok(())
}

// Stored entries in path order with a fixed date: the same files always make the same ZIP, so the profile's record
// of a version's archive stays true when it is installed again.
fn build_zip(
    root: &Path,
    item: &StoreMod,
    source: &(dyn Fn(&StoreFile) -> Result<PathBuf, String> + Sync),
) -> Result<tempfile::TempPath, String> {
    let file = tempfile::Builder::new()
        .prefix(".modstoke-profile-")
        .suffix(".zip")
        .tempfile_in(root)
        .map_err(|error| error.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::FileOptions::default()
        .compression_method(zip::CompressionMethod::Stored)
        .last_modified_time(zip::DateTime::default());
    let mut files: Vec<_> = item.files.iter().collect();
    files.sort_by(|left, right| left.path.cmp(&right.path));
    for file in files {
        zip.start_file(
            format!("{}/Mods/{}/{}", native_root::ROOT, item.folder, file.path),
            options,
        )
        .map_err(|error| error.to_string())?;
        copy_verified(&source(file)?, file, &mut zip)?;
    }
    let file = zip.finish().map_err(|error| error.to_string())?;
    file.as_file()
        .sync_all()
        .map_err(|error| error.to_string())?;
    Ok(file.into_temp_path())
}

// The manifest inside the ZIP decides what is installed; it has to say what the index says.
fn matches_index(item: &StoreMod, archive: &NativeArchive) -> Result<(), String> {
    let folder = archive.package_path.rsplit('/').next().unwrap_or_default();
    let declared: HashSet<_> = item
        .dependencies
        .iter()
        .map(|dependency| {
            (
                dependency.id.to_ascii_lowercase(),
                dependency.version.as_str(),
            )
        })
        .collect();
    let required: HashSet<_> = archive
        .required
        .iter()
        .map(|dependency| {
            (
                dependency.id.to_ascii_lowercase(),
                dependency.version.as_str(),
            )
        })
        .collect();
    if !archive.id.eq_ignore_ascii_case(&item.id)
        || archive.version != item.version
        || folder != item.folder
        || declared != required
    {
        return Err(format!(
            "{}'s openacai.mod.json doesn't match the store's ID, version, folder or dependencies for it.",
            item.id
        ));
    }
    Ok(())
}

fn stage_loader(
    staging: &Path,
    loader: &StoreLoader,
    source: &dyn Fn(&StoreFile) -> Result<PathBuf, String>,
) -> Result<(), String> {
    for file in &loader.files {
        let target = staging.join(relative(&file.path));
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map_err(|error| error.to_string())?;
        copy_verified(&source(file)?, file, &mut output)?;
    }
    Ok(())
}

fn write_record(root: &Path, record: &mut StoreRecord) -> Result<(), String> {
    writing(|| write_record_now(root, record))
}

fn write_record_now(root: &Path, record: &mut StoreRecord) -> Result<(), String> {
    record.schema = 1;
    let bytes = serde_json::to_vec_pretty(record).map_err(|error| error.to_string())?;
    let replace = safe_fs::validate_target(root, Path::new(RECORD))?;
    let mut temporary = tempfile::Builder::new()
        .prefix("pending-")
        .tempfile_in(root.join(native_root::ROOT))
        .map_err(|error| error.to_string())?;
    temporary
        .write_all(&bytes)
        .and_then(|_| temporary.as_file().sync_all())
        .map_err(|error| error.to_string())?;
    safe_fs::durable_rename(&temporary.into_temp_path(), &root.join(RECORD), replace)
}

/// The store channel the installed Loader came from, while it is still exactly what that channel installed.
pub(crate) fn loader_channel(root: &Path) -> Option<String> {
    let recorded = read_record(root).loader?;
    let loader = mod_update::installed_loader(root).ok()??;
    (recorded.files_sha256 == loader.manifest_sha256).then_some(recorded.channel)
}

// A rebuilt mod keeps its version, so the profile's pin of the archive it replaces gives way to the new one.
fn unpin(mut state: ProfileState, rebuilt: &[&NativeArchive]) -> ProfileState {
    if let Some(profile) = state.profile.as_mut() {
        profile.archives.retain(|pin| {
            !rebuilt.iter().any(|archive| {
                key(&pin.id) == key(&archive.id)
                    && pin.version == archive.version
                    && pin.sha256 != archive.sha256
            })
        });
    }
    state
}

// Hears an install's phase, how far it is and what it is on.
type Progress<'a> = &'a mut dyn FnMut(&str, u64, u64, Option<&str>);

// A new folder for this install's backup in `backups`, named by the time and channel.
pub(crate) fn backup_folder(backups: &Path, channel: &str) -> Result<PathBuf, String> {
    fs::create_dir_all(backups).map_err(|error| error.to_string())?;
    let stamp = crate::headless::compact(&crate::headless::now_iso());
    for attempt in 0..100 {
        let name = match attempt {
            0 => format!("{stamp}-{channel}"),
            _ => format!("{stamp}-{channel}-{attempt}"),
        };
        match fs::create_dir(backups.join(&name)) {
            Ok(()) => return Ok(backups.join(name)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("Could not create a backup folder: {error}")),
        }
    }
    Err("Could not create a backup folder.".into())
}

// Copies `files`, relative to `root`, to the same places under `folder`.
pub(crate) fn back_up(
    root: &Path,
    files: &[PathBuf],
    folder: &Path,
    progress: Progress,
) -> Result<(), String> {
    for (done, file) in files.iter().enumerate() {
        let shown = file.to_string_lossy();
        progress("backup", done as u64, files.len() as u64, Some(&shown));
        let target = folder.join(file);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        safe_fs::copy_durable(&root.join(file), &target)?;
    }
    Ok(())
}

// What a replaced copy keeps in the store's copy of its mod: its settings and saved data, and Virginia's private
// content, which no install replaces or removes.
fn is_kept(inside: &Path, package_path: &str) -> bool {
    mod_update::is_native_user_file(inside)
        || native_root::is_protected_content(&Path::new(package_path).join(inside))
}

// Moves what a replaced copy keeps from where it was set aside into the store's copy: its settings, which replace the
// store's defaults, only when `settings`. Private content already in place stays.
fn carry_kept(root: &Path, held: &Path, package_path: &str, settings: bool) -> Result<(), String> {
    if !held.is_dir() {
        return Ok(());
    }
    let mut files = Vec::new();
    safe_fs::collect_files(held, &mut files)?;
    for file in files {
        let inside = file.strip_prefix(held).map_err(|error| error.to_string())?;
        let setting = mod_update::is_native_user_file(inside);
        if !is_kept(inside, package_path) || setting && !settings {
            continue;
        }
        let target = Path::new(package_path).join(inside);
        safe_fs::create_parent_dirs(root, &target)?;
        let exists = safe_fs::validate_target(root, &target)?;
        if exists && !setting {
            continue;
        }
        safe_fs::durable_rename(&file, &root.join(&target), exists)?;
    }
    Ok(())
}

// After the pack ran, or stopped part way: each replaced copy whose mod the store installed gives it what it keeps,
// and a copy whose mod it didn't install goes back where it was. Returns the copies that could go neither way.
fn settle_replaced(
    root: &Path,
    set_aside: &[(usize, PathBuf, PathBuf)],
    installed: &dyn Fn(usize) -> Option<String>,
) -> Vec<PathBuf> {
    let mut left = Vec::new();
    let mut carried = HashSet::new();
    for (at, folder, held) in set_aside {
        let settled = match installed(*at) {
            Some(package_path) => {
                carry_kept(root, held, &package_path, carried.insert(*at)).is_ok()
            }
            None => !root.join(folder).exists() && fs::rename(held, root.join(folder)).is_ok(),
        };
        if !settled {
            left.push(folder.clone());
        }
    }
    left
}

// Moves folders back where they were, latest first.
fn put_back(moved: &[(PathBuf, PathBuf)]) {
    for (from, to) in moved.iter().rev() {
        let _ = fs::rename(to, from);
    }
}

/// Installs everything the channel has new, updated or rebuilt, or the one mod `only`: the Loader first, then the mods
/// in dependency order as one native pack under one recovery point. Every blob comes from `blobs` or an installed copy
/// and is checked against its SHA-256 before use; each mod's ZIP is built, and so verified, before anything installed
/// changes. `choices` may add replacing copies installed without the Manager, which are first backed up to a new
/// folder in `backups`, and enabling disabled mods. The caller holds the update lock. `progress` hears the phase, how
/// far it is and what it is on.
#[allow(clippy::too_many_arguments)]
pub(crate) fn install_locked(
    root: &Path,
    index: &StoreIndex,
    blobs: &Path,
    only: Option<&str>,
    choices: Choices,
    backups: &Path,
    stopped: StoppedCheck,
    progress: Progress,
) -> Result<StoreInstall, String> {
    let _known = safe_fs::remember_hashes();
    let mut watch = Stopwatch::new();
    let mut took = Durations::default();
    stopped()?;
    mod_update::recover_pending_updates(root)?;
    let state = reconcile(root, read_locked(root)?, stopped)?;
    if let Some(profile) = &state.profile {
        rollback::require_forward(profile)?;
    }
    let surveyed = survey(root, index, blobs, &state)?;
    let selection = select(index, &surveyed.check, only, choices)?;
    let source = |file: &StoreFile| -> Result<PathBuf, String> {
        let blob = blobs.join(&file.sha256);
        if blob.is_file() {
            return Ok(blob);
        }
        surveyed
            .installed
            .get(&file.sha256)
            .cloned()
            .ok_or_else(|| format!("{} ({}) has not been downloaded.", file.path, file.sha256))
    };
    let mods: Vec<&StoreMod> = selection
        .install
        .iter()
        .map(|&at| &index.mods[at])
        .collect();
    let status = |at: usize| surveyed.check.mods[at].status;

    let total: u64 = mods
        .iter()
        .flat_map(|item| &item.files)
        .map(|file| file.size)
        .sum();
    let size = |item: &StoreMod| item.files.iter().map(|file| file.size).sum::<u64>();
    took.verify = watch.lap();
    // Largest first, so the big mods don't finish last on one thread.
    let mut order: Vec<usize> = (0..mods.len()).collect();
    order.sort_by_key(|&at| std::cmp::Reverse(size(mods[at])));
    let mut built: Vec<Option<tempfile::TempPath>> = mods.iter().map(|_| None).collect();
    let mut done = 0;
    progress("prepare", 0, total, None);
    native_pack::in_parallel(
        &order,
        &|&at| build_zip(root, mods[at], &source),
        &mut |place, zip| {
            let at = order[place];
            built[at] = Some(zip?);
            done += size(mods[at]);
            progress("prepare", done, total, Some(&mods[at].id));
            Ok(())
        },
    )?;
    let zips: Vec<tempfile::TempPath> = built.into_iter().flatten().collect();
    let pack = if mods.is_empty() {
        None
    } else {
        let inspected = native_pack::prepare_archives(
            format!("Modstoke store ({})", index.channel),
            zips.iter()
                .map(|zip| zip.to_string_lossy().into_owned())
                .collect(),
            None,
            native_local::mods_layout(root),
        )?;
        for (item, archive) in mods.iter().zip(&inspected.archives) {
            matches_index(item, archive)?;
        }
        let document = inspected.preparation.document;
        native_pack_install::pending(state.profile.as_ref(), &document)?;
        Some((document, inspected.archives))
    };
    let archives = pack.as_ref().map_or(&[][..], |(_, archives)| archives);
    let rebuilt: Vec<&NativeArchive> = selection
        .install
        .iter()
        .zip(archives)
        .filter(|(&at, _)| status(at) == "rebuilt")
        .map(|(_, archive)| archive)
        .collect();
    let current = unpin(state, &rebuilt);
    took.build = watch.lap();

    // Nothing changes until every file a replacement takes away has a copy outside the folder.
    let replaced: Vec<usize> = selection
        .install
        .iter()
        .copied()
        .filter(|&at| status(at) == "unmanaged")
        .collect();
    let loader_backup = if selection.loader {
        surveyed.loader_backup.as_slice()
    } else {
        &[]
    };
    let mut taken = loader_backup.to_vec();
    taken.extend(
        replaced
            .iter()
            .flat_map(|&at| surveyed.prior[at].aside.iter().cloned()),
    );
    let backup = if taken.is_empty() {
        None
    } else {
        let folder = backup_folder(backups, &index.channel)?;
        let vortex = mod_update::vortex_paths(root);
        let (files, _) = measure(root, &taken, &vortex)?;
        back_up(root, &files, &folder, progress)?;
        Some(folder)
    };
    took.backup = watch.lap();
    let noted = |error: String| match &backup {
        Some(folder) => format!(
            "{error}\nWhat it replaced is backed up in {}.",
            folder.display()
        ),
        None => error,
    };

    // Enable what was asked and move replaced copies aside, then plan the pack on the folder as it will be. A refusal
    // puts everything back.
    let aside = if replaced.is_empty() {
        None
    } else {
        Some(
            tempfile::Builder::new()
                .prefix(".modstoke-store-")
                .tempdir_in(root)
                .map_err(|error| error.to_string())?,
        )
    };
    // Each replaced copy's folder and where it waits while the pack installs.
    let set_aside: Vec<(usize, PathBuf, PathBuf)> = aside
        .iter()
        .flat_map(|aside| {
            replaced
                .iter()
                .flat_map(|&at| {
                    surveyed.prior[at]
                        .aside
                        .iter()
                        .map(move |folder| (at, folder))
                })
                .enumerate()
                .map(|(number, (at, folder))| {
                    (at, folder.clone(), aside.path().join(number.to_string()))
                })
        })
        .collect();
    let mut moved = Vec::new();
    let mut prepare = || -> Result<(), String> {
        stopped()?;
        for &at in &selection.enable {
            let (from, to) = surveyed.prior[at]
                .enable
                .as_ref()
                .ok_or("A disabled mod has no folder to enable.")?;
            let (from, to) = (root.join(from), root.join(to));
            safe_fs::validate_directory(&from)?;
            fs::rename(&from, &to)
                .map_err(|error| format!("Could not enable {}: {error}", index.mods[at].id))?;
            moved.push((from, to));
        }
        for (_, folder, held) in &set_aside {
            let from = root.join(folder);
            fs::rename(&from, held)
                .map_err(|error| format!("Could not move {} aside: {error}", folder.display()))?;
            moved.push((from, held.clone()));
        }
        if !archives.is_empty() {
            native_local::prepare_many(root, current.profile.as_ref(), archives)?;
        }
        Ok(())
    };
    if let Err(error) = prepare() {
        put_back(&moved);
        return Err(error);
    }

    let writing = writing_time();
    let mut record = read_record(root);
    let installed = (|| -> Result<(), String> {
        if selection.loader {
            stopped()?;
            progress("loader", 0, 1, Some(LOADER_ID));
            // An obsolete file changed by hand would stop the update; the backup has it.
            for path in &surveyed.loader_obsolete {
                match fs::remove_file(root.join(path)) {
                    Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                        return Err(error.to_string())
                    }
                    _ => {}
                }
            }
            mod_update::replace_loader_files_locked(root, &mut |staging| {
                stage_loader(staging, &index.loader, &source)
            })?;
            progress("loader", 1, 1, Some(LOADER_ID));
        }
        if only.is_none() {
            let loader = mod_update::installed_loader(root)?
                .ok_or("The Loader has no file manifest after its install.")?;
            record.loader = Some(RecordedLoader {
                channel: index.channel.clone(),
                version: loader.version,
                files_sha256: loader.manifest_sha256,
            });
            write_record(root, &mut record)?;
        }
        if let Some((document, archives)) = &pack {
            let sources: Vec<&Path> = zips.iter().map(|zip| zip.as_ref()).collect();
            native_pack_install::apply_pack(
                root,
                unpin(read_locked(root)?, &rebuilt),
                document,
                &sources,
                archives,
                stopped,
                &mut |step, steps, id| progress("mods", step as u64, steps as u64, Some(id)),
            )?;
            progress("mods", 1, 1, None);
        }
        Ok(())
    })();
    // A replaced copy's mod is installed once the profile records the store's archive for it, or the pending pack
    // has applied it.
    let profile = read_locked(root).ok().and_then(|state| state.profile);
    let placed = |at: usize| -> Option<String> {
        let place = selection.install.iter().position(|&chosen| chosen == at)?;
        let archive = archives.get(place)?;
        let profile = profile.as_ref()?;
        let recorded = profile.packages.iter().any(|package| {
            package.id.eq_ignore_ascii_case(&archive.id)
                && package
                    .native
                    .as_ref()
                    .is_some_and(|native| native.sha256 == archive.sha256)
        });
        let applied = profile
            .pending_plan
            .iter()
            .flat_map(|plan| &plan.steps)
            .any(|step| {
                step.status == "applied" && step.package.id.eq_ignore_ascii_case(&archive.id)
            });
        (recorded || applied).then(|| archive.package_path.clone())
    };
    let left = settle_replaced(root, &set_aside, &placed);
    // What is left of the copies moved aside goes, unless a copy couldn't be settled; their backup stays.
    let waiting = match aside {
        Some(aside) if !left.is_empty() => Some(aside.into_path()),
        _ => None,
    };
    let installed = installed.and_then(|()| {
        if pack.is_some() {
            for (item, archive) in mods.iter().zip(archives) {
                record.mods.insert(
                    item.id.to_ascii_lowercase(),
                    RecordedMod {
                        channel: index.channel.clone(),
                        version: item.version.clone(),
                        archive_sha256: archive.sha256.clone(),
                    },
                );
            }
            write_record(root, &mut record)?;
        }
        Ok(())
    });
    if let Some(waiting) = waiting {
        let error = installed.err().unwrap_or_else(|| {
            "Installed, but not everything a replaced copy keeps could be moved into the store's copy."
                .into()
        });
        return Err(noted(format!(
            "{error}\n{} still wait{} in {}.",
            left.iter()
                .map(|folder| folder.display().to_string())
                .collect::<Vec<_>>()
                .join(", "),
            if left.len() == 1 { "s" } else { "" },
            waiting.display()
        )));
    }
    installed.map_err(noted)?;
    took.lock = (writing_time() - writing).as_millis() as u64;
    took.install = watch.lap().saturating_sub(took.lock);
    let mut replaced_names: Vec<String> = replaced
        .iter()
        .map(|&at| index.mods[at].id.clone())
        .collect();
    if !loader_backup.is_empty() {
        replaced_names.insert(0, LOADER_ID.into());
    }
    Ok(StoreInstall {
        loader: selection.loader.then(|| index.loader.version.clone()),
        mods: mods
            .iter()
            .map(|item| format!("{} {}", item.id, item.version))
            .collect(),
        enabled: selection
            .enable
            .iter()
            .map(|&at| index.mods[at].id.clone())
            .collect(),
        replaced: replaced_names,
        backup: backup.map(|folder| folder.to_string_lossy().into_owned()),
        skipped: selection.skipped,
        check: check(root, index, blobs)?,
        duration_ms: Durations {
            verify: took.verify + watch.lap(),
            total: watch.started.elapsed().as_millis() as u64,
            ..took
        },
    })
}

#[cfg(feature = "app")]
pub(crate) use app::*;

#[cfg(feature = "app")]
mod app {
    use super::*;
    use tauri::ipc::Channel;
    use tauri::Manager;

    #[derive(Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct StoreProgress {
        phase: String,
        done: u64,
        total: u64,
        item: Option<String>,
    }

    // Blobs are kept between installs, so an update downloads only what changed. Backups of replaced copies sit
    // beside them.
    fn data_folder(app: &tauri::AppHandle, name: &str) -> Result<PathBuf, String> {
        let folder = app
            .path()
            .app_local_data_dir()
            .map_err(|error| error.to_string())?
            .join(name);
        fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        Ok(folder)
    }

    #[tauri::command]
    pub async fn check_store(
        app: tauri::AppHandle,
        game_root: String,
        channel: String,
    ) -> Result<StoreCheck, String> {
        validate_channel(&channel)?;
        let bytes = crate::downloads::fetch_store_index(&channel).await?;
        let blobs = data_folder(&app, "store-cache")?;
        tauri::async_runtime::spawn_blocking(move || {
            let index = parse_index(&bytes, Some(&channel))?;
            let root = profile_root(&game_root, true)?;
            let _lock = mod_update::lock_updates(&root)?;
            check(&root, &index, &blobs)
        })
        .await
        .map_err(|error| error.to_string())?
    }

    #[derive(Serialize)]
    pub struct StoreUpdate {
        id: String,
        name: String,
        installed: String,
        version: String,
    }

    /// What the store has newer versions of. It only reads and takes no lock, so it never stands in an install's way.
    #[tauri::command]
    pub async fn read_store_updates(
        app: tauri::AppHandle,
        game_root: String,
        channel: String,
    ) -> Result<Vec<StoreUpdate>, String> {
        validate_channel(&channel)?;
        let bytes = crate::downloads::fetch_store_index(&channel).await?;
        let blobs = data_folder(&app, "store-cache")?;
        tauri::async_runtime::spawn_blocking(move || {
            let index = parse_index(&bytes, Some(&channel))?;
            let found = check(&profile_root(&game_root, true)?, &index, &blobs)?;
            let packages = std::iter::once(found.loader).chain(found.mods);
            Ok(packages.filter_map(newer).collect())
        })
        .await
        .map_err(|error| error.to_string())?
    }

    fn newer(package: PackageCheck) -> Option<StoreUpdate> {
        let installed = package.installed.filter(|version| !version.is_empty())?;
        let is_newer = match package.status {
            "update" | "rebuilt" => true,
            "unmanaged" => crate::gps5::is_older(&installed, &package.version),
            _ => false,
        };
        is_newer.then_some(StoreUpdate {
            id: package.id,
            name: package.name,
            installed,
            version: package.version,
        })
    }

    #[tauri::command]
    #[allow(clippy::too_many_arguments)]
    pub async fn install_store(
        app: tauri::AppHandle,
        game_root: String,
        channel: String,
        index_sha256: String,
        only: Option<String>,
        replace_unmanaged: bool,
        enable_disabled: bool,
        on_progress: Channel<StoreProgress>,
    ) -> Result<StoreInstall, String> {
        let choices = Choices {
            replace_unmanaged,
            enable_disabled,
        };
        validate_channel(&channel)?;
        let bytes = crate::downloads::fetch_store_index(&channel).await?;
        let index = parse_index(&bytes, Some(&channel))?;
        if index.sha256 != index_sha256 {
            return Err(
                "The store changed since it was checked. Check again before installing.".into(),
            );
        }
        let blobs = data_folder(&app, "store-cache")?;
        let backups = data_folder(&app, "store-backups")?;
        let root = profile_root(&game_root, true)?;
        let missing = {
            let (root, index, blobs, only) =
                (root.clone(), index.clone(), blobs.clone(), only.clone());
            tauri::async_runtime::spawn_blocking(move || {
                missing_blobs(&root, &index, &blobs, only.as_deref(), choices)
            })
            .await
            .map_err(|error| error.to_string())??
        };
        {
            let (blobs, on_progress) = (blobs.clone(), on_progress.clone());
            tauri::async_runtime::spawn_blocking(move || {
                download_all(
                    &missing,
                    &RETRY_DELAYS,
                    &|sha256, size, report| {
                        tauri::async_runtime::block_on(crate::downloads::download_store_blob(
                            sha256, size, &blobs, report,
                        ))
                    },
                    &mut |done, bytes, total| {
                        let _ = on_progress.send(StoreProgress {
                            phase: "download".into(),
                            done: bytes,
                            total,
                            item: Some(format!("{done} of {} files", missing.len())),
                        });
                    },
                )
            })
            .await
            .map_err(|error| error.to_string())??;
        }
        tauri::async_runtime::spawn_blocking(move || {
            native_local::require_stopped()?;
            let _lock = mod_update::acquire_update_lock(&root)?;
            install_locked(
                &root,
                &index,
                &blobs,
                only.as_deref(),
                choices,
                &backups,
                &native_local::require_stopped,
                &mut |phase, done, total, item| {
                    let _ = on_progress.send(StoreProgress {
                        phase: phase.into(),
                        done,
                        total,
                        item: item.map(str::to_owned),
                    });
                },
            )
        })
        .await
        .map_err(|error| error.to_string())?
    }

    #[tauri::command]
    pub async fn store_loader_channel(root: String) -> Result<Option<String>, String> {
        tauri::async_runtime::spawn_blocking(move || Ok(loader_channel(Path::new(&root))))
            .await
            .map_err(|error| error.to_string())?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    struct Mirror {
        folder: tempfile::TempDir,
    }

    impl Mirror {
        fn new() -> Self {
            let folder = tempfile::tempdir().unwrap();
            fs::create_dir(folder.path().join("blobs")).unwrap();
            Mirror { folder }
        }

        fn blobs(&self) -> PathBuf {
            self.folder.path().join("blobs")
        }

        fn file(&self, path: &str, bytes: &[u8]) -> Value {
            let sha256 = sha256_hex(bytes);
            fs::write(self.blobs().join(&sha256), bytes).unwrap();
            json!({ "path": path, "sha256": sha256, "size": bytes.len() })
        }
    }

    fn loader(mirror: &Mirror, version: &str) -> Value {
        loader_build(mirror, version, "")
    }

    fn loader_build(mirror: &Mirror, version: &str, build: &str) -> Value {
        let payload = [
            ("winhttp.dll", format!("host {version}")),
            (
                "doorstop_config.ini",
                "[General]\r\ntarget_assembly = Modstoke\\Runtime\\Modstoke.Bootstrap.dll\r\n"
                    .to_owned(),
            ),
            ("NOTICE", "notice".to_owned()),
            ("BepInEx/core/BepInEx.Core.dll", "bepinex".to_owned()),
            (
                "BepInEx/plugins/OpenACAILoader/Modstoke.Loader.dll",
                format!("core {version}{build}"),
            ),
        ];
        let listed: Vec<Value> = payload
            .iter()
            .map(|(path, text)| json!({ "path": path, "sha256": sha256_hex(text.as_bytes()), "size": text.len() }))
            .collect();
        let descriptor = json!({ "schema": 1, "id": LOADER_ID, "version": version }).to_string();
        let manifest = json!({ "schema": 1, "version": version, "files": listed }).to_string();
        let mut files: Vec<Value> = payload
            .iter()
            .map(|(path, text)| mirror.file(path, text.as_bytes()))
            .collect();
        for folder in ["BepInEx/plugins/OpenACAILoader", "Modstoke/Runtime"] {
            files.push(mirror.file(
                &format!("{folder}/openacai-loader.manifest.json"),
                descriptor.as_bytes(),
            ));
            files.push(mirror.file(
                &format!("{folder}/openacai-loader-files.json"),
                manifest.as_bytes(),
            ));
        }
        json!({ "id": LOADER_ID, "version": version, "files": files })
    }

    fn native_mod(
        mirror: &Mirror,
        id: &str,
        version: &str,
        requires: &[(&str, &str)],
        extra: &[(&str, &str)],
    ) -> Value {
        let folder: Vec<String> = id
            .split('.')
            .map(|part| part[..1].to_ascii_uppercase() + &part[1..])
            .collect();
        let folder = folder.join(".");
        let dependencies: Vec<Value> = requires
            .iter()
            .map(|(id, version)| json!({ "id": id, "version": version }))
            .collect();
        let mut manifest = json!({ "id": id, "name": id, "version": version,
            "assembly": format!("{folder}.dll"), "entryType": format!("{folder}.Plugin") });
        if !dependencies.is_empty() {
            manifest["modstokeDependencies"] =
                json!({ "schemaVersion": 1, "required": dependencies });
        }
        let mut files = vec![
            mirror.file("openacai.mod.json", manifest.to_string().as_bytes()),
            mirror.file(
                &format!("{folder}.dll"),
                format!("MZ {id} {version}").as_bytes(),
            ),
        ];
        for (path, text) in extra {
            files.push(mirror.file(path, text.as_bytes()));
        }
        json!({ "id": id, "name": id, "version": version, "folder": folder,
            "dependencies": dependencies, "files": files })
    }

    fn index(loader: Value, mods: Vec<Value>) -> Value {
        json!({ "schema": SCHEMA, "channel": "test", "published": "2026-12-17T23:59:00Z",
            "notes": "Test build.", "loader": loader, "mods": mods })
    }

    fn parse(value: &Value) -> Result<StoreIndex, String> {
        parse_index(value.to_string().as_bytes(), Some("test"))
    }

    fn game() -> (tempfile::TempDir, PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("SonsOfTheForest.exe"), b"").unwrap();
        let root = profile_root(&folder.path().to_string_lossy(), true).unwrap();
        (folder, root)
    }

    fn install(
        root: &Path,
        index: &StoreIndex,
        blobs: &Path,
        only: Option<&str>,
    ) -> Result<StoreInstall, String> {
        let backups = tempfile::tempdir().unwrap();
        install_with(root, index, blobs, only, Choices::default(), backups.path())
    }

    fn install_with(
        root: &Path,
        index: &StoreIndex,
        blobs: &Path,
        only: Option<&str>,
        choices: Choices,
        backups: &Path,
    ) -> Result<StoreInstall, String> {
        let _lock = mod_update::lock_updates(root).unwrap();
        install_locked(
            root,
            index,
            blobs,
            only,
            choices,
            backups,
            &|| Ok(()),
            &mut |_, _, _, _| {},
        )
    }

    // Copies a store package's files where a player extracting it by hand would put them.
    fn lay_out(root: &Path, mirror: &Mirror, folder: &str, package: &Value) {
        for file in package["files"].as_array().unwrap() {
            let target = root.join(folder).join(file["path"].as_str().unwrap());
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::copy(
                mirror.blobs().join(file["sha256"].as_str().unwrap()),
                target,
            )
            .unwrap();
        }
    }

    fn both() -> Choices {
        Choices {
            replace_unmanaged: true,
            enable_disabled: true,
        }
    }

    fn statuses(check: &StoreCheck) -> Vec<(&str, &str)> {
        std::iter::once(&check.loader)
            .chain(&check.mods)
            .map(|item| (item.id.as_str(), item.status))
            .collect()
    }

    #[test]
    fn reads_an_index_and_orders_mods_by_dependency() {
        let mirror = Mirror::new();
        let value = index(
            loader(&mirror, "0.4.8"),
            vec![
                native_mod(
                    &mirror,
                    "modstoke.dive",
                    "0.1.0",
                    &[("modstoke.sea", "0.1.0")],
                    &[],
                ),
                native_mod(&mirror, "modstoke.sea", "0.1.0", &[], &[]),
            ],
        );
        let parsed = parse(&value).unwrap();
        let order: Vec<_> = parsed.mods.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(order, ["modstoke.sea", "modstoke.dive"]);
        assert_eq!(parsed.sha256, sha256_hex(value.to_string().as_bytes()));
        assert!(parse_index(value.to_string().as_bytes(), Some("stable"))
            .err()
            .unwrap()
            .contains("names the test channel"));
    }

    #[test]
    fn refuses_what_the_format_does_not_allow() {
        let mirror = Mirror::new();
        let good = index(
            loader(&mirror, "0.4.8"),
            vec![native_mod(&mirror, "modstoke.sea", "0.1.0", &[], &[])],
        );
        let refuse = |change: &dyn Fn(&mut Value), expected: &str| {
            let mut value = good.clone();
            change(&mut value);
            let error = parse(&value).err().unwrap_or_default();
            assert!(error.contains(expected), "{expected}: {error}");
        };
        refuse(&|value| value["extra"] = json!(1), "unknown field");
        refuse(
            &|value| value["mods"][0]["files"][0]["mode"] = json!(1),
            "unknown field",
        );
        refuse(
            &|value| value["schema"] = json!("modstoke.store/2"),
            "this Manager reads",
        );
        refuse(
            &|value| value["mods"][0]["files"][1]["path"] = json!("../escape.dll"),
            "unsafe path",
        );
        refuse(
            &|value| value["mods"][0]["files"][1]["path"] = json!("defs\\a.json"),
            "unsafe path",
        );
        refuse(
            &|value| value["loader"]["files"][0]["path"] = json!("C:/Windows/a.dll"),
            "unsafe path",
        );
        refuse(
            &|value| value["mods"][0]["files"][1]["path"] = json!("OPENACAI.MOD.JSON"),
            "more than once",
        );
        refuse(
            &|value| value["mods"][0]["files"][1]["size"] = json!(MAX_FILE_BYTES + 1),
            "over 4 GiB",
        );
        refuse(
            &|value| value["mods"][0]["files"][1]["sha256"] = json!("AB".repeat(32)),
            "lowercase SHA-256",
        );
        refuse(
            &|value| {
                value["mods"][0]["dependencies"] =
                    json!([{ "id": "modstoke.client", "version": "0.4.3" }])
            },
            "doesn't have",
        );
        let copies = |count: usize, rename: bool| {
            move |value: &mut Value| {
                let first = value["mods"][0].clone();
                let mods = value["mods"].as_array_mut().unwrap();
                for at in 0..count {
                    let mut copy = first.clone();
                    if rename {
                        copy["id"] = json!(format!("modstoke.copy{at}"));
                        copy["folder"] = json!(format!("Modstoke.Copy{at}"));
                    }
                    let file = copy["files"][1].clone();
                    for number in 0..7000 {
                        let mut data = file.clone();
                        data["path"] = json!(format!("data/{number}.bin"));
                        copy["files"].as_array_mut().unwrap().push(data);
                    }
                    mods.push(copy);
                }
            }
        };
        refuse(&copies(1, false), "more than once");
        refuse(&copies(3, true), "more than 20000 files");
        refuse(
            &|value| {
                let file = value["mods"][0]["files"][1].clone();
                for number in 0..MAX_MOD_FILES {
                    let mut data = file.clone();
                    data["path"] = json!(format!("data/{number}.bin"));
                    value["mods"][0]["files"].as_array_mut().unwrap().push(data);
                }
            },
            "more than 64 dependencies or 8192 files",
        );
        refuse(
            &|value| {
                value["loader"]["files"]
                    .as_array_mut()
                    .unwrap()
                    .retain(|file| file["path"] != "BepInEx/core/BepInEx.Core.dll")
            },
            "BepInEx.Core.dll",
        );
    }

    #[test]
    fn copies_only_verified_bytes() {
        let mirror = Mirror::new();
        let file: StoreFile = serde_json::from_value(mirror.file("a.bin", b"bytes")).unwrap();
        let mut output = Vec::new();
        copy_verified(&mirror.blobs().join(&file.sha256), &file, &mut output).unwrap();
        assert_eq!(output, b"bytes");
        fs::write(mirror.blobs().join(&file.sha256), b"other").unwrap();
        assert!(
            copy_verified(&mirror.blobs().join(&file.sha256), &file, &mut Vec::new())
                .err()
                .unwrap()
                .contains("SHA-256 differs")
        );
        fs::write(mirror.blobs().join(&file.sha256), b"bytes and more").unwrap();
        assert!(copy_verified(&mirror.blobs().join(&file.sha256), &file, &mut Vec::new()).is_err());
    }

    #[test]
    fn installs_updates_and_leaves_other_mods_alone() {
        let mirror = Mirror::new();
        let (_game, root) = game();
        let first = parse(&index(
            loader(&mirror, "0.4.8"),
            vec![
                native_mod(
                    &mirror,
                    "modstoke.sea",
                    "0.1.0",
                    &[],
                    &[("config/sea.cfg", "default"), ("old.bin", "old")],
                ),
                native_mod(
                    &mirror,
                    "modstoke.dive",
                    "0.1.0",
                    &[("modstoke.sea", "0.1.0")],
                    &[],
                ),
            ],
        ))
        .unwrap();
        let before = check(&root, &first, &mirror.blobs()).unwrap();
        assert_eq!(
            statuses(&before),
            [
                (LOADER_ID, "new"),
                ("modstoke.sea", "new"),
                ("modstoke.dive", "new")
            ]
        );
        assert_eq!(before.download_bytes, 0);
        let empty = tempfile::tempdir().unwrap();
        // Nine Loader files, whose two manifest copies share blobs, and six mod files.
        assert_eq!(
            missing_blobs(&root, &first, empty.path(), None, Choices::default())
                .unwrap()
                .len(),
            13
        );

        let installed = install(&root, &first, &mirror.blobs(), None).unwrap();
        assert_eq!(installed.loader.as_deref(), Some("0.4.8"));
        assert_eq!(
            installed.mods,
            ["modstoke.sea 0.1.0", "modstoke.dive 0.1.0"]
        );
        assert!(statuses(&installed.check)
            .iter()
            .all(|(_, status)| *status == "current"));
        assert_eq!(fs::read(root.join("winhttp.dll")).unwrap(), b"host 0.4.8");
        assert!(root.join("Modstoke/Mods/Modstoke.Sea/old.bin").is_file());
        assert_eq!(loader_channel(&root).as_deref(), Some("test"));

        // A mod installed some other way, and a setting the player changed.
        fs::create_dir_all(root.join("Modstoke/Mods/Other")).unwrap();
        fs::write(root.join("Modstoke/Mods/Other/openacai.mod.json"),
            json!({ "id": "other.mod", "name": "Other", "version": "1.0.0", "assembly": "Other.dll", "entryType": "Other.Plugin" }).to_string()).unwrap();
        fs::write(root.join("Modstoke/Mods/Other/Other.dll"), b"MZ").unwrap();
        fs::write(
            root.join("Modstoke/Mods/Modstoke.Sea/config/sea.cfg"),
            b"mine",
        )
        .unwrap();

        let second = parse(&index(
            loader(&mirror, "0.4.9"),
            vec![
                native_mod(
                    &mirror,
                    "modstoke.sea",
                    "0.2.0",
                    &[],
                    &[("config/sea.cfg", "new default")],
                ),
                native_mod(
                    &mirror,
                    "modstoke.dive",
                    "0.1.0",
                    &[("modstoke.sea", "0.1.0")],
                    &[],
                ),
            ],
        ));
        assert!(second
            .err()
            .unwrap()
            .contains("requires modstoke.sea 0.1.0"));
        let second = parse(&index(
            loader(&mirror, "0.4.9"),
            vec![
                native_mod(
                    &mirror,
                    "modstoke.sea",
                    "0.2.0",
                    &[],
                    &[("config/sea.cfg", "new default")],
                ),
                native_mod(
                    &mirror,
                    "modstoke.dive",
                    "0.1.1",
                    &[("modstoke.sea", "0.2.0")],
                    &[],
                ),
            ],
        ))
        .unwrap();
        let pending = check(&root, &second, &mirror.blobs()).unwrap();
        assert_eq!(
            statuses(&pending),
            [
                (LOADER_ID, "update"),
                ("modstoke.sea", "update"),
                ("modstoke.dive", "update")
            ]
        );
        assert_eq!(pending.mods[0].removes, 1);
        assert_eq!(pending.kept.len(), 1);
        assert_eq!(pending.kept[0].id, "other.mod");
        // The Loader record stops matching once the Loader's files are not the store's.
        let updated = install(&root, &second, &mirror.blobs(), None).unwrap();
        assert_eq!(updated.mods, ["modstoke.sea 0.2.0", "modstoke.dive 0.1.1"]);
        assert!(statuses(&updated.check)
            .iter()
            .all(|(_, status)| *status == "current"));
        assert_eq!(fs::read(root.join("winhttp.dll")).unwrap(), b"host 0.4.9");
        assert!(!root.join("Modstoke/Mods/Modstoke.Sea/old.bin").exists());
        assert_eq!(
            fs::read(root.join("Modstoke/Mods/Modstoke.Sea/config/sea.cfg")).unwrap(),
            b"mine"
        );
        assert!(root.join("Modstoke/Mods/Other/Other.dll").is_file());
        assert_eq!(loader_channel(&root).as_deref(), Some("test"));
        fs::write(
            root.join("Modstoke/Runtime/openacai-loader-files.json"),
            b"{}",
        )
        .unwrap();
        assert_eq!(loader_channel(&root), None);
    }

    #[test]
    fn installs_into_a_modstoke_home() {
        let mirror = Mirror::new();
        let game = tempfile::tempdir().unwrap();
        fs::write(game.path().join("SonsOfTheForest.exe"), b"MZ").unwrap();
        let home = tempfile::tempdir().unwrap();
        fs::create_dir_all(home.path().join("Modstoke/Runtime")).unwrap();
        fs::write(
            home.path().join(modstoke_home::RECORD),
            format!(
                "game\t{}\nexe\tSonsOfTheForest.exe\n",
                game.path().display()
            ),
        )
        .unwrap();
        let root = profile_root(&home.path().to_string_lossy(), true).unwrap();
        let index = parse(&index(
            loader(&mirror, "0.4.8"),
            vec![native_mod(&mirror, "modstoke.sea", "0.1.0", &[], &[])],
        ))
        .unwrap();
        let installed = install(&root, &index, &mirror.blobs(), None).unwrap();
        assert!(statuses(&installed.check)
            .iter()
            .all(|(_, status)| *status == "current"));
        assert!(root.join("boot/winhttp.dll").is_file());
        assert!(root.join("from-game-folder/NOTICE").is_file());
        assert!(fs::read_to_string(root.join("boot/doorstop_config.ini"))
            .unwrap()
            .contains("..\\Modstoke\\Runtime"));
        assert!(root
            .join("Modstoke/Mods/Modstoke.Sea/Modstoke.Sea.dll")
            .is_file());
        assert_eq!(loader_channel(&root).as_deref(), Some("test"));
        assert_eq!(fs::read_dir(game.path()).unwrap().count(), 1);
    }

    #[test]
    fn downloads_what_an_installed_copy_no_longer_matches() {
        let mirror = Mirror::new();
        let (_game, root) = game();
        let assets = [("assets/a.bin", "a"), ("assets/b.bin", "b")];
        let sea = |version| native_mod(&mirror, "modstoke.sea", version, &[], &assets);
        let first = parse(&index(loader(&mirror, "0.4.8"), vec![sea("0.1.0")])).unwrap();
        install(&root, &first, &mirror.blobs(), None).unwrap();
        fs::write(
            root.join("Modstoke/Mods/Modstoke.Sea/assets/b.bin"),
            b"changed",
        )
        .unwrap();

        let second = parse(&index(loader(&mirror, "0.4.8"), vec![sea("0.2.0")])).unwrap();
        let empty = tempfile::tempdir().unwrap();
        let missing: Vec<_> = missing_blobs(&root, &second, empty.path(), None, Choices::default())
            .unwrap()
            .into_iter()
            .map(|(sha256, _)| sha256)
            .collect();
        // The new manifest and DLL, and the asset that changed on disk.
        assert_eq!(missing.len(), 3);
        assert!(missing.contains(&sha256_hex(b"b")));
        assert!(!missing.contains(&sha256_hex(b"a")));
        // As any Manager update, it leaves a mod whose files were changed by hand alone.
        let error = install(&root, &second, &mirror.blobs(), None)
            .err()
            .unwrap();
        assert!(error.contains("changed or is missing"), "{error}");
        fs::write(root.join("Modstoke/Mods/Modstoke.Sea/assets/b.bin"), b"b").unwrap();
        install(&root, &second, &mirror.blobs(), None).unwrap();
    }

    #[test]
    fn a_bad_blob_changes_nothing() {
        let mirror = Mirror::new();
        let (_game, root) = game();
        let value = index(
            loader(&mirror, "0.4.8"),
            vec![native_mod(&mirror, "modstoke.sea", "0.1.0", &[], &[])],
        );
        let parsed = parse(&value).unwrap();
        let dll = &parsed.mods[0].files[1].sha256;
        fs::write(mirror.blobs().join(dll), b"tampered").unwrap();
        let error = install(&root, &parsed, &mirror.blobs(), None)
            .err()
            .unwrap();
        assert!(error.contains("SHA-256 differs"), "{error}");
        assert!(!root.join("winhttp.dll").exists());
        assert!(!root.join("Modstoke/Mods").exists());
        assert!(read_locked(&root).unwrap().profile.is_none());
    }

    #[test]
    fn leaves_unversioned_changes_and_unmanaged_copies_alone() {
        let mirror = Mirror::new();
        let (_game, root) = game();
        let sea = native_mod(&mirror, "modstoke.sea", "0.1.0", &[], &[]);
        let first = parse(&index(loader(&mirror, "0.4.8"), vec![sea.clone()])).unwrap();
        install(&root, &first, &mirror.blobs(), None).unwrap();
        // As if the Manager had installed it some other way.
        fs::remove_file(root.join(RECORD)).unwrap();

        let changed = parse(&index(
            loader(&mirror, "0.4.8"),
            vec![native_mod(
                &mirror,
                "modstoke.sea",
                "0.1.0",
                &[],
                &[("new.bin", "new")],
            )],
        ))
        .unwrap();
        let status = check(&root, &changed, &mirror.blobs()).unwrap();
        assert_eq!(status.mods[0].status, "blocked");
        assert!(
            install(&root, &changed, &mirror.blobs(), Some("modstoke.sea"))
                .err()
                .unwrap()
                .contains("without a new version")
        );

        let (_other, manual) = game();
        fs::create_dir_all(manual.join("Modstoke/Mods/Modstoke.Sea")).unwrap();
        fs::write(manual.join("Modstoke/Mods/Modstoke.Sea/openacai.mod.json"),
            json!({ "id": "modstoke.sea", "name": "Sea", "version": "0.0.9", "assembly": "Modstoke.Sea.dll", "entryType": "Sea.Plugin" }).to_string()).unwrap();
        fs::write(
            manual.join("Modstoke/Mods/Modstoke.Sea/Modstoke.Sea.dll"),
            b"MZ",
        )
        .unwrap();
        let status = check(&manual, &first, &mirror.blobs()).unwrap();
        assert_eq!(status.mods[0].status, "unmanaged");
        assert!(status.mods[0]
            .reason
            .as_deref()
            .unwrap()
            .contains("without the Manager"));
        // Installing everything still installs the Loader and leaves the blocked mod as it was.
        let result = install(&manual, &first, &mirror.blobs(), None).unwrap();
        assert_eq!(result.loader.as_deref(), Some("0.4.8"));
        assert_eq!(result.skipped.len(), 1);
        assert_eq!(
            fs::read(manual.join("Modstoke/Mods/Modstoke.Sea/Modstoke.Sea.dll")).unwrap(),
            b"MZ"
        );
    }

    #[test]
    fn rebuilds_the_stores_own_copies_under_the_same_version() {
        let mirror = Mirror::new();
        let (_game, root) = game();
        let sea = |extra: &[(&str, &str)]| native_mod(&mirror, "modstoke.sea", "0.1.0", &[], extra);
        let first = parse(&index(
            loader(&mirror, "0.4.8"),
            vec![sea(&[("config/sea.cfg", "default"), ("old.bin", "old")])],
        ))
        .unwrap();
        install(&root, &first, &mirror.blobs(), None).unwrap();
        let sea_folder = root.join("Modstoke/Mods/Modstoke.Sea");
        fs::write(sea_folder.join("config/sea.cfg"), b"mine").unwrap();

        let second = parse(&index(
            loader_build(&mirror, "0.4.8", " rebuilt"),
            vec![sea(&[("config/sea.cfg", "default"), ("new.bin", "new")])],
        ))
        .unwrap();
        let pending = check(&root, &second, &mirror.blobs()).unwrap();
        assert_eq!(
            statuses(&pending),
            [(LOADER_ID, "rebuilt"), ("modstoke.sea", "rebuilt")]
        );
        let rebuilt = install(&root, &second, &mirror.blobs(), None).unwrap();
        assert_eq!(rebuilt.loader.as_deref(), Some("0.4.8"));
        assert_eq!(rebuilt.mods, ["modstoke.sea 0.1.0"]);
        assert!(statuses(&rebuilt.check)
            .iter()
            .all(|(_, status)| *status == "current"));
        assert_eq!(
            fs::read(root.join("BepInEx/plugins/OpenACAILoader/Modstoke.Loader.dll")).unwrap(),
            b"core 0.4.8 rebuilt"
        );
        assert!(!sea_folder.join("old.bin").exists());
        assert!(sea_folder.join("new.bin").is_file());
        assert_eq!(
            fs::read(sea_folder.join("config/sea.cfg")).unwrap(),
            b"mine"
        );
        // The profile keeps one archive per version: the rebuilt one.
        let state = read_locked(&root).unwrap();
        let profile = state.profile.as_ref().unwrap();
        let pins: Vec<_> = profile
            .archives
            .iter()
            .filter(|pin| pin.id == "modstoke.sea")
            .collect();
        let installed = native_local::known_package(Some(profile), "modstoke.sea")
            .and_then(|package| package.native.as_ref())
            .unwrap();
        assert_eq!(pins.len(), 1);
        assert_eq!(pins[0].sha256, installed.sha256);
        assert!(from_store(&read_record(&root), installed));
    }

    #[test]
    fn replaces_copies_installed_without_the_manager_when_asked() {
        let mirror = Mirror::new();
        let (_game, root) = game();
        let backups = tempfile::tempdir().unwrap();
        let sea = native_mod(
            &mirror,
            "modstoke.sea",
            "0.1.0",
            &[],
            &[("config/sea.cfg", "default")],
        );
        let dive = native_mod(
            &mirror,
            "modstoke.dive",
            "0.1.0",
            &[("modstoke.sea", "0.1.0")],
            &[],
        );
        let store = parse(&index(
            loader(&mirror, "0.4.8"),
            vec![sea.clone(), dive.clone()],
        ))
        .unwrap();

        // An older Loader extracted by hand, one file since swapped for a local build, and the player's settings.
        lay_out(&root, &mirror, "", &loader(&mirror, "0.4.7"));
        let core = root.join("BepInEx/plugins/OpenACAILoader/Modstoke.Loader.dll");
        fs::write(&core, b"local build").unwrap();
        fs::create_dir_all(root.join("BepInEx/config")).unwrap();
        fs::write(root.join("BepInEx/config/BepInEx.cfg"), b"player").unwrap();
        // The channel's mods extracted by hand: one with a changed DLL, saved data and its own settings, one disabled.
        let sea_folder = root.join("Modstoke/Mods/Modstoke.Sea");
        lay_out(&root, &mirror, "Modstoke/Mods/Modstoke.Sea", &sea);
        fs::write(sea_folder.join("Modstoke.Sea.dll"), b"MZ hand").unwrap();
        fs::write(sea_folder.join("config/sea.cfg"), b"mine").unwrap();
        fs::create_dir_all(sea_folder.join("userdata")).unwrap();
        fs::write(sea_folder.join("userdata/reef.json"), b"progress").unwrap();
        lay_out(
            &root,
            &mirror,
            "Modstoke/Mods/Modstoke.Dive.disabled",
            &dive,
        );
        // And a mod the channel doesn't have.
        fs::create_dir_all(root.join("Modstoke/Mods/Other")).unwrap();
        fs::write(root.join("Modstoke/Mods/Other/openacai.mod.json"),
            json!({ "id": "other.mod", "name": "Other", "version": "1.0.0", "assembly": "Other.dll", "entryType": "Other.Plugin" }).to_string()).unwrap();
        fs::write(root.join("Modstoke/Mods/Other/Other.dll"), b"MZ").unwrap();

        let found = check(&root, &store, &mirror.blobs()).unwrap();
        assert_eq!(
            statuses(&found),
            [
                (LOADER_ID, "unmanaged"),
                ("modstoke.sea", "unmanaged"),
                ("modstoke.dive", "unmanaged")
            ]
        );
        assert_eq!(
            found.loader.replaces,
            ["BepInEx/plugins/OpenACAILoader/Modstoke.Loader.dll"]
        );
        assert_eq!(found.loader.backup_bytes, 11);
        assert_eq!(found.mods[0].replaces, ["Modstoke/Mods/Modstoke.Sea"]);
        assert!(found.mods[0].backup_bytes > 0);
        assert!(found.mods[1].disabled);
        assert_eq!(found.kept[0].id, "other.mod");

        let refused = install(&root, &store, &mirror.blobs(), None).err().unwrap();
        assert!(refused.contains("Choose to replace"), "{refused}");
        assert_eq!(fs::read(&core).unwrap(), b"local build");

        // Replacing without enabling leaves the disabled copy as it is.
        let replace = Choices {
            replace_unmanaged: true,
            enable_disabled: false,
        };
        let first = install_with(
            &root,
            &store,
            &mirror.blobs(),
            None,
            replace,
            backups.path(),
        )
        .unwrap();
        assert_eq!(first.loader.as_deref(), Some("0.4.8"));
        assert_eq!(first.mods, ["modstoke.sea 0.1.0"]);
        assert_eq!(first.replaced, [LOADER_ID, "modstoke.sea"]);
        assert_eq!(first.skipped.len(), 1);
        assert!(first.skipped[0].contains("disabled"));
        assert_eq!(fs::read(&core).unwrap(), b"core 0.4.8");
        assert_eq!(
            fs::read(root.join("BepInEx/config/BepInEx.cfg")).unwrap(),
            b"player"
        );
        assert_eq!(
            fs::read(sea_folder.join("Modstoke.Sea.dll")).unwrap(),
            b"MZ modstoke.sea 0.1.0"
        );
        assert_eq!(
            fs::read(sea_folder.join("config/sea.cfg")).unwrap(),
            b"mine"
        );
        assert_eq!(
            fs::read(sea_folder.join("userdata/reef.json")).unwrap(),
            b"progress"
        );
        let backup = PathBuf::from(first.backup.unwrap());
        assert!(backup.starts_with(backups.path()));
        assert_eq!(
            fs::read(backup.join("BepInEx/plugins/OpenACAILoader/Modstoke.Loader.dll")).unwrap(),
            b"local build"
        );
        assert_eq!(
            fs::read(backup.join("Modstoke/Mods/Modstoke.Sea/Modstoke.Sea.dll")).unwrap(),
            b"MZ hand"
        );
        assert!(root.join("Modstoke/Mods/Modstoke.Dive.disabled").is_dir());

        let second =
            install_with(&root, &store, &mirror.blobs(), None, both(), backups.path()).unwrap();
        // The pack carries what dive requires.
        assert_eq!(second.mods, ["modstoke.sea 0.1.0", "modstoke.dive 0.1.0"]);
        assert_eq!(second.replaced, ["modstoke.dive"]);
        assert!(statuses(&second.check)
            .iter()
            .all(|(_, status)| *status == "current"));
        assert!(!root.join("Modstoke/Mods/Modstoke.Dive.disabled").exists());
        assert!(root
            .join("Modstoke/Mods/Modstoke.Dive/Modstoke.Dive.dll")
            .is_file());
        assert!(root.join("Modstoke/Mods/Other/Other.dll").is_file());
        assert_eq!(loader_channel(&root).as_deref(), Some("test"));
        let record = read_record(&root);
        assert_eq!(
            record.mods.keys().collect::<Vec<_>>(),
            ["modstoke.dive", "modstoke.sea"]
        );
        // Nothing moved aside is left in the folder.
        assert!(!fs::read_dir(&root).unwrap().any(|entry| entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".modstoke-store-")));
    }

    #[test]
    fn a_refused_replacement_puts_everything_back() {
        let mirror = Mirror::new();
        let (_game, root) = game();
        let backups = tempfile::tempdir().unwrap();
        let tide = native_mod(&mirror, "modstoke.tide", "0.1.0", &[], &[]);
        let first = parse(&index(loader(&mirror, "0.4.8"), vec![tide.clone()])).unwrap();
        install(&root, &first, &mirror.blobs(), None).unwrap();
        native_cli::set_enabled_locked(&root, "modstoke.tide", false).unwrap();
        // A hand-installed copy another mod depends on at its own version.
        lay_out(
            &root,
            &mirror,
            "Modstoke/Mods/Modstoke.Sea",
            &native_mod(&mirror, "modstoke.sea", "0.0.9", &[], &[]),
        );
        fs::create_dir_all(root.join("Modstoke/Mods/Other")).unwrap();
        fs::write(root.join("Modstoke/Mods/Other/openacai.mod.json"),
            json!({ "id": "other.mod", "name": "Other", "version": "1.0.0", "assembly": "Other.dll", "entryType": "Other.Plugin",
                "modstokeDependencies": { "schemaVersion": 1, "required": [{ "id": "modstoke.sea", "version": "0.0.9" }] } }).to_string()).unwrap();
        fs::write(root.join("Modstoke/Mods/Other/Other.dll"), b"MZ").unwrap();

        let second = parse(&index(
            loader(&mirror, "0.4.8"),
            vec![tide, native_mod(&mirror, "modstoke.sea", "0.1.0", &[], &[])],
        ))
        .unwrap();
        let found = check(&root, &second, &mirror.blobs()).unwrap();
        assert_eq!(
            statuses(&found),
            [
                (LOADER_ID, "current"),
                ("modstoke.sea", "unmanaged"),
                ("modstoke.tide", "current")
            ]
        );
        assert!(found.mods[1].disabled);
        let error = install_with(
            &root,
            &second,
            &mirror.blobs(),
            None,
            both(),
            backups.path(),
        )
        .err()
        .unwrap();
        assert!(error.contains("other.mod requires"), "{error}");
        assert_eq!(
            fs::read(root.join("Modstoke/Mods/Modstoke.Sea/Modstoke.Sea.dll")).unwrap(),
            b"MZ modstoke.sea 0.0.9"
        );
        assert!(root.join("Modstoke/Mods/Modstoke.Tide.disabled").is_dir());
        assert!(!root.join("Modstoke/Mods/Modstoke.Tide").exists());
        let after = check(&root, &second, &mirror.blobs()).unwrap();
        assert_eq!(statuses(&after), statuses(&found));

        // Enabling alone needs no replacement.
        let only_tide = install_with(
            &root,
            &second,
            &mirror.blobs(),
            Some("modstoke.tide"),
            both(),
            backups.path(),
        )
        .unwrap();
        assert_eq!(only_tide.enabled, ["modstoke.tide"]);
        assert!(only_tide.mods.is_empty() && only_tide.backup.is_none());
        assert!(root
            .join("Modstoke/Mods/Modstoke.Tide/Modstoke.Tide.dll")
            .is_file());
    }

    // Virginia's private assets, which the store never carries.
    fn private_assets(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let assets = [
            (
                "assets/virginia-body-4k.png",
                (0..50_000u32).flat_map(|n| n.to_le_bytes()).collect(),
            ),
            (
                "assets/virginia-presentation.json",
                b"{\"look\":1}".to_vec(),
            ),
        ];
        assets
            .into_iter()
            .map(|(path, bytes)| {
                let path = folder.join(path);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(&path, &bytes).unwrap();
                (path, bytes)
            })
            .collect()
    }

    fn still_there(assets: &[(PathBuf, Vec<u8>)]) {
        for (path, bytes) in assets {
            assert_eq!(&fs::read(path).unwrap(), bytes, "{}", path.display());
        }
    }

    #[test]
    fn keeps_virginias_private_content_through_every_install() {
        let mirror = Mirror::new();
        let (_game, root) = game();
        let backups = tempfile::tempdir().unwrap();
        let virginia = |version: &str, extra: &[(&str, &str)]| {
            native_mod(&mirror, "modstoke.virginia", version, &[], extra)
        };
        let folder = root.join("Modstoke/Mods/Modstoke.Virginia");
        // Extracted by hand, with the private assets and a file the store doesn't list.
        lay_out(
            &root,
            &mirror,
            "Modstoke/Mods/Modstoke.Virginia",
            &virginia("0.2.0", &[("old.bin", "old")]),
        );
        fs::write(folder.join("hand.bin"), b"hand").unwrap();
        let assets = private_assets(&folder);

        let store = parse(&index(
            loader(&mirror, "0.4.8"),
            vec![virginia("0.2.0", &[("old.bin", "old")])],
        ))
        .unwrap();
        assert_eq!(
            statuses(&check(&root, &store, &mirror.blobs()).unwrap())[1],
            ("modstoke.virginia", "unmanaged")
        );
        let replaced =
            install_with(&root, &store, &mirror.blobs(), None, both(), backups.path()).unwrap();
        assert_eq!(replaced.replaced, ["modstoke.virginia"]);
        still_there(&assets);
        assert!(!folder.join("hand.bin").exists());
        assert!(folder.join("old.bin").is_file());
        let backup = PathBuf::from(replaced.backup.unwrap());
        assert!(backup
            .join("Modstoke/Mods/Modstoke.Virginia/assets/virginia-body-4k.png")
            .is_file());
        assert!(!fs::read_dir(&root).unwrap().any(|entry| entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".modstoke-store-")));

        // The store's own copy rebuilt under the same version, then a new version: the assets stay.
        let rebuilt = parse(&index(
            loader(&mirror, "0.4.8"),
            vec![virginia("0.2.0", &[("new.bin", "new")])],
        ))
        .unwrap();
        assert_eq!(
            statuses(&check(&root, &rebuilt, &mirror.blobs()).unwrap())[1],
            ("modstoke.virginia", "rebuilt")
        );
        install(&root, &rebuilt, &mirror.blobs(), None).unwrap();
        still_there(&assets);
        assert!(!folder.join("old.bin").exists());
        assert!(folder.join("new.bin").is_file());
        let update = parse(&index(
            loader(&mirror, "0.4.8"),
            vec![virginia("0.3.0", &[])],
        ))
        .unwrap();
        install(&root, &update, &mirror.blobs(), None).unwrap();
        still_there(&assets);
        assert!(!folder.join("new.bin").exists());

        // A disabled copy replaced and enabled brings them along.
        let (_other, root) = game();
        let disabled = root.join("Modstoke/Mods/Modstoke.Virginia.disabled");
        lay_out(
            &root,
            &mirror,
            "Modstoke/Mods/Modstoke.Virginia.disabled",
            &virginia("0.2.0", &[]),
        );
        let assets = private_assets(&disabled);
        install_with(
            &root,
            &update,
            &mirror.blobs(),
            None,
            both(),
            backups.path(),
        )
        .unwrap();
        assert!(!disabled.exists());
        let enabled = root.join("Modstoke/Mods/Modstoke.Virginia");
        for (path, bytes) in &assets {
            let moved = enabled.join(path.strip_prefix(&disabled).unwrap());
            assert_eq!(&fs::read(moved).unwrap(), bytes);
        }
    }

    #[test]
    fn an_install_that_stops_puts_replaced_copies_back() {
        let mirror = Mirror::new();
        let (_game, root) = game();
        let backups = tempfile::tempdir().unwrap();
        let virginia = native_mod(&mirror, "modstoke.virginia", "0.2.0", &[], &[]);
        let store = parse(&index(loader(&mirror, "0.4.8"), vec![virginia.clone()])).unwrap();
        install(
            &root,
            &parse(&index(loader(&mirror, "0.4.8"), vec![])).unwrap(),
            &mirror.blobs(),
            None,
        )
        .unwrap();
        let folder = root.join("Modstoke/Mods/Modstoke.Virginia");
        lay_out(&root, &mirror, "Modstoke/Mods/Modstoke.Virginia", &virginia);
        fs::write(folder.join("hand.bin"), b"hand").unwrap();
        let assets = private_assets(&folder);

        // The game starts once the copy is set aside, before the pack installs anything.
        let _lock = mod_update::lock_updates(&root).unwrap();
        let error = install_locked(
            &root,
            &store,
            &mirror.blobs(),
            None,
            both(),
            backups.path(),
            &|| match folder.exists() {
                true => Ok(()),
                false => Err("The game started.".into()),
            },
            &mut |_, _, _, _| {},
        )
        .err()
        .unwrap();
        assert!(error.starts_with("The game started."), "{error}");
        assert!(error.contains("backed up in"), "{error}");
        still_there(&assets);
        assert_eq!(fs::read(folder.join("hand.bin")).unwrap(), b"hand");
    }

    #[test]
    fn downloads_ride_through_dropped_connections() {
        let folder = tempfile::tempdir().unwrap();
        let mut missing: Vec<(String, u64)> = (0..6)
            .map(|number| (format!("{number:064x}"), 10))
            .collect();
        let tries = std::sync::Mutex::new(HashMap::<String, usize>::new());
        let fetch = |sha256: &str, size: u64, report: &mut (dyn FnMut(u64) + Send)| {
            let count = {
                let mut tries = tries.lock().unwrap();
                let count = tries.entry(sha256.to_owned()).or_default();
                *count += 1;
                *count
            };
            let partial = folder.path().join(format!("{sha256}.part"));
            let mut file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&partial)
                .unwrap();
            // Each try gets three more bytes before the connection drops; the last one finishes.
            let have = file.metadata().unwrap().len();
            if sha256.starts_with('f') || count < 3 {
                file.write_all(b"abc").unwrap();
                report(have + 3);
                return Err("curl: (35) Recv failure: Connection was reset".into());
            }
            file.write_all(&vec![b'x'; (size - have) as usize]).unwrap();
            drop(file);
            fs::rename(&partial, folder.path().join(sha256)).unwrap();
            report(size);
            Ok(())
        };
        let mut heard = Vec::new();
        let fetched = download_all(
            &missing,
            &[Duration::ZERO; 5],
            &fetch,
            &mut |done, bytes, total| heard.push((done, bytes, total)),
        )
        .unwrap();
        assert_eq!(fetched, (6, 60));
        assert_eq!(heard.last(), Some(&(6, 60, 60)));
        assert!(heard.windows(2).all(|pair| pair[0].0 <= pair[1].0));
        for (sha256, _) in &missing {
            assert_eq!(tries.lock().unwrap()[sha256], 3);
            // Kept between tries, so the six bytes the drops left are part of the copy.
            assert_eq!(fs::read(folder.path().join(sha256)).unwrap(), b"abcabcxxxx");
        }

        // A blob that never arrives fails the run after its retries, which says what is kept.
        missing.push(("f".repeat(64), 10));
        let error = download_all(&missing, &[Duration::ZERO; 5], &fetch, &mut |_, _, _| {})
            .err()
            .unwrap();
        assert!(error.contains("Downloaded 6 of 7 files"), "{error}");
        assert!(error.contains("failed 6 times: curl: (35)"), "{error}");
    }

    #[test]
    fn small_files_download_beside_a_few_large_ones() {
        let missing: Vec<(String, u64)> = (0..40)
            .map(|number| (number.to_string(), [LARGE_BLOB, 10][number % 2]))
            .collect();
        // How many are under way, and the most there were: large, small.
        let counts = Mutex::new([(0usize, 0usize); 2]);
        let fetch = |_: &str, size: u64, _: &mut (dyn FnMut(u64) + Send)| {
            let kind = usize::from(size < LARGE_BLOB);
            {
                let (now, most) = &mut counts.lock().unwrap()[kind];
                *now += 1;
                *most = (*most).max(*now);
            }
            std::thread::sleep(Duration::from_millis(20));
            counts.lock().unwrap()[kind].0 -= 1;
            Ok(())
        };
        let fetched = download_all(&missing, &[], &fetch, &mut |_, _, _| {}).unwrap();
        assert_eq!(fetched.0, 40);
        let [(_, large), (_, small)] = *counts.lock().unwrap();
        assert!(
            large <= PARALLEL_LARGE && small > PARALLEL_LARGE,
            "{large} and {small}"
        );
    }
}
