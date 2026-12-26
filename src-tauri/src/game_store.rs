//! The Modstoke store of ROUNDS and Geo-Political Simulator 5. Each game and edition has its own index per channel, which lists the
//! loader and the mods with every file's SHA-256, and a catalog beside it with what to show about them.
//!
//! An install fetches only files that aren't in place yet. It unpacks and checks all of them beside the mods, writes
//! down the steps, and then swaps the files in, so an install that is cut short can be undone the next time the store is
//! read. What it installed is recorded with the mods and moves with them into a Modstoke home. A copy that isn't in the
//! record is the player's own, which is backed up and replaced only when they say so.
use crate::games::{self, Game, GPS5, GPS5_2026, GPS5_2027, ROUNDS};
use crate::gps5::Fit;
use crate::hashing::is_sha256_hex;
use crate::mod_profile::native_archive::validate_path;
use crate::mod_profile::store::{self, back_up, backup_folder, download_all, RETRY_DELAYS};
use crate::{downloads, gps5, modstoke_home, rounds, safe_fs, server, vortex};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{ipc::Channel, Manager};

const SCHEMA: (&str, u32) = ("modstoke.store/", 2);
const SITE: &str = "https://modstoke.com";
const MAX_FILE: u64 = 512 << 20;
const MAX_FILES: usize = 20_000;
const MAX_CATALOG: u64 = 4 << 20;
const MAX_RECORD: usize = 16 << 20;
const STEPS: &str = "steps.json";

struct Store {
    game: &'static Game,
    mods: &'static str,
    /// What the store installed, and its folder for an install under way. The game's loader passes over both.
    record: &'static str,
    work: &'static str,
    /// The only places the loader's files may go: these in the game folder itself, and everything in the folder.
    loader_files: &'static [&'static str],
    loader_folder: &'static str,
    /// Where a Modstoke home keeps the files of the game folder itself.
    home_folder: &'static str,
    /// Release pages of loaders that aren't ours.
    releases: &'static [&'static str],
}

const fn gps5_store(game: &'static Game) -> Store {
    Store {
        game,
        mods: "gps5_mods",
        record: "gps5_mods/_store.json",
        work: "gps5_mods/_store",
        loader_files: &["avicap32.dll"],
        loader_folder: "gps5_mods/_loader",
        home_folder: "boot",
        releases: &[],
    }
}

const STORES: [Store; 4] = [
    gps5_store(&GPS5),
    gps5_store(&GPS5_2026),
    gps5_store(&GPS5_2027),
    Store {
        game: &ROUNDS,
        mods: "BepInEx/plugins",
        record: "BepInEx/modstoke-store.json",
        work: "BepInEx/modstoke-store",
        loader_files: &["winhttp.dll", "doorstop_config.ini", ".doorstop_version"],
        loader_folder: "BepInEx/core",
        // Modstoke's own host starts the game from a home. BepInEx's waits here for the way back.
        home_folder: "from-game-folder",
        releases: &["https://github.com/BepInEx/BepInEx/releases/download/"],
    },
];

#[derive(Clone, Deserialize)]
struct Blob {
    sha256: String,
    size: u64,
}

#[derive(Clone, Deserialize)]
struct StoreFile {
    path: String,
    #[serde(flatten)]
    bytes: Blob,
    /// The same file compressed with zstd.
    packed: Option<Blob>,
}

/// The author's own archive, which the files are taken from.
#[derive(Clone, Deserialize)]
struct Source {
    url: String,
    #[serde(flatten)]
    bytes: Blob,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Need {
    id: String,
    #[serde(default)]
    min_version: String,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Kind {
    Loader,
    Mod,
    /// A list of mods. It has no files of its own.
    Pack,
    #[default]
    Unknown,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Package {
    #[serde(skip)]
    kind: Kind,
    id: String,
    name: String,
    version: String,
    #[serde(default)]
    folder: String,
    #[serde(default)]
    game_versions: Vec<String>,
    #[serde(default)]
    dependencies: Vec<Need>,
    source: Option<Source>,
    #[serde(default)]
    files: Vec<StoreFile>,
}

/// What every kind of package has, those of a later format too.
#[derive(Deserialize)]
struct Label {
    kind: String,
    id: String,
    name: String,
    version: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Head {
    schema: String,
    #[serde(default)]
    min_manager: String,
}

#[derive(Deserialize)]
struct Body {
    game: String,
    channel: String,
    published: String,
    #[serde(default)]
    notes: String,
    /// What the versions of the game are called that this Manager may not know, by the link time of its executable.
    #[serde(default)]
    builds: BTreeMap<String, String>,
    packages: Vec<Box<RawValue>>,
}

enum Reading {
    Index(Index),
    /// It takes at least this version of the Manager, if the store says which.
    NeedsManager(String),
}

struct Index {
    channel: String,
    published: String,
    notes: String,
    builds: BTreeMap<String, String>,
    packages: Vec<Package>,
    sha256: String,
}

/// What the store put in place, by lowercase id.
#[derive(Default, Deserialize, Serialize)]
struct Record {
    schema: u32,
    #[serde(default)]
    packages: BTreeMap<String, Recorded>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Recorded {
    channel: String,
    version: String,
    #[serde(default)]
    folder: String,
    /// SHA-256 by the path in the index.
    files: BTreeMap<String, String>,
}

/// A mod that's there, whoever installed it. `path` is its folder or its file in the mods folder.
pub(crate) struct Copy {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub version: Option<String>,
    pub enabled: bool,
}

/// One file of an install. Whatever is at `path` is set aside first, and put back if the install doesn't finish.
#[derive(Deserialize, Serialize)]
struct Step {
    path: PathBuf,
    /// A new file comes in its place.
    brings: bool,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum State {
    New,
    Current,
    Update,
    /// The channel has an earlier version than the one installed.
    Older,
    /// Other files under the same version.
    Rebuilt,
    /// Files of the installed version are missing or cut short.
    Repair,
    /// Installed without the store.
    Yours,
    Blocked,
}

/// What an install of one package has to do.
struct Found {
    state: State,
    reason: Option<String>,
    version: Option<String>,
    enabled: bool,
    /// Positions in the package's files, with where each one goes.
    writes: Vec<(usize, PathBuf)>,
    removes: Vec<PathBuf>,
}

impl Found {
    fn blocked(reason: String) -> Self {
        Found {
            state: State::Blocked,
            reason: Some(reason),
            ..Found::nothing()
        }
    }

    fn nothing() -> Self {
        Found {
            state: State::Current,
            reason: None,
            version: None,
            enabled: true,
            writes: Vec::new(),
            removes: Vec::new(),
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Catalog {
    mods: Vec<Entry>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Entry {
    id: String,
    name: String,
    page: String,
    summary: String,
    description: String,
    media: Vec<Media>,
    changes: Vec<Change>,
}

impl Catalog {
    /// The store works without it, so a broken one is an empty one.
    fn read(bytes: &[u8]) -> Self {
        serde_json::from_slice(bytes).unwrap_or_default()
    }

    /// What the site shows and the channel doesn't have.
    fn coming(&self, index: Option<&Index>) -> Vec<Coming> {
        let packages = index.map_or(&[][..], |index| &index.packages);
        let is_there = |entry: &Entry| {
            let mut packages = packages.iter();
            packages.any(|package| package.id.eq_ignore_ascii_case(&entry.id))
        };
        self.mods
            .iter()
            .filter(|entry| !entry.name.is_empty() && !is_there(entry))
            .map(|entry| Coming {
                id: entry.id.clone(),
                name: entry.name.clone(),
                summary: entry.summary.clone(),
                page: on_site(&entry.page),
                picture: entry.picture(),
            })
            .collect()
    }
}

impl Entry {
    fn picture(&self) -> Option<Picture> {
        let image = self.media.iter().find(|media| media.kind == "image")?;
        Some(Picture {
            address: on_site(&image.path)?,
            alt: image.alt.clone(),
        })
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Media {
    kind: String,
    path: String,
    alt: String,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Change {
    version: String,
    date: String,
    text: String,
}

#[derive(Serialize)]
pub struct Picture {
    address: String,
    alt: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    id: String,
    name: String,
    version: String,
    is_loader: bool,
    /// A pack's state says whether all of its mods are there and on.
    is_pack: bool,
    /// The mods of a pack.
    mods: Vec<String>,
    state: State,
    reason: Option<String>,
    warning: Option<String>,
    installed: Option<String>,
    /// The installed version is an earlier one, whoever installed it.
    is_newer: bool,
    enabled: bool,
    /// What an install of it brings along or updates. An installed mod only has any while something it needs is missing.
    brings: Vec<String>,
    /// The installed mods it needs that are off.
    wakes: Vec<Sleeper>,
    /// Those of them, and itself, that replace the player's own copy.
    replaces: Vec<String>,
    /// The installed mods that don't work without it.
    needed_by: Vec<String>,
    size: u64,
    /// With what it brings along.
    download: u64,
    summary: String,
    description: String,
    page: Option<String>,
    picture: Option<Picture>,
    changes: Vec<Change>,
}

/// A mod that is there and off.
#[derive(Serialize)]
pub struct Sleeper {
    id: String,
    name: String,
}

/// A mod that the site shows and that can't be installed yet.
#[derive(Serialize)]
pub struct Coming {
    id: String,
    name: String,
    summary: String,
    page: Option<String>,
    picture: Option<Picture>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shelf {
    channel: String,
    published: String,
    notes: String,
    /// Names this exact index, so an install never brings something other than what was shown.
    revision: String,
    /// The store has a format this Manager can't read, and the version that can.
    needs_manager: Option<String>,
    /// An install that was cut short has just been undone.
    recovered: bool,
    offers: Vec<Offer>,
    coming: Vec<Coming>,
}

#[derive(Serialize)]
pub struct Installed {
    names: Vec<String>,
    /// Where the files that were the player's own went.
    backup: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct Progress {
    phase: &'static str,
    done: u64,
    total: u64,
}

type Report<'a> = &'a mut dyn FnMut(&'static str, u64, u64);

fn key(id: &str) -> String {
    id.to_lowercase()
}

fn relative(path: &str) -> PathBuf {
    path.split('/').collect()
}

fn path_key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

fn check_text(value: &str, what: &str) -> Result<(), String> {
    match value.trim().is_empty() || value.len() > 200 || value.chars().any(char::is_control) {
        true => Err(format!(
            "The store has a package without a readable {what}."
        )),
        false => Ok(()),
    }
}

fn check_blob(blob: &Blob, owner: &str) -> Result<(), String> {
    if !is_sha256_hex(&blob.sha256) {
        return Err(format!("{owner} has a file without a SHA-256."));
    }
    if blob.size > MAX_FILE {
        return Err(format!("{owner} has a file of more than 512 MB."));
    }
    Ok(())
}

impl Store {
    fn of(game: &str) -> Result<&'static Store, String> {
        STORES
            .iter()
            .find(|store| store.game.id == game)
            .ok_or_else(|| "This game has no store.".into())
    }

    fn check_package(&self, package: &Package) -> Result<(), String> {
        let owner = &package.name;
        let is_mod = package.kind == Kind::Mod;
        if package.kind == Kind::Pack {
            let is_a_list = package.files.is_empty() && package.source.is_none();
            return match is_a_list && !package.dependencies.is_empty() {
                true => Ok(()),
                false => Err(format!("{owner} isn't a list of mods.")),
            };
        }
        if package.files.is_empty() || package.files.len() > MAX_FILES {
            return Err(format!("{owner} has no files, or too many."));
        }
        if is_mod {
            let folder = validate_path(&package.folder).unwrap_or_default();
            // The loaders keep names with an underscore for themselves.
            if folder.is_empty()
                || folder.contains('/')
                || folder != package.folder
                || folder.starts_with('_')
            {
                return Err(format!("{owner} has no folder of its own."));
            }
        }
        let mut paths = HashSet::new();
        for file in &package.files {
            // A path has one spelling only, so it can't mean two places.
            if file.path.contains('\\') || validate_path(&file.path).is_err() {
                return Err(format!(
                    "{owner} has a file at an unsafe path: {}",
                    file.path
                ));
            }
            let lower = file.path.to_lowercase();
            let in_folder = lower.strip_prefix(self.loader_folder.to_lowercase().as_str());
            let is_loaders = self
                .loader_files
                .iter()
                .any(|known| known.eq_ignore_ascii_case(&file.path))
                || in_folder.is_some_and(|rest| rest.starts_with('/'));
            if !is_mod && !is_loaders {
                return Err(format!("{owner} may not write {}.", file.path));
            }
            check_blob(&file.bytes, owner)?;
            if let Some(packed) = &file.packed {
                check_blob(packed, owner)?;
            }
            if !paths.insert(lower) {
                return Err(format!("{owner} has two files at {}.", file.path));
            }
        }
        for path in &paths {
            let is_folder = |(at, _): (usize, &str)| paths.contains(&path[..at]);
            if path.match_indices('/').any(is_folder) {
                return Err(format!("{owner} uses a file as a folder: {path}"));
            }
        }
        if let Some(source) = &package.source {
            check_blob(&source.bytes, owner)?;
            if !self
                .releases
                .iter()
                .any(|page| source.url.starts_with(page))
                || source.url.contains("..")
            {
                return Err(format!(
                    "{owner} comes from an address the Manager doesn't know."
                ));
            }
        }
        Ok(())
    }

    fn parse(&self, bytes: &[u8], channel: &str) -> Result<Reading, String> {
        let unreadable =
            |error: serde_json::Error| format!("The store's list can't be read: {error}");
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
        let head: Head = serde_json::from_slice(bytes).map_err(unreadable)?;
        let schema = head
            .schema
            .strip_prefix(SCHEMA.0)
            .and_then(|version| version.parse::<u32>().ok());
        let schema = schema.ok_or("This isn't a Modstoke store.")?;
        if schema > SCHEMA.1 || gps5::is_older(env!("CARGO_PKG_VERSION"), &head.min_manager) {
            return Ok(Reading::NeedsManager(head.min_manager));
        }
        if schema < SCHEMA.1 {
            return Err("This store's format is no longer supported.".into());
        }
        let body: Body = serde_json::from_slice(bytes).map_err(unreadable)?;
        if body.game != self.game.id || body.channel != channel {
            return Err(format!(
                "The list for {} ({channel}) is the one for {} ({}).",
                self.game.id, body.game, body.channel
            ));
        }
        let (mut packages, mut ids) = (Vec::new(), HashSet::new());
        for raw in &body.packages {
            let label: Label = serde_json::from_str(raw.get()).map_err(unreadable)?;
            for (value, what) in [
                (&label.id, "id"),
                (&label.name, "name"),
                (&label.version, "version"),
            ] {
                check_text(value, what)?;
            }
            if !ids.insert(key(&label.id)) {
                return Err(format!("The store has {} twice.", label.name));
            }
            let kind = match label.kind.as_str() {
                "loader" => Kind::Loader,
                "mod" => Kind::Mod,
                "pack" => Kind::Pack,
                _ => Kind::Unknown,
            };
            if kind == Kind::Unknown {
                packages.push(Package {
                    id: label.id,
                    name: label.name,
                    version: label.version,
                    ..Package::default()
                });
                continue;
            }
            let package = Package {
                kind,
                ..serde_json::from_str(raw.get()).map_err(unreadable)?
            };
            self.check_package(&package)?;
            packages.push(package);
        }
        if packages
            .iter()
            .filter(|package| package.kind == Kind::Loader)
            .count()
            > 1
        {
            return Err("The store has more than one loader.".into());
        }
        let mut folders = HashSet::new();
        let mods = packages.iter().filter(|package| package.kind == Kind::Mod);
        for package in mods {
            if !folders.insert(package.folder.to_lowercase()) {
                return Err(format!(
                    "Two mods of the store share the folder {}.",
                    package.folder
                ));
            }
        }
        Ok(Reading::Index(Index {
            channel: body.channel,
            published: body.published,
            notes: body.notes,
            builds: body.builds,
            packages,
            sha256: crate::hashing::sha256_hex(bytes),
        }))
    }
}

/// Undoes an install that was cut short, for the changes and starts that don't go through the store.
pub(crate) fn undo_unfinished(game: &Game, folder: &Path) -> Result<(), String> {
    let _busy = BUSY.lock().unwrap_or_else(|error| error.into_inner());
    Shop::open(Store::of(game.id)?, folder).recover().map(drop)
}

/// What a player installs from a file is their own, over the store's copy too.
pub(crate) fn forget(game: &Game, root: &Path, replaced: &[PathBuf]) -> Result<(), String> {
    let store = Store::of(game.id)?;
    let mut record = read_record(store, root);
    let before = record.packages.len();
    record.packages.retain(|_, recorded| {
        let folder = match recorded.folder.is_empty() {
            true => relative(store.loader_folder),
            false => relative(store.mods).join(&recorded.folder),
        };
        let folder = path_key(&root.join(folder));
        !replaced.iter().any(|path| path_key(path) == folder)
    });
    if record.packages.len() == before {
        return Ok(());
    }
    let bytes = serde_json::to_vec_pretty(&record).map_err(|error| error.to_string())?;
    safe_fs::replace_durable(root, store.record, &bytes)
}

/// Whether `folder` in the mods folder was installed by the store, and so holds nothing but one mod.
pub(crate) fn installed_folder(game: &Game, root: &Path, folder: &str) -> bool {
    Store::of(game.id).is_ok_and(|store| {
        let record = read_record(store, root);
        let mut packages = record.packages.values();
        packages.any(|recorded| !folder.is_empty() && recorded.folder.eq_ignore_ascii_case(folder))
    })
}

fn read_record(store: &Store, root: &Path) -> Record {
    safe_fs::read_bounded(root, &relative(store.record), MAX_RECORD)
        .ok()
        .flatten()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// A store and the installation it works on. `root` holds the mods: the game's `folder`, or its Modstoke home.
struct Shop {
    store: &'static Store,
    folder: PathBuf,
    root: PathBuf,
    is_home: bool,
}

/// The folder an install is prepared in. It goes when the install is over, unless there is something to put back.
struct Work<'a>(&'a Shop);

impl Drop for Work<'_> {
    fn drop(&mut self) {
        let work = self.0.root.join(relative(self.0.store.work));
        if !work.join(STEPS).exists() {
            let _ = fs::remove_dir_all(work);
        }
    }
}

impl Shop {
    fn open(store: &'static Store, folder: &Path) -> Self {
        let home = modstoke_home::find(folder);
        Shop {
            store,
            folder: folder.to_owned(),
            is_home: home.is_some(),
            root: home.unwrap_or_else(|| folder.to_owned()),
        }
    }

    fn exists(&self, path: &Path) -> bool {
        self.root.join(path).is_file()
    }

    /// Where a file of the index belongs in `root`. A plugin of ROUNDS that's off keeps the name that turns it off.
    fn place(&self, kind: Kind, folder: &str, path: &str) -> PathBuf {
        let place = match kind {
            Kind::Loader if self.is_home && !path.contains('/') => {
                Path::new(self.store.home_folder).join(path)
            }
            Kind::Loader => relative(path),
            _ => relative(self.store.mods).join(folder).join(relative(path)),
        };
        let mut off = place.clone().into_os_string();
        off.push(rounds::DISABLED);
        match self.store.game.id == ROUNDS.id
            && !self.exists(&place)
            && self.exists(Path::new(&off))
        {
            true => off.into(),
            false => place,
        }
    }

    /// Where a file that's ready to go in belongs. When an update gives the plugin of a mod that's off another name,
    /// `place` can't tell from what's there.
    fn keep_off(&self, package: &Package, is_on: bool, place: &Path, ready: &Path) -> PathBuf {
        let is_the_plugin = || {
            let found = fs::read(ready).ok();
            let found = found.and_then(|assembly| rounds::identity(&assembly));
            found.is_some_and(|[id, ..]| id.eq_ignore_ascii_case(&package.id))
        };
        let is_dll = place
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("dll"));
        let mut place = place.to_owned();
        if self.store.game.id == ROUNDS.id
            && !is_on
            && is_dll
            && !self.exists(&place)
            && is_the_plugin()
        {
            place.as_mut_os_string().push(rounds::DISABLED);
        }
        place
    }

    fn copies(&self) -> Result<Vec<Copy>, String> {
        let mods = self.root.join(relative(self.store.mods));
        match self.store.game.is_gps5() {
            true => gps5::copies(&mods, self.store.game),
            false => rounds::copies(&mods),
        }
    }

    fn files_in(&self, path: &Path) -> Result<Vec<PathBuf>, String> {
        let (mut files, whole) = (Vec::new(), self.root.join(path));
        if whole.is_dir() {
            safe_fs::collect_files(&whole, &mut files)?;
        } else if whole.is_file() {
            files.push(whole);
        }
        let inside = |file: PathBuf| file.strip_prefix(&self.root).map(Path::to_owned).ok();
        Ok(files.into_iter().filter_map(inside).collect())
    }

    /// A loader's version, and why it can't be replaced when it is another tool's.
    fn loader(&self) -> Result<Option<String>, String> {
        let first = self.place(Kind::Loader, "", self.store.loader_files[0]);
        let version = match self.store.game.is_gps5() {
            true => gps5::version_of_loader(&self.root.join(&first)),
            false => rounds::bepinex_version(&self.root),
        };
        if version.is_none() && !self.is_home && self.exists(&first) {
            return Err(format!(
                "The {} in the game folder belongs to something else. Remove that first.",
                self.store.loader_files[0]
            ));
        }
        Ok(version)
    }

    /// The version of an installed loader that knows the game when the store's doesn't. Mods can still go in with it.
    fn fitting_loader(&self, package: &Package) -> Option<String> {
        if package.kind != Kind::Loader {
            return None;
        }
        let first = self.place(Kind::Loader, "", self.store.loader_files[0]);
        gps5::fitting_loader(&self.folder, &self.root.join(first))
    }

    /// How well a package suits the version of the game that's there. Only GPS5 has mods that depend on it.
    fn fit(&self, package: &Package, index: &Index) -> Fit {
        if !self.store.game.is_gps5() || package.game_versions.is_empty() {
            return Fit::Yes;
        }
        let build = gps5::build(&self.folder);
        let version = build.and_then(|build| {
            let named = index.builds.get(&format!("{build:08X}"));
            named.map(String::as_str).or(gps5::version_of(build))
        });
        let versions = &package.game_versions;
        match package.kind {
            // A loader finds nothing in a version it doesn't know, so an edition's name isn't enough.
            Kind::Loader if version.is_some_and(|is| versions.iter().any(|name| name == is)) => {
                Fit::Yes
            }
            Kind::Loader => Fit::No,
            _ => gps5::fit(self.store.game, versions, version),
        }
    }

    fn look(&self, package: &Package, record: &Record, copies: &[Copy]) -> Result<Found, String> {
        match package.kind {
            Kind::Unknown => {
                return Ok(Found::blocked("It needs a newer Modstoke Manager.".into()))
            }
            Kind::Pack => return Ok(Found::nothing()),
            _ => {}
        }
        let recorded = record.packages.get(&key(&package.id));
        // Everything of this package that's there now. What the new version doesn't take over goes.
        let mut there = BTreeMap::new();
        let mut hashes = HashMap::new();
        for (path, sha256) in recorded.into_iter().flat_map(|recorded| &recorded.files) {
            let folder = recorded.map_or("", |recorded| &recorded.folder);
            let place = self.place(package.kind, folder, path);
            safe_fs::validate_relative_path(&place)?;
            if self.exists(&place) {
                hashes.insert(path_key(&place), sha256);
                there.insert(path_key(&place), place);
            }
        }
        let owned = !there.is_empty();
        let mut theirs = Vec::new();
        let (version, enabled) = if package.kind == Kind::Loader {
            let version = match self.loader() {
                Err(reason) if !owned => return Ok(Found::blocked(reason)),
                version => version.ok().flatten(),
            };
            if !owned && version.is_some() {
                for name in self.store.loader_files {
                    theirs.extend(self.files_in(&self.place(Kind::Loader, "", name))?);
                }
                theirs.extend(self.files_in(&relative(self.store.loader_folder))?);
            }
            (version, true)
        } else {
            let mods = relative(self.store.mods);
            let own_folder = recorded
                .filter(|_| owned)
                .map(|recorded| mods.join(&recorded.folder));
            let same = |copy: &&Copy| copy.id.eq_ignore_ascii_case(&package.id);
            for copy in copies.iter().filter(same) {
                let path = mods.join(&copy.path);
                let in_own = |own: &PathBuf| Path::new(&path_key(&path)).starts_with(path_key(own));
                if !own_folder.as_ref().is_some_and(in_own) {
                    theirs.extend(self.files_in(&path)?);
                }
            }
            let target = mods.join(&package.folder);
            if own_folder.is_none_or(|own| path_key(&own) != path_key(&target)) {
                theirs.extend(self.files_in(&target)?);
            }
            let copy = copies.iter().find(same);
            (
                copy.and_then(|copy| copy.version.clone()),
                copy.is_none_or(|copy| copy.enabled),
            )
        };
        for file in &theirs {
            there.insert(path_key(file), file.clone());
        }

        let (mut writes, mut damaged) = (Vec::new(), false);
        for (at, file) in package.files.iter().enumerate() {
            let place = self.place(package.kind, &package.folder, &file.path);
            there.remove(&path_key(&place));
            let whole = self.root.join(&place);
            let same_size = fs::metadata(&whole)
                .is_ok_and(|metadata| metadata.is_file() && metadata.len() == file.bytes.size);
            let known = hashes.get(&path_key(&place)).copied();
            let recorded = recorded.and_then(|recorded| recorded.files.get(&file.path));
            let in_place = same_size
                && match known {
                    Some(known) => *known == file.bytes.sha256,
                    None => safe_fs::hash_file(&whole)? == file.bytes.sha256,
                };
            if !in_place {
                damaged |= recorded == Some(&file.bytes.sha256);
                writes.push((at, place));
            }
        }
        let removes: Vec<_> = there.into_values().collect();
        let nothing_to_do = writes.is_empty() && removes.is_empty();
        let version = recorded
            .filter(|_| owned)
            .map(|recorded| recorded.version.clone())
            .or(version);
        let state = match (&version, recorded.filter(|_| owned)) {
            _ if !theirs.is_empty() && !nothing_to_do => State::Yours,
            (Some(installed), Some(_)) if *installed != package.version => {
                match gps5::is_older(&package.version, installed) {
                    true => State::Older,
                    false => State::Update,
                }
            }
            _ if nothing_to_do => State::Current,
            (_, Some(_)) if damaged => State::Repair,
            (_, Some(_)) => State::Rebuilt,
            _ => State::New,
        };
        Ok(Found {
            state,
            reason: None,
            version,
            enabled,
            writes,
            removes,
        })
    }

    fn survey(&self, index: &Index) -> Result<(Record, Vec<Copy>, Vec<Found>), String> {
        let (record, copies) = (read_record(self.store, &self.root), self.copies()?);
        let deployed = vortex::deployed(&self.root, &["", self.store.mods]);
        let found = index.packages.iter().map(|package| -> Result<_, String> {
            if self.fit(package, index) == Fit::No {
                return Ok(Found {
                    version: self.fitting_loader(package),
                    ..Found::blocked(format!(
                        "It's for version {} of the game, and you have another one.",
                        package.game_versions.join(", ")
                    ))
                });
            }
            let found = self.look(package, &record, &copies)?;
            if !self.is_from(&deployed, package, &copies) {
                return Ok(found);
            }
            // Both would change the same files, and Vortex puts its own back.
            Ok(Found {
                version: found.version,
                enabled: found.enabled,
                ..Found::blocked("Vortex installed this copy. Update or remove it there.".into())
            })
        });
        let found = found.collect::<Result<_, _>>()?;
        Ok((record, copies, found))
    }

    /// Whether the installed copy of a package is among the files in `deployed`.
    fn is_from(&self, deployed: &vortex::Deployed, package: &Package, copies: &[Copy]) -> bool {
        let first = match package.kind {
            Kind::Loader => self.place(Kind::Loader, "", self.store.loader_files[0]),
            _ => {
                let mut copies = copies.iter();
                match copies.find(|copy| copy.id.eq_ignore_ascii_case(&package.id)) {
                    Some(copy) => relative(self.store.mods).join(&copy.path),
                    None => return false,
                }
            }
        };
        deployed.holds(&first)
    }

    /// Puts back what an install that didn't finish had changed. Returns whether there was one.
    fn recover(&self) -> Result<bool, String> {
        let work = relative(self.store.work);
        if !self.root.join(&work).is_dir() {
            return Ok(false);
        }
        let _work = Work(self);
        let steps = safe_fs::read_bounded(&self.root, &work.join(STEPS), MAX_RECORD)?;
        let unfinished = steps.is_some();
        if let Some(steps) = steps {
            let steps: Vec<Step> = serde_json::from_slice(&steps).map_err(|error| {
                format!("An install that was cut short can't be undone: {error}")
            })?;
            self.undo(&steps)?;
        }
        Ok(unfinished)
    }

    fn work(&self, side: &str, at: usize) -> PathBuf {
        self.root
            .join(relative(self.store.work))
            .join(side)
            .join(at.to_string())
    }

    fn undo(&self, steps: &[Step]) -> Result<(), String> {
        for (at, step) in steps.iter().enumerate().rev() {
            let (new, old) = (self.work("new", at), self.work("old", at));
            // A new file that isn't waiting any more is the one in place. It goes back to waiting, so an undo that is
            // cut short too can run again and won't take the old file for the new one.
            let is_in_place = step.brings && !new.exists();
            let target = self.root.join(&step.path);
            if is_in_place && safe_fs::validate_target(&self.root, &step.path)? {
                patient_rename(&target, &new)?;
            }
            // Its folder may be there without it, where an old file belongs.
            if step.brings {
                self.remove_empty(&step.path);
            }
            if old.exists() {
                safe_fs::create_parent_dirs(&self.root, &step.path)?;
                patient_rename(&old, &target)?;
            }
        }
        let steps = self.root.join(relative(self.store.work)).join(STEPS);
        fs::remove_file(steps)
            .map_err(|error| format!("An install that was cut short can't be undone: {error}"))
    }

    fn apply(&self, steps: &[Step]) -> Result<(), String> {
        for (at, step) in steps.iter().enumerate() {
            let target = self.root.join(&step.path);
            if safe_fs::validate_target(&self.root, &step.path)? {
                patient_rename(&target, &self.work("old", at))?;
            }
            if step.brings {
                safe_fs::create_parent_dirs(&self.root, &step.path)?;
                patient_rename(&self.work("new", at), &target)?;
            } else {
                self.remove_empty(&step.path);
            }
        }
        Ok(())
    }

    /// Runs `steps`, whose new files are waiting in the work folder. Either all of them happen or none.
    fn commit(&self, steps: &[Step]) -> Result<(), String> {
        let work = self.root.join(relative(self.store.work));
        let listed = serde_json::to_vec(steps).map_err(|error| error.to_string())?;
        safe_fs::replace_durable(&work, STEPS, &listed)?;
        let applied = self.apply(steps).and_then(|()| {
            // Without its list of steps, an install counts as finished.
            fs::remove_file(work.join(STEPS)).map_err(|error| error.to_string())
        });
        if let Err(error) = applied {
            return Err(match self.undo(steps) {
                Ok(()) => format!("Nothing was changed. {error}"),
                Err(left) => {
                    format!("{error} Some files are set aside until the store opens again, and then put back. {left}")
                }
            });
        }
        Ok(())
    }

    /// Removes the folders a removed file leaves empty, up to the mods folder.
    fn remove_empty(&self, path: &Path) {
        let mods = relative(self.store.mods);
        for folder in path.ancestors().skip(1) {
            if mods.starts_with(folder) || fs::remove_dir(self.root.join(folder)).is_err() {
                break;
            }
        }
    }

    fn start_work(&self) -> Result<Work<'_>, String> {
        let work = relative(self.store.work);
        for side in ["new", "old"] {
            safe_fs::create_parent_dirs(&self.root, &work.join(side).join("0"))?;
        }
        Ok(Work(self))
    }

    fn stage(&self, path: PathBuf, bytes: &[u8], steps: &mut Vec<Step>) -> Result<(), String> {
        let folder = self.root.join(relative(self.store.work)).join("new");
        safe_fs::replace_durable(&folder, &steps.len().to_string(), bytes)?;
        steps.push(Step { path, brings: true });
        Ok(())
    }

    /// Stages the record as the last step of an install, so it is only ever true.
    fn stage_record(&self, record: &mut Record, steps: &mut Vec<Step>) -> Result<(), String> {
        record.schema = 1;
        let bytes = serde_json::to_vec_pretty(record).map_err(|error| error.to_string())?;
        self.stage(relative(self.store.record), &bytes, steps)
    }

    /// Those of `files` that aren't as the store put them there.
    fn changed(
        &self,
        files: impl Iterator<Item = PathBuf>,
        record: &Record,
    ) -> Result<Vec<PathBuf>, String> {
        let mut known = HashMap::new();
        for recorded in record.packages.values() {
            let kind = if recorded.folder.is_empty() {
                Kind::Loader
            } else {
                Kind::Mod
            };
            for (path, sha256) in &recorded.files {
                known.insert(path_key(&self.place(kind, &recorded.folder, path)), sha256);
            }
        }
        let mut changed = Vec::new();
        for file in files.filter(|file| self.exists(file)) {
            if known.get(&path_key(&file)) != Some(&&safe_fs::hash_file(&self.root.join(&file))?) {
                changed.push(file);
            }
        }
        Ok(changed)
    }

    fn install(
        &self,
        index: &Index,
        wanted: &[String],
        replace: bool,
        cache: &Path,
        backups: &Path,
        report: Report,
    ) -> Result<Installed, String> {
        self.recover()?;
        let (mut record, copies, found) = self.survey(index)?;
        let chosen = choose(index, &found, &copies, wanted)?;
        if let Some(&at) = chosen
            .iter()
            .find(|&&at| found[at].state == State::Yours && !replace)
        {
            return Err(format!(
                "{} wasn't installed by the store. Agree to replace it first.",
                index.packages[at].name
            ));
        }
        let names = chosen
            .iter()
            .map(|&at| index.packages[at].name.clone())
            .collect();

        let _work = self.start_work()?;
        let mut steps = Vec::new();
        let total = chosen.iter().map(|&at| found[at].writes.len() as u64).sum();
        let mut touched = Vec::new();
        // First, so a new file can take the place of a folder. What another mod of this install has there now stays.
        let places = chosen.iter().flat_map(|&at| {
            let package = &index.packages[at];
            let files = package.files.iter();
            files.map(|file| self.place(package.kind, &package.folder, &file.path))
        });
        let places: HashSet<_> = places.map(|place| path_key(&place)).collect();
        for &at in &chosen {
            let removes = found[at].removes.iter();
            let removes = removes.filter(|path| !places.contains(&path_key(path)));
            steps.extend(removes.map(|path| Step {
                path: path.clone(),
                brings: false,
            }));
        }
        let removed = steps.len();
        for &at in &chosen {
            let (package, found) = (&index.packages[at], &found[at]);
            let mut archive = match &package.source {
                Some(source) if !found.writes.is_empty() => {
                    Some(open_archive(&cache.join(&source.bytes.sha256))?)
                }
                _ => None,
            };
            for (file, place) in &found.writes {
                report("unpack", (steps.len() - removed) as u64, total);
                let file = &package.files[*file];
                let target = self.work("new", steps.len());
                match &mut archive {
                    Some(archive) => {
                        let entry = archive.by_name(&file.path).map_err(|_| {
                            format!(
                                "{} is missing from the archive of {}.",
                                file.path, package.name
                            )
                        })?;
                        copy_checked(entry, file, &target)?;
                    }
                    None => unpack(file, cache, &target)?,
                }
                steps.push(Step {
                    path: self.keep_off(package, found.enabled, place, &target),
                    brings: true,
                });
            }
            touched.extend(found.writes.iter().map(|(_, place)| place.clone()));
            touched.extend(found.removes.iter().cloned());
        }
        let mods = self.root.join(relative(self.store.mods));
        let known_order = match self.store.game.is_gps5() {
            true => gps5::read_order_text(&mods)?,
            false => String::new(),
        };
        let mut order = known_order.clone();
        // A file another mod had put there belongs to this install now, so that mod can't take it away later.
        for recorded in record.packages.values_mut() {
            if !recorded.folder.is_empty() {
                let folder = &recorded.folder;
                recorded.files.retain(|path, _| {
                    !places.contains(&path_key(&self.place(Kind::Mod, folder, path)))
                });
            }
        }
        record
            .packages
            .retain(|_, recorded| !recorded.files.is_empty());
        for &at in &chosen {
            let package = &index.packages[at];
            let files = package
                .files
                .iter()
                .map(|file| (file.path.clone(), file.bytes.sha256.clone()));
            let entry = Recorded {
                channel: index.channel.clone(),
                version: package.version.clone(),
                folder: package.folder.clone(),
                files: files.collect(),
            };
            record.packages.insert(key(&package.id), entry);
            // A mod that was off, or had its place in the order, keeps that when its folder gets another name.
            if let Some(copy) = copies
                .iter()
                .find(|copy| copy.id.eq_ignore_ascii_case(&package.id))
            {
                order =
                    gps5::renamed_in_order(&order, &copy.path.to_string_lossy(), &package.folder);
            }
        }
        if order.lines().ne(known_order.lines()) {
            let place = relative(self.store.mods).join(gps5::ORDER);
            self.stage(place, order.as_bytes(), &mut steps)?;
        }
        let changed = self.changed(touched.into_iter(), &read_record(self.store, &self.root))?;
        self.stage_record(&mut record, &mut steps)?;
        let backup = if changed.is_empty() {
            None
        } else {
            let folder = backup_folder(
                backups,
                &format!("{}-{}", self.store.game.id, index.channel),
            )?;
            back_up(&self.root, &changed, &folder, &mut |_, done, total, _| {
                report("backup", done, total)
            })?;
            Some(folder.display().to_string())
        };
        report("install", 0, 1);
        self.commit(&steps)?;
        report("install", 1, 1);
        Ok(Installed { names, backup })
    }

    fn remove(&self, id: &str, backups: &Path) -> Result<Option<String>, String> {
        self.recover()?;
        let mut record = read_record(self.store, &self.root);
        let recorded = record
            .packages
            .get(&key(id))
            .cloned()
            .ok_or("The store hasn't installed this.")?;
        if recorded.folder.is_empty() {
            return Err("Only mods can be removed here.".into());
        }
        let places = recorded
            .files
            .keys()
            .map(|path| self.place(Kind::Mod, &recorded.folder, path));
        let places: Vec<_> = places.filter(|place| self.exists(place)).collect();
        let changed = self.changed(places.iter().cloned(), &record)?;
        let backup = if changed.is_empty() {
            None
        } else {
            let folder = backup_folder(backups, &format!("{}-removed", self.store.game.id))?;
            back_up(&self.root, &changed, &folder, &mut |_, _, _, _| {})?;
            Some(folder.display().to_string())
        };
        let _work = self.start_work()?;
        let steps = places.into_iter().map(|path| Step {
            path,
            brings: false,
        });
        let mut steps: Vec<_> = steps.collect();
        record.packages.remove(&key(id));
        self.stage_record(&mut record, &mut steps)?;
        self.commit(&steps)?;
        Ok(backup)
    }
}

#[cfg(test)]
thread_local!(static MOVES_LEFT: std::cell::Cell<usize> = const { std::cell::Cell::new(usize::MAX) });

// A virus scanner may still hold a file that was just written.
fn patient_rename(from: &Path, to: &Path) -> Result<(), String> {
    #[cfg(test)]
    match MOVES_LEFT.get() {
        0 => return Err("cut short".into()),
        left => MOVES_LEFT.set(left - 1),
    }
    let mut tries = 0;
    loop {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(error) if tries == 20 => {
                return Err(format!("{} can't be moved: {error}.", from.display()))
            }
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
        tries += 1;
    }
}

fn open_archive(path: &Path) -> Result<zip::ZipArchive<File>, String> {
    let file =
        File::open(path).map_err(|error| format!("The loader's archive can't be read: {error}"))?;
    zip::ZipArchive::new(file)
        .map_err(|error| format!("The loader's archive can't be read: {error}"))
}

/// Writes `input` to `target`, and refuses it unless it has the size and hash the index lists.
fn copy_checked(input: impl Read, file: &StoreFile, target: &Path) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("{} can't be unpacked: {error}", file.path);
    let mut output = File::create(target).map_err(failed)?;
    let mut input = input.take(file.bytes.size + 1);
    let (mut hash, mut size) = (Sha256::new(), 0);
    let mut buffer = vec![0; 256 << 10];
    loop {
        let count = input.read(&mut buffer).map_err(failed)?;
        if count == 0 {
            break;
        }
        size += count as u64;
        hash.update(&buffer[..count]);
        output.write_all(&buffer[..count]).map_err(failed)?;
    }
    // Before the steps count on it: a power cut must not leave a file with the right size and no content.
    output.sync_all().map_err(failed)?;
    match size == file.bytes.size && format!("{:x}", hash.finalize()) == file.bytes.sha256 {
        true => Ok(()),
        false => Err(format!("{} isn't the file the store lists.", file.path)),
    }
}

fn unpack(file: &StoreFile, cache: &Path, target: &Path) -> Result<(), String> {
    let blob = file.packed.as_ref().unwrap_or(&file.bytes);
    let path = cache.join(&blob.sha256);
    let source =
        File::open(&path).map_err(|error| format!("{} can't be read: {error}", path.display()))?;
    let result = match file.packed {
        Some(_) => ruzstd::decoding::StreamingDecoder::new(BufReader::new(source))
            .map_err(|error| format!("{} can't be unpacked: {error}", file.path))
            .and_then(|unpacked| copy_checked(unpacked, file, target)),
        None => copy_checked(source, file, target),
    };
    // A bad copy must not stop the next try too.
    result.inspect_err(|_| drop(fs::remove_file(&path)))
}

/// `wanted` and what it needs, each after what it needs itself. Of a pack, its mods are chosen.
fn choose(
    index: &Index,
    found: &[Found],
    copies: &[Copy],
    wanted: &[String],
) -> Result<Vec<usize>, String> {
    let mut chosen = Vec::new();
    for id in wanted {
        let at = index
            .packages
            .iter()
            .position(|package| package.id.eq_ignore_ascii_case(id));
        add_with_needs(
            at.ok_or("The store doesn't have this any more.")?,
            index,
            found,
            copies,
            &mut Vec::new(),
            &mut chosen,
        )?;
    }
    chosen.retain(|&at| index.packages[at].kind != Kind::Pack);
    Ok(chosen)
}

/// The mods that are there and off, and that the package at `at` doesn't work without.
fn sleepers(at: usize, index: &Index, copies: &[Copy]) -> Vec<Sleeper> {
    let (mut found, mut looked_at) = (Vec::new(), HashSet::from([key(&index.packages[at].id)]));
    let mut open = vec![at];
    while let Some(at) = open.pop() {
        for need in &index.packages[at].dependencies {
            if !looked_at.insert(key(&need.id)) {
                continue;
            }
            let is_it = |id: &str| id.eq_ignore_ascii_case(&need.id);
            if let Some(copy) = copies.iter().find(|copy| is_it(&copy.id) && !copy.enabled) {
                found.push(Sleeper {
                    id: copy.id.clone(),
                    name: copy.name.clone(),
                });
            }
            let mut packages = index.packages.iter();
            open.extend(packages.position(|package| is_it(&package.id)));
        }
    }
    found
}

fn add_with_needs(
    at: usize,
    index: &Index,
    found: &[Found],
    copies: &[Copy],
    under_way: &mut Vec<usize>,
    chosen: &mut Vec<usize>,
) -> Result<(), String> {
    if chosen.contains(&at) || under_way.contains(&at) {
        return Ok(());
    }
    let package = &index.packages[at];
    if let Some(reason) = &found[at].reason {
        return Err(format!("{}: {reason}", package.name));
    }
    under_way.push(at);
    let loader = index
        .packages
        .iter()
        .find(|package| package.kind == Kind::Loader);
    let loader = loader
        .filter(|_| package.kind == Kind::Mod)
        .map(|loader| Need {
            id: loader.id.clone(),
            min_version: String::new(),
        });
    for need in loader.iter().chain(&package.dependencies) {
        let offered = index
            .packages
            .iter()
            .position(|package| package.id.eq_ignore_ascii_case(&need.id));
        let installed = match offered {
            Some(at) => found[at]
                .version
                .clone()
                .filter(|_| found[at].state != State::Repair),
            None => copies
                .iter()
                .find(|copy| copy.id.eq_ignore_ascii_case(&need.id))
                .map(|copy| copy.version.clone().unwrap_or_default()),
        };
        if installed.is_some_and(|installed| !gps5::is_older(&installed, &need.min_version)) {
            continue;
        }
        let offered =
            offered.filter(|&at| !gps5::is_older(&index.packages[at].version, &need.min_version));
        let offered = offered.ok_or_else(|| {
            format!(
                "{} needs {} {}, which this store doesn't have.",
                package.name, need.id, need.min_version
            )
        })?;
        add_with_needs(offered, index, found, copies, under_way, chosen)?;
    }
    chosen.push(at);
    Ok(())
}

struct Fetch {
    /// The address of a file that isn't in the store itself.
    url: Option<String>,
    size: u64,
}

/// What an install of `chosen` still has to download, by SHA-256.
fn missing(
    index: &Index,
    found: &[Found],
    chosen: &[usize],
    cache: &Path,
) -> BTreeMap<String, Fetch> {
    let mut missing = BTreeMap::new();
    for &at in chosen {
        let (package, writes) = (&index.packages[at], &found[at].writes);
        let source = package.source.as_ref().filter(|_| !writes.is_empty());
        let archive = source.map(|source| (&source.bytes, Some(source.url.clone())));
        let files = writes.iter().filter(|_| source.is_none()).map(|(file, _)| {
            let file = &package.files[*file];
            (file.packed.as_ref().unwrap_or(&file.bytes), None)
        });
        for (blob, url) in archive.into_iter().chain(files) {
            if !cache.join(&blob.sha256).is_file() {
                missing.insert(
                    blob.sha256.clone(),
                    Fetch {
                        url,
                        size: blob.size,
                    },
                );
            }
        }
    }
    missing
}

/// An address on modstoke.com for a path the catalog names.
fn on_site(path: &str) -> Option<String> {
    let is_path =
        path.starts_with('/') && !path.starts_with("//") && !path.contains(['\\', '"', '<', ' ']);
    is_path.then(|| format!("{SITE}{path}"))
}

fn show(shop: &Shop, index: &Index, catalog: &Catalog, cache: &Path) -> Result<Vec<Offer>, String> {
    let (_, copies, found) = shop.survey(index)?;
    let mut offers = Vec::new();
    for (at, package) in index.packages.iter().enumerate() {
        let chosen = choose(index, &found, &copies, std::slice::from_ref(&package.id));
        let is_pack = package.kind == Kind::Pack;
        // An installed mod stays usable when something it needs has gone and the store can't bring it back.
        let is_current = found[at].state == State::Current && !is_pack;
        let refused = chosen.as_ref().err();
        let reason = found[at]
            .reason
            .clone()
            .or_else(|| refused.filter(|_| !is_current).cloned());
        let refused = refused.filter(|_| is_current).cloned();
        let chosen = chosen.unwrap_or_default();
        let wakes = sleepers(at, index, &copies);
        let named = |need: &Need| {
            let mut packages = index.packages.iter().enumerate();
            packages.find(|(_, package)| package.id.eq_ignore_ascii_case(&need.id))
        };
        let listed: Vec<_> = package.dependencies.iter().filter_map(named).collect();
        let listed = if is_pack { listed } else { Vec::new() };
        let entry = catalog
            .mods
            .iter()
            .find(|entry| entry.id.eq_ignore_ascii_case(&package.id));
        let name = |&at: &usize| index.packages[at].name.clone();
        let warning = (shop.fit(package, index) == Fit::OtherVersion).then(|| {
            format!(
                "Made for version {} of the game, and you have another one.",
                package.game_versions.join(", ")
            )
        });
        let installed = found[at].version.clone();
        offers.push(Offer {
            id: package.id.clone(),
            name: package.name.clone(),
            version: package.version.clone(),
            is_loader: package.kind == Kind::Loader,
            is_pack,
            mods: listed.iter().map(|(at, _)| name(at)).collect(),
            state: match reason.is_some() {
                true => State::Blocked,
                false if is_pack && !(chosen.is_empty() && wakes.is_empty()) => State::New,
                false => found[at].state,
            },
            reason,
            warning: refused.or(warning),
            is_newer: installed.as_ref().is_some_and(|installed| {
                !installed.is_empty() && gps5::is_older(installed, &package.version)
            }),
            installed,
            enabled: found[at].enabled,
            wakes,
            brings: chosen
                .iter()
                .filter(|&&other| other != at)
                .map(name)
                .collect(),
            replaces: chosen
                .iter()
                .filter(|&&at| found[at].state == State::Yours)
                .map(name)
                .collect(),
            needed_by: (0..index.packages.len())
                .filter(|&other| found[other].version.is_some())
                .filter(|&other| {
                    let mut needs = index.packages[other].dependencies.iter();
                    needs.any(|need| need.id.eq_ignore_ascii_case(&package.id))
                })
                .map(|other| name(&other))
                .collect(),
            size: std::iter::once(package)
                .chain(listed.iter().map(|(_, package)| *package))
                .flat_map(|package| &package.files)
                .map(|file| file.bytes.size)
                .sum(),
            download: missing(index, &found, &chosen, cache)
                .values()
                .map(|fetch| fetch.size)
                .sum(),
            summary: entry.map(|entry| entry.summary.clone()).unwrap_or_default(),
            description: entry
                .map(|entry| entry.description.clone())
                .unwrap_or_default(),
            page: entry.and_then(|entry| on_site(&entry.page)),
            picture: entry.and_then(Entry::picture),
            changes: entry.map(|entry| entry.changes.clone()).unwrap_or_default(),
        });
    }
    Ok(offers)
}

// One look or install at a time.
static BUSY: Mutex<()> = Mutex::new(());

pub(crate) fn data_folder(app: &tauri::AppHandle, name: &str) -> Result<PathBuf, String> {
    let folder = app
        .path()
        .app_local_data_dir()
        .map_err(|error| error.to_string())?
        .join(name);
    fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    Ok(folder)
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let run = move || {
        let _busy = BUSY.lock().unwrap_or_else(|error| error.into_inner());
        work()
    };
    tauri::async_runtime::spawn_blocking(run)
        .await
        .map_err(|error| error.to_string())?
}

/// What a game's store has and what of it is installed, or nothing while there is no store.
#[tauri::command]
pub async fn read_game_store(
    app: tauri::AppHandle,
    game: String,
    channel: String,
) -> Result<Option<Shelf>, String> {
    let store = Store::of(&game)?;
    store::validate_channel(&channel)?;
    let location = games::require(&app, store.game)?;
    let address = format!("{game}/{channel}");
    let catalog = tauri::async_runtime::spawn({
        let address = address.clone();
        async move { downloads::fetch_store_file(&address, "catalog.json", MAX_CATALOG).await }
    });
    let index = downloads::fetch_store_file(&address, "index.json", store::MAX_INDEX_BYTES).await?;
    let catalog = catalog
        .await
        .ok()
        .and_then(Result::ok)
        .flatten()
        .map(|bytes| Catalog::read(&bytes))
        .unwrap_or_default();
    let Some(bytes) = index else {
        let coming = catalog.coming(None);
        return Ok((!coming.is_empty()).then(|| Shelf {
            channel,
            coming,
            ..Shelf::default()
        }));
    };
    let kept = data_folder(&app, "store-downloads")?;
    blocking(move || {
        let index = match store.parse(&bytes, &channel)? {
            Reading::Index(index) => index,
            Reading::NeedsManager(version) => {
                return Ok(Some(Shelf {
                    channel,
                    needs_manager: Some(version),
                    ..Shelf::default()
                }))
            }
        };
        let shop = Shop::open(store, &location.folder);
        let recovered = !server::process::running(&location.executable)? && shop.recover()?;
        Ok(Some(Shelf {
            offers: show(&shop, &index, &catalog, &kept)?,
            coming: catalog.coming(Some(&index)),
            channel: index.channel,
            published: index.published,
            notes: index.notes,
            revision: index.sha256,
            needs_manager: None,
            recovered,
        }))
    })
    .await
}

/// Installs or updates packages with what they need. `revision` is the index they were chosen from.
#[tauri::command]
pub async fn install_from_store(
    app: tauri::AppHandle,
    game: String,
    channel: String,
    revision: String,
    packages: Vec<String>,
    replace: bool,
    on_progress: Channel<Progress>,
) -> Result<Installed, String> {
    let store = Store::of(&game)?;
    store::validate_channel(&channel)?;
    let location = games::require(&app, store.game)?;
    games::require_closed(store.game, &location)?;
    let bytes = downloads::fetch_store_file(
        &format!("{game}/{channel}"),
        "index.json",
        store::MAX_INDEX_BYTES,
    )
    .await?
    .ok_or("The store isn't there any more.")?;
    let Reading::Index(index) = store.parse(&bytes, &channel)? else {
        return Err("The store needs a newer Modstoke Manager.".into());
    };
    if index.sha256 != revision {
        return Err("The store has just changed. Look at it again before you install.".into());
    }
    let kept = data_folder(&app, "store-downloads")?;
    let backups = data_folder(&app, "store-backups")?;
    blocking(move || {
        let mut report =
            |phase, done, total| drop(on_progress.send(Progress { phase, done, total }));
        let shop = Shop::open(store, &location.folder);
        shop.recover()?;
        let (_, copies, found) = shop.survey(&index)?;
        let missing = missing(
            &index,
            &found,
            &choose(&index, &found, &copies, &packages)?,
            &kept,
        );
        let list: Vec<_> = missing
            .iter()
            .map(|(sha256, fetch)| (sha256.clone(), fetch.size))
            .collect();
        let fetch = |sha256: &str, size, progress: &mut (dyn FnMut(u64) + Send)| {
            tauri::async_runtime::block_on(async {
                match &missing[sha256].url {
                    Some(url) => {
                        downloads::download_verified(
                            std::slice::from_ref(url),
                            sha256,
                            size,
                            &kept,
                            progress,
                        )
                        .await
                    }
                    None => downloads::download_store_blob(sha256, size, &kept, progress).await,
                }
            })
        };
        download_all(&list, &RETRY_DELAYS, &fetch, &mut |_, bytes, total| {
            report("download", bytes, total)
        })?;
        games::require_closed(store.game, &location)?;
        let installed = shop.install(&index, &packages, replace, &kept, &backups, &mut report)?;
        // Unlike the parts of a download that broke off, what is installed isn't needed again.
        for (sha256, _) in list {
            let _ = fs::remove_file(kept.join(sha256));
        }
        Ok(installed)
    })
    .await
}

/// Removes a mod the store installed. Its settings stay. Returns where files the player had changed went.
#[tauri::command]
pub async fn remove_from_store(
    app: tauri::AppHandle,
    game: String,
    id: String,
) -> Result<Option<String>, String> {
    let store = Store::of(&game)?;
    let location = games::require(&app, store.game)?;
    let backups = data_folder(&app, "store-backups")?;
    blocking(move || {
        games::require_closed(store.game, &location)?;
        Shop::open(store, &location.folder).remove(&id, &backups)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashing::sha256_hex;
    use ruzstd::encoding::{compress_to_vec, CompressionLevel};
    use serde_json::{json, Value};

    /// A store on disk and a game to install from it into.
    struct Fixture {
        folder: tempfile::TempDir,
        store: &'static Store,
        is_home: bool,
    }

    impl Fixture {
        fn new(game: &str) -> Self {
            let folder = tempfile::tempdir().unwrap();
            for name in ["game", "cache", "backups"] {
                fs::create_dir(folder.path().join(name)).unwrap();
            }
            Fixture {
                folder,
                store: Store::of(game).unwrap(),
                is_home: false,
            }
        }

        fn at(&self, name: &str) -> PathBuf {
            self.folder.path().join(name)
        }

        fn shop(&self) -> Shop {
            Shop {
                store: self.store,
                folder: self.at("game"),
                root: self.at("game"),
                is_home: self.is_home,
            }
        }

        fn write(&self, path: &str, bytes: impl AsRef<[u8]>) {
            let path = self.at("game").join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }

        fn read(&self, path: &str) -> Option<String> {
            fs::read_to_string(self.at("game").join(path)).ok()
        }

        fn blob(&self, bytes: &[u8]) -> Value {
            let sha256 = sha256_hex(bytes);
            fs::write(self.at("cache").join(&sha256), bytes).unwrap();
            json!({ "sha256": sha256, "size": bytes.len() })
        }

        fn file(&self, path: &str, bytes: impl AsRef<[u8]>) -> Value {
            let mut file = self.blob(bytes.as_ref());
            file["path"] = path.into();
            file
        }

        fn packed(&self, path: &str, bytes: &[u8]) -> Value {
            let packed = self.blob(&compress_to_vec(bytes, CompressionLevel::Fastest));
            json!({ "path": path, "sha256": sha256_hex(bytes), "size": bytes.len(), "packed": packed })
        }

        fn index(&self, packages: &[Value]) -> Value {
            json!({
                "schema": "modstoke.store/2",
                "game": self.store.game.id,
                "channel": "test",
                "published": "2026-12-24T21:00:00Z",
                "minManager": "0.3.0",
                "packages": packages,
            })
        }

        fn parse(&self, packages: &[Value]) -> Result<Index, String> {
            match self
                .store
                .parse(self.index(packages).to_string().as_bytes(), "test")?
            {
                Reading::Index(index) => Ok(index),
                Reading::NeedsManager(version) => Err(format!("needs {version}")),
            }
        }

        fn install(
            &self,
            index: &Index,
            wanted: &[&str],
            replace: bool,
        ) -> Result<Installed, String> {
            let wanted: Vec<_> = wanted.iter().map(|id| id.to_string()).collect();
            self.shop().install(
                index,
                &wanted,
                replace,
                &self.at("cache"),
                &self.at("backups"),
                &mut |_, _, _| {},
            )
        }

        fn states(&self, index: &Index) -> Vec<State> {
            self.shop()
                .survey(index)
                .unwrap()
                .2
                .iter()
                .map(|found| found.state)
                .collect()
        }

        fn downloads(&self, index: &Index, wanted: &str) -> Vec<u64> {
            let empty = self.at("nothing");
            let (_, copies, found) = self.shop().survey(index).unwrap();
            let chosen = choose(index, &found, &copies, &[wanted.to_owned()]).unwrap();
            missing(index, &found, &chosen, &empty)
                .values()
                .map(|fetch| fetch.size)
                .collect()
        }

        fn loader(&self, version: &str) -> Value {
            let bytes = format!("MZ GPS5 loader {version}\0 gps5LoaderRunsFromHome");
            json!({
                "kind": "loader", "id": "gps5.loader", "name": "Loader", "version": version,
                "files": [self.file("avicap32.dll", bytes), self.file("gps5_mods/_loader/Gps5.Loader.dll", version)],
            })
        }

        fn gps5_mod(&self, id: &str, version: &str, files: &[(&str, &str)]) -> Value {
            let about = json!({ "id": id, "version": version }).to_string();
            let mut list = vec![self.file("mod.json", about)];
            list.extend(files.iter().map(|(path, text)| self.file(path, text)));
            json!({ "kind": "mod", "id": id, "name": id, "version": version, "folder": id, "files": list })
        }
    }

    fn refused(result: Result<Index, String>) -> String {
        result.err().expect("the index was accepted")
    }

    #[test]
    fn refuses_places_that_are_not_the_packages_own() {
        let store = Fixture::new("gps5");
        let package = |kind: &str, folder: &str, path: &str| {
            json!({
                "kind": kind, "id": "one", "name": "One", "version": "1.0", "folder": folder,
                "files": [store.file(path, "text")],
            })
        };
        for path in [
            "../load_order.txt",
            "a/../../b",
            "C:/x",
            "/x",
            "a\\b",
            "aux.txt",
            "x.",
            "a//b",
        ] {
            assert!(
                refused(store.parse(&[package("mod", "one", path)])).contains("unsafe path"),
                "{path}"
            );
        }
        for folder in ["", "..", "a/b", "_config", "_loader", "con"] {
            assert!(
                refused(store.parse(&[package("mod", folder, "a.txt")])).contains("no folder"),
                "{folder}"
            );
        }
        for path in [
            "d3d11.dll",
            "gps5_mods/_config/a.cfg",
            "gps5_mods/_loader2/a",
            "gps5_mods/other/a.dll",
        ] {
            assert!(
                refused(store.parse(&[package("loader", "", path)])).contains("may not write"),
                "{path}"
            );
        }
        store
            .parse(&[package("loader", "", "gps5_mods/_loader/a.dll")])
            .unwrap();

        let mut twice = package("mod", "one", "a.txt");
        twice["files"] = json!([store.file("a.txt", "1"), store.file("A.txt", "2")]);
        assert!(refused(store.parse(&[twice.clone()])).contains("two files"));
        twice["files"] = json!([store.file("a", "1"), store.file("a/b", "2")]);
        assert!(refused(store.parse(&[twice])).contains("as a folder"));
    }

    #[test]
    fn grows_with_newer_stores() {
        let store = Fixture::new("gps5");
        let mut known = store.gps5_mod("one", "1.0", &[]);
        known["colour"] = "red".into();
        let later = json!({ "kind": "scenario", "id": "two", "name": "Two", "version": "1.0", "maps": [1, 2] });
        let index = store.parse(&[known.clone(), later]).unwrap();
        assert!(store.states(&index) == [State::New, State::Blocked]);
        store.install(&index, &["one"], false).unwrap();
        assert!(store
            .install(&index, &["two"], false)
            .err()
            .unwrap()
            .contains("newer"));

        let parse = |change: &dyn Fn(&mut Value)| {
            let mut index = store.index(&[known.clone()]);
            change(&mut index);
            store.store.parse(index.to_string().as_bytes(), "test")
        };
        let needs = |reading| matches!(reading, Ok(Reading::NeedsManager(_)));
        assert!(needs(parse(&|index| index["minManager"] = "99.0".into())));
        assert!(needs(parse(
            &|index| *index = json!({ "schema": "modstoke.store/3" })
        )));
        assert!(parse(&|index| index["game"] = "rounds".into()).is_err());
        assert!(parse(&|index| index["channel"] = "stable".into()).is_err());
        assert!(parse(&|index| index["schema"] = "modstoke.store/1".into()).is_err());
    }

    #[test]
    fn installs_with_what_is_needed_and_then_has_nothing_to_do() {
        let store = Fixture::new("gps5");
        store.write("gps5_mods/_config/one.cfg", "mine");
        let mut one = store.gps5_mod("one", "1.0", &[("plugins/one.dll", "code")]);
        one["dependencies"] = json!([{ "id": "two", "minVersion": "2.0" }]);
        let mut two = store.gps5_mod("two", "2.1", &[]);
        two["dependencies"] = json!([{ "id": "one" }]); // a circle
        let index = store
            .parse(&[
                store.loader("0.12"),
                one,
                two,
                store.gps5_mod("three", "1.0", &[]),
            ])
            .unwrap();
        assert_eq!(store.downloads(&index, "one").len(), 5);

        let installed = store.install(&index, &["one"], false).unwrap();
        assert_eq!(installed.names, ["Loader", "two", "one"]);
        assert!(installed.backup.is_none());
        assert_eq!(
            store.read("gps5_mods/one/plugins/one.dll").as_deref(),
            Some("code")
        );
        assert_eq!(
            store.read("gps5_mods/_config/one.cfg").as_deref(),
            Some("mine")
        );
        assert!(!store.at("game/gps5_mods/_store").exists());
        assert!(
            store.states(&index) == [State::Current, State::Current, State::Current, State::New]
        );
        assert!(store.downloads(&index, "one").is_empty());
    }

    #[test]
    fn a_need_the_store_cannot_meet_stops_the_install() {
        let store = Fixture::new("gps5");
        let mut one = store.gps5_mod("one", "1.0", &[]);
        one["dependencies"] = json!([{ "id": "two", "minVersion": "3.0" }]);
        let index = store
            .parse(&[one, store.gps5_mod("two", "2.0", &[])])
            .unwrap();
        assert!(store
            .install(&index, &["one"], false)
            .err()
            .unwrap()
            .contains("needs two 3.0"));
        // The player's own copy is new enough.
        store.write(
            "gps5_mods/two/mod.json",
            r#"{ "id": "two", "version": "3.1" }"#,
        );
        store.install(&index, &["one"], false).unwrap();
    }

    #[test]
    fn updates_only_what_changed_and_keeps_what_the_player_added() {
        let store = Fixture::new("gps5");
        let old = store.gps5_mod(
            "one",
            "1.0",
            &[
                ("data/a.txt", "a"),
                ("data/b.txt", "b"),
                ("old/c.txt", "c"),
                ("d.txt", "d"),
            ],
        );
        store
            .install(
                &store.parse(std::slice::from_ref(&old)).unwrap(),
                &["one"],
                false,
            )
            .unwrap();
        store.write("gps5_mods/one/data/notes.txt", "added");
        store.write("gps5_mods/one/data/b.txt", "changed");

        let new = store.gps5_mod(
            "one",
            "1.1",
            &[("data/a.txt", "a"), ("data/b.txt", "bb"), ("d.txt", "d")],
        );
        let index = store.parse(&[new]).unwrap();
        assert!(store.states(&index) == [State::Update]);
        assert_eq!(
            store.downloads(&index, "one").len(),
            2,
            "mod.json and b.txt"
        );
        let backup = store
            .install(&index, &["one"], false)
            .unwrap()
            .backup
            .unwrap();
        assert_eq!(
            fs::read_to_string(Path::new(&backup).join("gps5_mods/one/data/b.txt")).unwrap(),
            "changed"
        );
        assert_eq!(
            store.read("gps5_mods/one/data/b.txt").as_deref(),
            Some("bb")
        );
        assert_eq!(
            store.read("gps5_mods/one/data/notes.txt").as_deref(),
            Some("added")
        );
        assert!(!store.at("game/gps5_mods/one/old").exists());

        let index = store.parse(&[old]).unwrap();
        assert!(store.states(&index) == [State::Older]);
        let mut rebuilt = store.gps5_mod(
            "one",
            "1.1",
            &[("data/a.txt", "A"), ("data/b.txt", "bb"), ("d.txt", "d")],
        );
        assert!(store.states(&store.parse(&[rebuilt.clone()]).unwrap()) == [State::Rebuilt]);
        rebuilt["files"][1] = store.file("data/a.txt", "a");
        fs::remove_file(store.at("game/gps5_mods/one/d.txt")).unwrap();
        assert!(store.states(&store.parse(&[rebuilt]).unwrap()) == [State::Repair]);
    }

    #[test]
    fn asks_before_it_replaces_the_players_own_copy() {
        let store = Fixture::new("gps5");
        store.write(
            "gps5_mods/One by hand/mod.json",
            r#"{ "id": "one", "version": "0.9" }"#,
        );
        store.write("gps5_mods/One by hand/plugins/extra.dll", "extra");
        store.write("gps5_mods/load_order.txt", "two\r\n#One by hand\r\n");
        let index = store.parse(&[store.gps5_mod("one", "1.0", &[])]).unwrap();
        assert!(store.states(&index) == [State::Yours]);
        assert!(store.install(&index, &["one"], false).is_err());
        assert!(store
            .at("game/gps5_mods/One by hand/plugins/extra.dll")
            .is_file());

        let backup = store
            .install(&index, &["one"], true)
            .unwrap()
            .backup
            .unwrap();
        assert!(Path::new(&backup)
            .join("gps5_mods/One by hand/plugins/extra.dll")
            .is_file());
        assert!(!store.at("game/gps5_mods/One by hand").exists());
        assert_eq!(
            store.read("gps5_mods/load_order.txt").as_deref(),
            Some("two\n#one\n")
        );
        assert!(store.states(&index) == [State::Current]);
    }

    #[test]
    fn a_copy_with_the_same_files_needs_nothing() {
        let store = Fixture::new("gps5");
        let one = store.gps5_mod("one", "1.0", &[("a.txt", "a")]);
        store.write(
            "gps5_mods/one/mod.json",
            json!({ "id": "one", "version": "1.0" }).to_string(),
        );
        store.write("gps5_mods/one/a.txt", "a");
        assert!(store.states(&store.parse(&[one]).unwrap()) == [State::Current]);
    }

    #[test]
    fn leaves_another_programs_file_alone() {
        let store = Fixture::new("gps5");
        store.write("avicap32.dll", "MZ someone else's");
        let index = store.parse(&[store.loader("0.12")]).unwrap();
        assert!(store.states(&index) == [State::Blocked]);
        assert!(store.install(&index, &["gps5.loader"], true).is_err());

        store.write("avicap32.dll", "MZ GPS5 loader 0.11\0");
        assert!(store.states(&index) == [State::Yours]);
        store.install(&index, &["gps5.loader"], true).unwrap();
        assert_eq!(store.shop().loader().unwrap().as_deref(), Some("0.12"));
    }

    #[test]
    fn checks_packed_files_before_and_after_unpacking() {
        let store = Fixture::new("gps5");
        let text = "the same words again and again, ".repeat(200);
        let one = |file: Value| json!({ "kind": "mod", "id": "one", "name": "One", "version": "1.0", "folder": "one", "files": [file] });
        let good = store.packed("a.txt", text.as_bytes());
        assert!(good["packed"]["size"].as_u64() < good["size"].as_u64());

        let mut too_long = good.clone();
        too_long["size"] = 100.into();
        let mut other = good.clone();
        other["sha256"] = sha256_hex(b"other").into();
        for wrong in [too_long, other] {
            let index = store.parse(&[one(wrong.clone())]).unwrap();
            assert!(store
                .install(&index, &["one"], false)
                .err()
                .unwrap()
                .contains("isn't the file"));
            assert!(
                !store.at("game/gps5_mods/one").exists()
                    && !store.at("game/gps5_mods/_store").exists()
            );
            assert!(!store
                .at("cache")
                .join(wrong["packed"]["sha256"].as_str().unwrap())
                .exists());
            store.packed("a.txt", text.as_bytes());
        }
        let cached = store
            .at("cache")
            .join(good["packed"]["sha256"].as_str().unwrap());
        fs::write(&cached, "not zstd").unwrap();
        let index = store.parse(&[one(good)]).unwrap();
        assert!(store.install(&index, &["one"], false).is_err());
        store.packed("a.txt", text.as_bytes());
        store.install(&index, &["one"], false).unwrap();
        assert_eq!(
            store.read("gps5_mods/one/a.txt").as_deref(),
            Some(text.as_str())
        );
    }

    #[test]
    #[cfg(windows)]
    fn puts_everything_back_when_a_file_is_in_use() {
        use std::os::windows::fs::OpenOptionsExt;
        let store = Fixture::new("gps5");
        let old = store.gps5_mod(
            "one",
            "1.0",
            &[("a.txt", "a"), ("b.txt", "b"), ("c.txt", "c")],
        );
        store
            .install(&store.parse(&[old]).unwrap(), &["one"], false)
            .unwrap();
        let before = store.read("gps5_mods/_store.json");
        let index = store
            .parse(&[store.gps5_mod(
                "one",
                "2.0",
                &[("a.txt", "A"), ("b.txt", "B"), ("n.txt", "n")],
            )])
            .unwrap();
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(store.at("game/gps5_mods/one/b.txt"))
            .unwrap();
        assert!(store
            .install(&index, &["one"], false)
            .err()
            .unwrap()
            .contains("Nothing was changed"));
        drop(held);
        for (path, text) in [
            ("a.txt", Some("a")),
            ("b.txt", Some("b")),
            ("c.txt", Some("c")),
            ("n.txt", None),
        ] {
            assert_eq!(
                store.read(&format!("gps5_mods/one/{path}")).as_deref(),
                text,
                "{path}"
            );
        }
        assert_eq!(store.read("gps5_mods/_store.json"), before);
        assert!(!store.at("game/gps5_mods/_store").exists());
        store.install(&index, &["one"], false).unwrap();
    }

    fn tree(folder: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
        let mut all = BTreeMap::new();
        for entry in fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                all.extend(tree(&path));
            }
            all.insert(path.clone(), fs::read(path).ok());
        }
        all
    }

    /// Cuts an install after each of its moves, and its undo after each of those, and then lets the undo finish.
    #[test]
    fn puts_everything_back_wherever_an_install_and_its_undo_are_cut_short() {
        for moved in 0.. {
            let mut is_installed = false;
            for undone in 0.. {
                let store = Fixture::new("gps5");
                for (path, text) in [
                    ("a.txt", "a"),
                    ("file", "becomes a folder"),
                    ("folder/x.txt", "becomes a file"),
                    ("gone/y.txt", "goes"),
                ] {
                    store.write(&format!("gps5_mods/one/{path}"), text);
                }
                store.write("gps5_mods/_store.json", "record");
                let before = tree(&store.at("game"));
                let steps = [
                    ("one/file", false),
                    ("one/folder/x.txt", false),
                    ("one/gone/y.txt", false),
                    ("one/a.txt", true),
                    ("one/file/in.txt", true),
                    ("one/folder", true),
                    ("new/deep/z.txt", true),
                    ("_store.json", true),
                ]
                .map(|(path, brings)| Step {
                    path: Path::new("gps5_mods").join(path),
                    brings,
                });
                let shop = store.shop();
                std::mem::forget(shop.start_work().unwrap());
                for (at, _) in steps.iter().enumerate().filter(|(_, step)| step.brings) {
                    fs::write(shop.work("new", at), "newer").unwrap();
                }
                let listed = serde_json::to_vec(&steps).unwrap();
                fs::write(store.at("game/gps5_mods/_store").join(STEPS), listed).unwrap();

                MOVES_LEFT.set(moved);
                is_installed |= shop.apply(&steps).is_ok();
                MOVES_LEFT.set(undone);
                let is_undone = shop.undo(&steps).is_ok();
                MOVES_LEFT.set(usize::MAX);
                assert_eq!(shop.recover().unwrap(), !is_undone);
                assert!(
                    tree(&store.at("game")) == before,
                    "cut after {moved} moves and {undone} back"
                );
                assert!(!shop.recover().unwrap());
                if is_undone {
                    break;
                }
            }
            if is_installed {
                break;
            }
        }
    }

    #[test]
    fn a_file_may_become_a_folder_and_a_folder_a_file() {
        let store = Fixture::new("gps5");
        let install = |version, files: &[(&str, &str)]| {
            let index = store.parse(&[store.gps5_mod("one", version, files)]);
            store.install(&index.unwrap(), &["one"], false).unwrap();
        };
        install("1.0", &[("data", "file")]);
        install("2.0", &[("data/x.txt", "in it")]);
        assert_eq!(
            store.read("gps5_mods/one/data/x.txt").as_deref(),
            Some("in it")
        );
        install("3.0", &[("data", "file")]);
        assert_eq!(store.read("gps5_mods/one/data").as_deref(), Some("file"));
    }

    #[test]
    fn a_mod_may_move_into_the_folder_another_one_leaves() {
        let store = Fixture::new("gps5");
        let package = |id, folder: &str, version, own| {
            let files = [("own.txt", own), ("licence.txt", "same")];
            let mut package = store.gps5_mod(id, version, &files);
            package["folder"] = folder.into();
            package
        };
        let index = store.parse(&[package("one", "x", "1.0", "one")]).unwrap();
        store.install(&index, &["one"], false).unwrap();
        let moved = [
            package("two", "x", "1.0", "two"),
            package("one", "one", "1.1", "one"),
        ];
        let index = store.parse(&moved).unwrap();
        store.install(&index, &["two", "one"], true).unwrap();
        for (place, text) in [("one", "one"), ("x", "two")] {
            let read = |name| store.read(&format!("gps5_mods/{place}/{name}"));
            assert_eq!(read("own.txt").as_deref(), Some(text));
            assert_eq!(read("licence.txt").as_deref(), Some("same"), "of {place}");
        }
        assert!(store.states(&index) == [State::Current, State::Current]);
    }

    #[test]
    fn a_folder_taken_over_belongs_to_the_mod_that_took_it() {
        let taken_over = || {
            let store = Fixture::new("gps5");
            let package = |id, folder: &str, version| {
                let files = [("own.txt", id), ("licence.txt", "same")];
                let mut package = store.gps5_mod(id, version, &files);
                package["folder"] = folder.into();
                package
            };
            let index = store.parse(&[package("one", "x", "1.0")]).unwrap();
            store.install(&index, &["one"], false).unwrap();
            let index = store.parse(&[package("two", "x", "1.0"), package("one", "one", "1.1")]);
            let index = index.unwrap();
            store.install(&index, &["two"], true).unwrap();
            (store, index)
        };
        let has_all = |store: &Fixture| {
            let read = |name| store.read(&format!("gps5_mods/x/{name}"));
            assert_eq!(read("own.txt").as_deref(), Some("two"));
            assert_eq!(read("licence.txt").as_deref(), Some("same"));
        };

        let (store, index) = taken_over();
        assert!(store.states(&index) == [State::Current, State::New]);
        store.install(&index, &["one"], false).unwrap();
        has_all(&store);
        assert!(store.states(&index) == [State::Current, State::Current]);

        let (store, _) = taken_over();
        assert!(store.shop().remove("one", &store.at("backups")).is_err());
        has_all(&store);
    }

    #[test]
    fn removes_only_its_own_files() {
        let store = Fixture::new("gps5");
        let index = store
            .parse(&[store.gps5_mod("one", "1.0", &[("data/a.txt", "a"), ("b.txt", "b")])])
            .unwrap();
        store.install(&index, &["one"], false).unwrap();
        store.write("gps5_mods/one/data/notes.txt", "added");
        store.write("gps5_mods/one/b.txt", "changed");
        let backup = store
            .shop()
            .remove("One", &store.at("backups"))
            .unwrap()
            .unwrap();
        assert!(Path::new(&backup).join("gps5_mods/one/b.txt").is_file());
        assert!(store.at("game/gps5_mods/one/data/notes.txt").is_file());
        assert!(!store.at("game/gps5_mods/one/b.txt").exists());
        assert!(store.shop().remove("one", &store.at("backups")).is_err());
    }

    #[test]
    fn what_comes_from_a_file_is_the_players_own() {
        let store = Fixture::new("gps5");
        let index = store
            .parse(&[
                store.loader("0.12"),
                store.gps5_mod("one", "1.0", &[("a.txt", "a")]),
            ])
            .unwrap();
        store.install(&index, &["one"], false).unwrap();
        let game = store.at("game");
        assert!(installed_folder(&GPS5, &game, "One") && !installed_folder(&GPS5, &game, ""));
        forget(&GPS5, &game, &[game.join("gps5_mods").join("one")]).unwrap();
        assert!(!installed_folder(&GPS5, &game, "one"));
        assert!(store.states(&index) == [State::Current, State::Current]);
        store.write("gps5_mods/one/a.txt", "b");
        assert!(store.states(&index) == [State::Current, State::Yours]);
        forget(&GPS5, &game, &[game.join("gps5_mods").join("_loader")]).unwrap();
        store.write("gps5_mods/_loader/Gps5.Loader.dll", "0.13");
        assert!(store.states(&index)[0] == State::Yours);
    }

    #[test]
    fn a_home_keeps_the_loader_in_its_own_place() {
        let mut store = Fixture::new("gps5");
        store.is_home = true;
        let index = store.parse(&[store.loader("0.12")]).unwrap();
        store.install(&index, &["gps5.loader"], false).unwrap();
        assert!(
            store.at("game/boot/avicap32.dll").is_file() && !store.at("game/avicap32.dll").exists()
        );
        assert!(store.states(&index) == [State::Current]);
        // Back in the game folder, the same record holds.
        fs::rename(
            store.at("game/boot/avicap32.dll"),
            store.at("game/avicap32.dll"),
        )
        .unwrap();
        store.is_home = false;
        assert!(store.states(&index) == [State::Current]);
    }

    fn plugin(id: &str, version: &str) -> Vec<u8> {
        let mut bytes = b"MZ \x01\x00\x07 not it".to_vec();
        bytes.extend([1, 0]);
        for text in [id, "A mod", version] {
            bytes.push(text.len() as u8);
            bytes.extend(text.as_bytes());
        }
        bytes.extend([0, 0]);
        bytes
    }

    #[test]
    fn rounds_mods_take_the_place_of_a_loose_dll_and_stay_off() {
        let store = Fixture::new("rounds");
        store.write("BepInEx/core/BepInEx.dll", "core");
        store.write("BepInEx/plugins/Mod.dll", plugin("me.mod", "1.0.0"));
        store.write("BepInEx/plugins/Other.dll", plugin("me.other", "1.0.0"));
        let package = |version: &str| {
            json!({
                "kind": "mod", "id": "me.mod", "name": "A mod", "version": version, "folder": "A mod",
                "files": [store.file("Mod.dll", plugin("me.mod", version))],
            })
        };
        let index = store.parse(&[package("1.1.0")]).unwrap();
        assert!(store.states(&index) == [State::Yours]);
        store.install(&index, &["me.mod"], true).unwrap();
        assert!(!store.at("game/BepInEx/plugins/Mod.dll").exists());
        assert!(store.at("game/BepInEx/plugins/Other.dll").is_file());

        let folder = store.at("game/BepInEx/plugins/A mod");
        fs::rename(folder.join("Mod.dll"), folder.join("Mod.dll.disabled")).unwrap();
        assert!(store.states(&index) == [State::Current]);
        store
            .install(
                &store.parse(&[package("1.2.0")]).unwrap(),
                &["me.mod"],
                false,
            )
            .unwrap();
        assert_eq!(
            fs::read(folder.join("Mod.dll.disabled")).unwrap(),
            plugin("me.mod", "1.2.0")
        );
        assert!(!folder.join("Mod.dll").exists());
    }

    #[test]
    fn a_rounds_dll_from_a_file_takes_the_place_of_the_stores_copy() {
        let store = Fixture::new("rounds");
        store.write("BepInEx/core/BepInEx.dll", "core");
        let index = store.parse(&[json!({
            "kind": "mod", "id": "me.mod", "name": "A mod", "version": "1.0.0", "folder": "A mod",
            "files": [store.file("Mod.dll", plugin("me.mod", "1.0.0"))],
        })]);
        let index = index.unwrap();
        store.install(&index, &["me.mod"], false).unwrap();
        let plugins = store.at("game").join(relative("BepInEx/plugins"));
        let folder = plugins.join("A mod");
        fs::rename(folder.join("Mod.dll"), folder.join("Mod.dll.disabled")).unwrap();

        let own = store.at("Mod.dll");
        fs::write(&own, plugin("me.mod", "1.1.0")).unwrap();
        rounds::add(&plugins, &own).unwrap();
        let newer = plugin("me.mod", "1.1.0");
        assert_eq!(fs::read_dir(&plugins).unwrap().count(), 1);
        assert_eq!(
            tree(&folder),
            [(folder.join("Mod.dll.disabled"), Some(newer))].into()
        );
        assert!(store.states(&index) == [State::Yours]);

        fs::write(&own, plugin("me.other", "1.0.0")).unwrap();
        rounds::add(&plugins, &own).unwrap();
        assert!(plugins.join("Mod.dll").is_file());
        assert_eq!(fs::read_dir(&plugins).unwrap().count(), 2);
    }

    #[test]
    fn a_rounds_mod_that_is_off_stays_off_when_its_dll_gets_another_name() {
        let store = Fixture::new("rounds");
        store.write("BepInEx/core/BepInEx.dll", "core");
        let install = |version, dll: &str| {
            let files = [
                store.file(dll, plugin("me.mod", version)),
                store.file(&format!("Library {version}.dll"), "MZ a library"),
            ];
            let index = store.parse(&[json!({
                "kind": "mod", "id": "me.mod", "name": "A mod", "version": version, "folder": "A mod",
                "files": files,
            })]);
            let index = index.unwrap();
            store.install(&index, &["me.mod"], false).unwrap();
            assert!(store.states(&index) == [State::Current]);
        };
        install("1.0.0", "Mod.dll");
        let folder = store.at("game/BepInEx/plugins/A mod");
        fs::rename(folder.join("Mod.dll"), folder.join("Mod.dll.disabled")).unwrap();
        install("2.0.0", "ModTwo.dll");
        let mut names: Vec<_> = tree(&folder).into_keys().collect();
        names.sort();
        assert_eq!(
            names,
            ["Library 2.0.0.dll", "ModTwo.dll.disabled"].map(|name| folder.join(name))
        );
    }

    #[test]
    fn takes_a_loader_out_of_its_authors_archive() {
        let store = Fixture::new("rounds");
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (path, text) in [
            ("winhttp.dll", "doorstop"),
            ("BepInEx/core/BepInEx.dll", "core"),
            ("changelog.txt", "new"),
        ] {
            zip.start_file(path, zip::write::FileOptions::default())
                .unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        let archive = store.blob(&zip.finish().unwrap().into_inner());
        let loader = |page: &str, core: &str| {
            let mut source = archive.clone();
            source["url"] = format!("{page}v5.4.23.6/BepInEx.zip").into();
            json!({
                "kind": "loader", "id": "bepinex", "name": "BepInEx", "version": "5.4.23.6", "source": source,
                "files": [
                    { "path": "winhttp.dll", "sha256": sha256_hex(b"doorstop"), "size": 8 },
                    { "path": "BepInEx/core/BepInEx.dll", "sha256": sha256_hex(core.as_bytes()), "size": 4 },
                ],
            })
        };
        let page = store.store.releases[0];
        assert!(
            refused(store.parse(&[loader("https://example.com/", "core")]))
                .contains("doesn't know")
        );
        assert!(
            refused(store.parse(&[loader(&format!("{page}../../../other/"), "core")]))
                .contains("doesn't know")
        );

        let wrong = store.parse(&[loader(page, "cure")]).unwrap();
        assert!(store.install(&wrong, &["bepinex"], false).is_err());
        assert!(!store.at("game/winhttp.dll").exists());
        let index = store.parse(&[loader(page, "core")]).unwrap();
        assert_eq!(
            store.downloads(&index, "bepinex"),
            [archive["size"].as_u64().unwrap()]
        );
        store.install(&index, &["bepinex"], false).unwrap();
        assert_eq!(
            store.read("BepInEx/core/BepInEx.dll").as_deref(),
            Some("core")
        );
        assert!(store.at("game/winhttp.dll").is_file() && !store.at("game/changelog.txt").exists());
    }

    #[test]
    fn shows_what_the_catalog_says_and_only_links_to_the_site() {
        let store = Fixture::new("gps5");
        let index = store
            .parse(&[store.loader("0.12"), store.gps5_mod("one", "1.0", &[])])
            .unwrap();
        let catalog = json!({
            "mods": [{
                "id": "one", "page": "//example.com", "summary": "Does one thing.", "unknown": 1,
                "media": [{ "kind": "video", "path": "/v" }, { "kind": "image", "path": "/a/one.webp", "alt": "One" }],
                "changes": [{ "version": "1.0", "date": "2026-12-24", "text": "First." }],
            }],
        });
        let shown = |catalog: &[u8]| {
            show(
                &store.shop(),
                &index,
                &Catalog::read(catalog),
                &store.at("nothing"),
            )
            .unwrap()
        };
        let offers = shown(catalog.to_string().as_bytes());
        assert_eq!(offers[1].summary, "Does one thing.");
        assert!(offers[1].page.is_none());
        assert_eq!(
            offers[1].picture.as_ref().unwrap().address,
            "https://modstoke.com/a/one.webp"
        );
        assert_eq!(offers[1].brings, ["Loader"]);
        assert!(offers[1].download > offers[0].download);
        assert_eq!(shown(b"broken").len(), 2);
    }

    #[test]
    fn shows_what_is_not_in_the_channel_yet() {
        let store = Fixture::new("gps5");
        let index = store.parse(&[store.gps5_mod("one", "1.0", &[])]).unwrap();
        let catalog = json!({
            "mods": [
                { "id": "One", "name": "One" },
                { "id": "two", "name": "Two", "page": "/mods/two/", "summary": "Does two things." },
                { "id": "nameless" },
            ],
        });
        let catalog = Catalog::read(catalog.to_string().as_bytes());
        let ids = |coming: Vec<Coming>| -> Vec<String> {
            coming.into_iter().map(|entry| entry.id).collect()
        };
        assert_eq!(ids(catalog.coming(None)), ["One", "two"]);
        let coming = catalog.coming(Some(&index));
        assert_eq!(
            coming[0].page.as_deref(),
            Some("https://modstoke.com/mods/two/")
        );
        assert_eq!(ids(coming), ["two"]);
    }

    #[test]
    fn says_which_installed_mods_need_one() {
        let store = Fixture::new("gps5");
        let needing_one = ["two", "three"].map(|id| {
            let mut package = store.gps5_mod(id, "1.0", &[]);
            package["dependencies"] = json!([{ "id": "One" }]);
            package
        });
        let [two, three] = needing_one;
        let index = store.parse(&[store.gps5_mod("one", "1.0", &[]), two, three]);
        let index = index.unwrap();
        store.install(&index, &["two"], false).unwrap();
        let cache = store.at("nothing");
        let offers = show(&store.shop(), &index, &Catalog::default(), &cache).unwrap();
        assert_eq!(offers[0].needed_by, ["two"]);
        assert!(offers[1].needed_by.is_empty());
    }

    #[test]
    fn offers_a_loader_only_to_the_versions_it_is_for() {
        let store = Fixture::new("gps5-2027");
        let mut packages = [
            store.loader("0.13"),
            store.gps5_mod("one", "1.0", &[]),
            store.gps5_mod("two", "1.0", &[]),
        ];
        packages[0]["gameVersions"] = json!(["2027 1.02"]);
        packages[1]["gameVersions"] = json!(["2027 1.01"]);
        packages[2]["gameVersions"] = json!(["1.18", "2027"]);
        let index = |builds: Value| {
            let mut index = store.index(&packages);
            index["builds"] = builds;
            match store.store.parse(index.to_string().as_bytes(), "test") {
                Ok(Reading::Index(index)) => index,
                _ => panic!("the index was refused"),
            }
        };
        store.write("_start.exe", gps5::tests::game_exe(0x6A00_0001));
        for builds in [json!({}), json!({ "6A000001": "2027 1.03" })] {
            let index = index(builds);
            assert!(store.states(&index) == [State::Blocked, State::New, State::New]);
            let error = store.install(&index, &["two"], false).err().unwrap();
            assert_eq!(
                error,
                "Loader: It's for version 2027 1.02 of the game, and you have another one."
            );
        }
        let index = index(json!({ "6A000001": "2027 1.02" }));
        let cache = store.at("nothing");
        let offers = show(&store.shop(), &index, &Catalog::default(), &cache).unwrap();
        let warned: Vec<_> = offers.iter().map(|offer| offer.warning.is_some()).collect();
        assert_eq!(warned, [false, true, false]);
        store.install(&index, &["two"], false).unwrap();
        assert!(store.read("gps5_mods/two/mod.json").is_some());
    }

    #[test]
    fn mods_go_in_with_a_newer_loader_than_the_stores() {
        let store = Fixture::new("gps5-2027");
        store.write("_start.exe", gps5::tests::game_exe(0x6A00_0002));
        let mut packages = [store.loader("0.13"), store.gps5_mod("one", "1.0", &[])];
        packages[0]["gameVersions"] = json!(["2027 1.02"]);
        packages[1]["gameVersions"] = json!(["2027"]);
        let index = store.parse(&packages).unwrap();
        let loader = |builds: &str| format!("MZ GPS5 loader 0.14\0 GPS5 builds: {builds}\0");
        store.write("avicap32.dll", loader("6A000001 2027 1.02"));
        assert!(store.install(&index, &["one"], false).is_err());
        store.write("avicap32.dll", loader("6A000002 2027 1.03"));
        assert!(store.states(&index) == [State::Blocked, State::New]);
        store.install(&index, &["one"], false).ok().unwrap();
        assert!(store.read("gps5_mods/one/mod.json").is_some());
        assert_eq!(
            store.read("avicap32.dll").unwrap(),
            loader("6A000002 2027 1.03")
        );
    }

    #[test]
    fn a_pack_brings_the_mods_it_lists() {
        let store = Fixture::new("gps5");
        let pack = json!({
            "kind": "pack", "id": "gps5.both", "name": "Both", "version": "1",
            "dependencies": [{ "id": "one" }, { "id": "two", "minVersion": "2.0" }],
        });
        let index = store
            .parse(&[
                store.loader("0.12"),
                store.gps5_mod("one", "1.0", &[]),
                store.gps5_mod("two", "2.1", &[]),
                store.gps5_mod("three", "1.0", &[]),
                pack.clone(),
            ])
            .unwrap();
        let shown = || {
            let cache = store.at("nothing");
            let mut offers = show(&store.shop(), &index, &Catalog::default(), &cache).unwrap();
            offers.pop().unwrap()
        };
        let offer = shown();
        assert!(offer.is_pack && offer.state == State::New);
        assert_eq!(offer.mods, ["one", "two"]);
        assert_eq!(offer.brings, ["Loader", "one", "two"]);

        // A mod of it that's there is kept, whatever its version, and one that's off has to be turned on.
        store.write(
            "gps5_mods/one/mod.json",
            r#"{ "id": "one", "version": "0.9" }"#,
        );
        let installed = store.install(&index, &["gps5.both"], false).unwrap();
        assert_eq!(installed.names, ["Loader", "two"]);
        assert!(shown().state == State::Current);
        store.write("gps5_mods/load_order.txt", "one\n#two\n");
        let offer = shown();
        assert!(offer.state == State::New && offer.brings.is_empty());
        assert_eq!(offer.wakes[0].id, "two");
        assert!(store.read("gps5_mods/three/mod.json").is_none());

        for (field, value) in [
            ("dependencies", json!([])),
            ("files", json!([store.file("a", "1")])),
        ] {
            let mut broken = pack.clone();
            broken[field] = value;
            assert!(refused(store.parse(&[broken])).contains("isn't a list of mods"));
        }
    }

    #[test]
    fn tells_what_an_installed_mod_lacks() {
        let store = Fixture::new("gps5");
        let mut one = store.gps5_mod("one", "1.0", &[]);
        one["dependencies"] = json!([{ "id": "two" }]);
        let mut two = store.gps5_mod("two", "1.0", &[]);
        two["dependencies"] = json!([{ "id": "three" }]);
        let index = store
            .parse(&[
                store.loader("0.12"),
                one.clone(),
                two,
                store.gps5_mod("three", "1.0", &[]),
            ])
            .unwrap();
        store.install(&index, &["one"], false).unwrap();
        let shown = |index: &Index| {
            let cache = store.at("nothing");
            show(&store.shop(), index, &Catalog::default(), &cache)
                .unwrap()
                .remove(1)
        };
        let offer = shown(&index);
        assert!(offer.state == State::Current && offer.brings.is_empty() && offer.wakes.is_empty());

        store.write("gps5_mods/load_order.txt", "one\ntwo\n#three\n");
        assert_eq!(shown(&index).wakes[0].id, "three");
        fs::remove_dir_all(store.at("game/gps5_mods/two")).unwrap();
        assert_eq!(shown(&index).brings, ["two"]);

        // A store that doesn't have it any more still shows the mod as installed.
        one["dependencies"] = json!([{ "id": "gone" }]);
        let index = store.parse(&[store.loader("0.12"), one]).unwrap();
        let offer = shown(&index);
        assert!(offer.state == State::Current);
        assert!(offer.warning.unwrap().contains("needs gone"));
    }

    #[test]
    fn says_when_a_copy_installed_by_hand_is_behind() {
        let store = Fixture::new("gps5");
        let index = store.parse(&[store.gps5_mod("one", "1.10", &[])]).unwrap();
        let newer = |version: &str| {
            let about = format!(r#"{{ "id": "one", "version": "{version}" }}"#);
            store.write("gps5_mods/one/mod.json", about);
            let cache = store.at("nothing");
            let offers = show(&store.shop(), &index, &Catalog::default(), &cache).unwrap();
            assert!(offers[0].state == State::Yours);
            offers[0].is_newer
        };
        assert!(newer("1.9"));
        assert!(!newer("1.10") && !newer("2.0") && !newer(""));
    }

    #[test]
    fn leaves_the_mods_of_vortex_to_it() {
        let store = Fixture::new("gps5");
        let index = store
            .parse(&[
                store.loader("0.12"),
                store.gps5_mod("one", "1.1", &[]),
                store.gps5_mod("two", "1.0", &[]),
            ])
            .unwrap();
        store.write("avicap32.dll", "MZ GPS5 loader 0.11\0");
        store.write(
            "vortex.deployment.json",
            r#"{ "files": [{ "relPath": "avicap32.dll" }] }"#,
        );
        store.write(
            "gps5_mods/one/mod.json",
            r#"{ "id": "one", "version": "1.0" }"#,
        );
        store.write(
            "gps5_mods/vortex.deployment.gps5.json",
            r#"{ "files": [{ "relPath": "one\\mod.json" }] }"#,
        );
        assert!(store.states(&index) == [State::Blocked, State::Blocked, State::New]);
        assert!(store
            .install(&index, &["one"], true)
            .err()
            .unwrap()
            .contains("Vortex"));
        assert_eq!(
            store.install(&index, &["two"], false).unwrap().names,
            ["two"]
        );
    }
}
