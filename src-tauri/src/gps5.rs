//! Geo-Political Simulator 5, its yearly editions and their mod loader. The loader is an avicap32.dll the game loads
//! from its own folder, or from boot\ in a Modstoke home. Each mod is a folder in gps5_mods; load_order.txt lists them,
//! "#name" for one that's off, and _config holds the mods' settings.
//!
//! Every edition is a game of its own with its own folder, mods and store. A loader only works in the builds of the game
//! it was made for, so it says which those are and goes nowhere else.
use crate::game_store::{self, Copy};
use crate::games::{self, Game, Location, ModCount, Setup, GPS5, GPS5_2026, GPS5_2027};
use crate::{modstoke_home, safe_fs, server, system, vortex};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const LOADER: &str = "avicap32.dll";
const LOADER_NAME: &[u8] = b"GPS5 loader ";
// The export of a loader that looks for gps5_mods beside boot\ when it isn't in the game folder.
const HOME_EXPORT: &[u8] = b"gps5LoaderRunsFromHome";
// The builds a loader was made for follow this in the DLL: the link time of _start.exe, a space and the version's name,
// with a semicolon between two of them.
const BUILDS: &[u8] = b"GPS5 builds: ";
const MAX_BUILDS: usize = 4096;
// Loaders before 0.12 don't list any. They were made for this one.
const FIRST_BUILD: (u32, &str) = (0x6840_715E, "1.18");
const MODS: &str = "gps5_mods";
pub(crate) const ORDER: &str = "load_order.txt";
const CONFIG: &str = "_config";
const CRASHES: &str = "_crashes";
const LOADER_FOLDER: &str = "_loader";
const MAX_TEXT: usize = 1 << 20;
const MAX_LOADER: usize = 64 << 20;
const MAX_FILES: usize = 20_000;
const MAX_UNPACKED: u64 = 8 << 30;
// What the loader reads in a mod's folder, and what the Manager calls it.
const PARTS: [(&str, &str); 4] = [
    ("plugins", "Code"),
    ("tables", "Game data"),
    ("files", "Game files"),
    ("interface", "Pages"),
];

struct Edition {
    game: &'static Game,
    /// The folder of its tables, which no other edition has.
    tables: &'static str,
    /// What the loader and mod.json call it.
    id: &'static str,
    home: &'static str,
}

const EDITIONS: [Edition; 3] = [
    Edition {
        game: &GPS5,
        tables: "dat_9",
        id: "5",
        home: "GeoPoliticalSimulator5",
    },
    Edition {
        game: &GPS5_2026,
        tables: "dat_11",
        id: "2026",
        home: "GeoPoliticalSimulator2026",
    },
    Edition {
        game: &GPS5_2027,
        tables: "dat_12",
        id: "2027",
        home: "GeoPoliticalSimulator2027",
    },
];

/// How well a mod or package suits the installed game.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Fit {
    Yes,
    OtherVersion,
    No,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gps5 {
    folder: String,
    mods_folder: String,
    home: Option<String>,
    suggested_home: Option<String>,
    loader: Option<String>,
    /// The loader was made for another version of the game.
    loader_differs: bool,
    /// This loader can run from outside the game folder.
    loader_moves: bool,
    /// The runner that starts the game with an outside loader is beside the Manager.
    runner: bool,
    running: bool,
    mods: Vec<Mod>,
    crashes: Vec<Crash>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mod {
    folder: String,
    id: String,
    name: String,
    version: Option<String>,
    author: Option<String>,
    description: Option<String>,
    enabled: bool,
    /// Why the loader skips it.
    problem: Option<String>,
    needs: Vec<Need>,
    /// Vortex put it there and looks after it.
    from_vortex: bool,
    parts: Vec<&'static str>,
    has_settings: bool,
    /// Files of mods earlier in the order that this one replaces, as (file, mod).
    replaces: Vec<(String, String)>,
}

/// A mod that another one needs.
#[derive(Clone, Serialize)]
pub struct Need {
    id: String,
    name: String,
    /// The earliest version that will do, empty when any will.
    version: String,
    state: Standing,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Standing {
    Fine,
    Off,
    Old,
    Missing,
}

/// What an archive holds, before anything of it is installed.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Contents {
    names: Vec<String>,
    has_loader: bool,
    /// What its mods need and wouldn't find.
    needs: Vec<Need>,
}

#[derive(Serialize)]
pub struct Crash {
    file: String,
    time: u64,
    size: u64,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Games {
    One(String),
    Several(Vec<String>),
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Manifest {
    id: Option<String>,
    name: Option<String>,
    version: Option<String>,
    author: Option<String>,
    description: Option<String>,
    /// The editions and versions the mod is made for.
    game: Option<Games>,
    dependencies: BTreeMap<String, String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Setting {
    key: String,
    value: String,
    default: Option<String>,
    about: String,
    kind: &'static str,
    /// The values of a choice, or what a switch writes for on and off.
    choices: Vec<String>,
}

#[derive(Deserialize)]
pub struct Choice {
    folder: String,
    enabled: bool,
}

fn loader_path(folder: &Path, home: Option<&Path>) -> PathBuf {
    match home {
        Some(home) => home.join("boot").join(LOADER),
        None => folder.join(LOADER),
    }
}

fn after<'a>(bytes: &'a [u8], mark: &[u8]) -> Option<&'a [u8]> {
    let at = bytes
        .windows(mark.len())
        .position(|window| window == mark)?;
    Some(&bytes[at + mark.len()..])
}

/// The version in a loader's banner, none for any other avicap32.dll.
fn loader_version(bytes: &[u8]) -> Option<String> {
    let rest = after(bytes, LOADER_NAME)?;
    let version = rest
        .iter()
        .take(16)
        .take_while(|byte| byte.is_ascii_digit() || **byte == b'.');
    Some(version.map(|byte| char::from(*byte)).collect())
}

fn read_loader(folder: &Path, home: Option<&Path>) -> Option<Vec<u8>> {
    let bytes = fs::read(loader_path(folder, home)).ok()?;
    loader_version(&bytes).is_some().then_some(bytes)
}

/// The version of the loader at `path`, none when it is another program's avicap32.dll.
pub(crate) fn version_of_loader(path: &Path) -> Option<String> {
    loader_version(&fs::read(path).ok()?)
}

/// The builds of the game a loader was made for, with what their versions are called.
fn known_builds(loader: &[u8]) -> Vec<(u32, String)> {
    let Some(rest) = after(loader, BUILDS) else {
        return vec![(FIRST_BUILD.0, FIRST_BUILD.1.into())];
    };
    let rest = &rest[..rest.len().min(MAX_BUILDS)];
    let list = rest.split(|byte| *byte == 0).next().unwrap_or_default();
    let list = String::from_utf8_lossy(list);
    let read = |known: &str| {
        let (build, version) = known.trim().split_once(' ')?;
        Some((u32::from_str_radix(build, 16).ok()?, version.to_owned()))
    };
    list.split(';').filter_map(read).collect()
}

/// What the Manager itself knows a build of the game as.
pub(crate) fn version_of(build: u32) -> Option<&'static str> {
    (build == FIRST_BUILD.0).then_some(FIRST_BUILD.1)
}

/// The link time of the game in `folder`, which every release changes. The game only states its version on screen.
pub(crate) fn build(folder: &Path) -> Option<u32> {
    let mut head = [0; 4096];
    File::open(folder.join(GPS5.exe))
        .ok()?
        .read_exact(&mut head)
        .ok()?;
    let number = |at: usize| Some(u32::from_le_bytes(head.get(at..at + 4)?.try_into().ok()?));
    number(number(0x3C)? as usize + 8)
}

/// What the loader calls the version of the game in `folder`, none when it was made for others.
fn known_version(folder: &Path, loader: &[u8]) -> Option<String> {
    let build = build(folder)?;
    let mut builds = known_builds(loader).into_iter();
    builds
        .find(|(known, _)| *known == build)
        .map(|(_, version)| version)
}

/// The version of the loader at `path`, when it knows the game in `folder`.
pub(crate) fn fitting_loader(folder: &Path, path: &Path) -> Option<String> {
    let loader = fs::read(path).ok()?;
    known_version(folder, &loader)?;
    loader_version(&loader)
}

fn edition(id: &str) -> Result<&'static Edition, String> {
    let mut editions = EDITIONS.iter();
    editions
        .find(|edition| edition.game.id == id)
        .ok_or_else(|| "The Manager doesn't know this edition.".into())
}

/// The edition and the number in the name of a version. "2027 1.02" has both, "2027" is any version of that edition, and
/// a number alone is one of the first edition's.
fn read_version(name: &str) -> (&str, &str) {
    match name.trim().split_once(' ') {
        Some((edition, number)) => (edition, number.trim()),
        None if name.is_empty() || name.contains('.') => (EDITIONS[0].id, name.trim()),
        None => (name.trim(), ""),
    }
}

/// How well something made for `versions` suits the `installed` version of an edition, by the loader's own rules. What
/// names none is older than the yearly editions, so it's for the first one.
pub(crate) fn fit(game: &Game, versions: &[String], installed: Option<&str>) -> Fit {
    let installed = installed.map(|name| read_version(name).1);
    let suits = |name: &str| match read_version(name) {
        (id, _) if !edition(game.id).is_ok_and(|edition| edition.id == id) => Fit::No,
        (_, "") => Fit::Yes,
        (_, number) if installed == Some(number) => Fit::Yes,
        _ => Fit::OtherVersion,
    };
    let best = versions.iter().map(|name| suits(name)).min();
    best.unwrap_or_else(|| suits(""))
}

/// Refuses the folder of another edition, whose executable has the same name.
pub(crate) fn check_edition(game: &Game, folder: &Path) -> Result<(), String> {
    let found = EDITIONS
        .iter()
        .find(|edition| folder.join(edition.tables).is_dir());
    match found {
        Some(edition) if edition.game.id == game.id => Ok(()),
        Some(edition) => Err(format!(
            "That is {}. Choose {} in the folder of {}.",
            edition.game.name, game.exe, game.name
        )),
        None => Err(format!("{} isn't in this folder.", game.name)),
    }
}

/// The edition and where it is installed, before something is done with it.
fn installed(app: &tauri::AppHandle, id: &str) -> Result<(&'static Edition, Location), String> {
    let edition = edition(id)?;
    Ok((edition, games::require(app, edition.game)?))
}

fn text(root: &Path, relative: &Path) -> Result<Option<String>, String> {
    let Some(bytes) = safe_fs::read_bounded(root, relative, MAX_TEXT)? else {
        return Ok(None);
    };
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    Ok(Some(String::from_utf8_lossy(bytes).into_owned()))
}

/// Mod folders in the order the loader reads them, with whether each is on. Folders the list doesn't name come last.
fn read_order(mods: &Path) -> Result<Vec<(String, bool)>, String> {
    let mut names = Vec::new();
    match fs::read_dir(mods) {
        Ok(entries) => {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if entry.path().is_dir() && !name.starts_with('_') {
                    names.push(name);
                }
            }
        }
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("{} could not be read: {error}", mods.display())),
    }
    names.sort();
    let mut ordered = Vec::new();
    for line in text(mods, Path::new(ORDER))?.unwrap_or_default().lines() {
        let line = line.trim_end();
        let enabled = !line.starts_with('#');
        let name = line.strip_prefix('#').unwrap_or(line).to_lowercase();
        if let Some(at) = names.iter().position(|known| known.to_lowercase() == name) {
            ordered.push((names.remove(at), enabled));
        }
    }
    ordered.extend(names.into_iter().map(|name| (name, true)));
    Ok(ordered)
}

pub(crate) fn copies(mods: &Path, game: &Game) -> Result<Vec<Copy>, String> {
    let edition = edition(game.id)?;
    let copies = read_order(mods)?.into_iter().map(|(folder, enabled)| {
        let (found, _) = read_mod(mods, folder, enabled, edition);
        Copy {
            path: found.folder.into(),
            id: found.id,
            name: found.name,
            version: found.version,
            enabled: found.enabled,
        }
    });
    Ok(copies.collect())
}

pub(crate) fn read_order_text(mods: &Path) -> Result<String, String> {
    Ok(text(mods, Path::new(ORDER))?.unwrap_or_default())
}

/// `order` with one mod's folder under another name, on or off as before.
pub(crate) fn renamed_in_order(order: &str, from: &str, to: &str) -> String {
    let lines = order.lines().map(str::trim_end).map(|line| {
        let name = line.strip_prefix('#').unwrap_or(line);
        match name.eq_ignore_ascii_case(from) {
            true => format!("{}{to}\n", &line[..line.len() - name.len()]),
            false => format!("{line}\n"),
        }
    });
    lines.collect()
}

// The loader's own rule: numbers between dots, and anything after them ends the comparison.
pub(crate) fn is_older(version: &str, than: &str) -> bool {
    let numbers = |version: &str| -> Vec<u32> {
        let mut numbers = Vec::new();
        for part in version.split('.') {
            let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
            numbers.push(digits.parse().unwrap_or(0));
            if digits.len() < part.len() {
                break;
            }
        }
        numbers
    };
    let (mut left, mut right) = (numbers(version), numbers(than));
    let length = left.len().max(right.len());
    left.resize(length, 0);
    right.resize(length, 0);
    left < right
}

/// "game_fixes" as "Game fixes", for a mod whose mod.json has no name.
fn readable(folder: &str) -> String {
    let words = folder.replace(['_', '-'], " ");
    let mut letters = words.trim().chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => folder.to_owned(),
    }
}

impl Manifest {
    fn games(&self) -> &[String] {
        match &self.game {
            Some(Games::One(name)) => std::slice::from_ref(name),
            Some(Games::Several(names)) => names,
            None => &[],
        }
    }
}

/// Where a mod can keep a part for an edition: beside its mod.json for all it is made for, or in a folder for one. Table
/// edits beside mod.json are only for the first edition it names, because rows and columns move between editions.
fn part_folders(
    mod_folder: &Path,
    part: &str,
    games: &[String],
    edition: &Edition,
) -> Vec<PathBuf> {
    let first = &games[..games.len().min(1)];
    let shared = part != "tables" || fit(edition.game, first, None) != Fit::No;
    let own = mod_folder.join("editions").join(edition.id).join(part);
    let folders = shared.then(|| mod_folder.join(part)).into_iter();
    folders.chain([own]).filter(|path| path.is_dir()).collect()
}

fn read_mod(
    mods: &Path,
    folder: String,
    enabled: bool,
    edition: &Edition,
) -> (Mod, BTreeMap<String, String>) {
    let path = mods.join(&folder);
    let mut problem = None;
    let manifest = match text(&path, Path::new("mod.json")) {
        Ok(Some(json)) => serde_json::from_str::<Manifest>(&json).unwrap_or_else(|error| {
            problem = Some(format!("Its mod.json can't be read: {error}"));
            Manifest::default()
        }),
        Ok(None) => Manifest::default(),
        Err(error) => {
            problem = Some(error);
            Manifest::default()
        }
    };
    if problem.is_none() && fit(edition.game, manifest.games(), None) == Fit::No {
        problem = Some(format!("It isn't made for {}.", edition.game.name));
    }
    let has = |part: &str| !part_folders(&path, part, manifest.games(), edition).is_empty();
    let parts = PARTS.iter().filter(|(part, _)| has(part));
    let parts = parts.map(|(_, name)| *name).collect();
    let id = manifest.id.unwrap_or_else(|| folder.clone());
    let found = Mod {
        name: manifest.name.unwrap_or_else(|| readable(&folder)),
        version: manifest.version,
        author: manifest.author,
        description: manifest.description,
        enabled,
        problem,
        needs: Vec::new(),
        from_vortex: false,
        parts,
        has_settings: mods.join(CONFIG).join(format!("{id}.cfg")).is_file(),
        replaces: Vec::new(),
        folder,
        id,
    };
    (found, manifest.dependencies)
}

/// What a mod's needs are checked against.
struct Known {
    id: String,
    name: String,
    version: Option<String>,
    enabled: bool,
}

impl From<&Mod> for Known {
    fn from(found: &Mod) -> Self {
        Known {
            id: found.id.clone(),
            name: found.name.clone(),
            version: found.version.clone(),
            enabled: found.enabled,
        }
    }
}

/// How a need stands, and what to say when it isn't met.
fn check_need(id: &str, version: &str, known: &[Known]) -> (Need, Option<String>) {
    let other = known.iter().find(|known| known.id == id);
    let name = other.map_or_else(|| readable(id), |other| other.name.clone());
    let installed = other.and_then(|other| other.version.as_deref());
    // An old one is of no use when it's turned on, so its age comes first.
    let (state, problem) = match other {
        None => (
            Standing::Missing,
            Some(format!("It needs {name}, which isn't installed.")),
        ),
        Some(_) if is_older(installed.unwrap_or(""), version) => (
            Standing::Old,
            Some(format!(
                "It needs {name} {version} or newer, and {} is installed.",
                installed.unwrap_or("a version without a number")
            )),
        ),
        Some(other) if !other.enabled => (
            Standing::Off,
            Some(format!("It needs {name}, which is off.")),
        ),
        _ => (Standing::Fine, None),
    };
    let need = Need {
        id: id.to_owned(),
        name,
        version: version.to_owned(),
        state,
    };
    (need, problem)
}

fn check_needs(mods: &mut [Mod], needs: &[BTreeMap<String, String>]) {
    let known: Vec<_> = mods.iter().map(Known::from).collect();
    for (found, needs) in mods.iter_mut().zip(needs) {
        for (id, version) in needs {
            let (need, problem) = check_need(id, version, &known);
            found.needs.push(need);
            if found.enabled && found.problem.is_none() {
                found.problem = problem;
            }
        }
    }
}

fn find_replacements(folder: &Path, mods: &mut [Mod], edition: &Edition) {
    let mut last: BTreeMap<String, String> = BTreeMap::new();
    for found in mods.iter_mut().filter(|found| found.enabled) {
        let mut shown = BTreeMap::new();
        for root in part_folders(&folder.join(&found.folder), "files", &[], edition) {
            let mut files = Vec::new();
            if safe_fs::collect_files(&root, &mut files).is_err() {
                continue;
            }
            for file in files {
                let file = file.strip_prefix(&root).unwrap_or(&file);
                let file = file.display().to_string();
                shown.insert(file.to_lowercase(), file);
            }
        }
        for (file, shown) in shown {
            if let Some(earlier) = last.insert(file, found.name.clone()) {
                found.replaces.push((shown, earlier));
            }
        }
    }
}

fn read_mods(folder: &Path, edition: &Edition) -> Result<Vec<Mod>, String> {
    let (mut mods, needs): (Vec<_>, Vec<_>) = read_order(folder)?
        .into_iter()
        .map(|(name, enabled)| read_mod(folder, name, enabled, edition))
        .unzip();
    let mut ids = BTreeSet::new();
    for found in mods.iter_mut().filter(|found| found.enabled) {
        if !ids.insert(found.id.clone()) {
            found.problem = Some(format!("Another mod is already called {}.", found.id));
        }
    }
    check_needs(&mut mods, &needs);
    find_replacements(folder, &mut mods, edition);
    if let Some(root) = folder.parent() {
        let deployed = vortex::deployed(root, &["", MODS]);
        for found in &mut mods {
            found.from_vortex = deployed.holds(&Path::new(MODS).join(&found.folder));
        }
    }
    Ok(mods)
}

fn read_crashes(mods: &Path) -> Vec<Crash> {
    let mut crashes: Vec<_> = fs::read_dir(mods.join(CRASHES))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let metadata = entry
                .metadata()
                .ok()
                .filter(|metadata| metadata.is_file())?;
            Some(Crash {
                file: entry.file_name().to_string_lossy().into_owned(),
                time: metadata
                    .modified()
                    .ok()?
                    .duration_since(UNIX_EPOCH)
                    .ok()?
                    .as_secs(),
                size: metadata.len(),
            })
        })
        .collect();
    crashes.sort_by_key(|crash| std::cmp::Reverse(crash.time));
    crashes
}

pub(crate) fn setup(folder: &Path) -> Result<Setup, String> {
    let home = modstoke_home::find(folder);
    let order = read_order(&home.as_deref().unwrap_or(folder).join(MODS))?;
    let loader = read_loader(folder, home.as_deref());
    let version = loader
        .as_deref()
        .and_then(|loader| known_version(folder, loader))
        .or_else(|| version_of(build(folder)?).map(str::to_owned));
    Ok(Setup {
        version,
        mods: loader.is_some().then(|| ModCount {
            on: order.iter().filter(|(_, enabled)| *enabled).count(),
            total: order.len(),
        }),
        loader: loader.and_then(|bytes| loader_version(&bytes)),
        home,
    })
}

#[tauri::command(async)]
pub fn read_gps5(app: tauri::AppHandle, game: String) -> Result<Option<Gps5>, String> {
    let edition = edition(&game)?;
    let Some(location) = games::locate(&app, edition.game)? else {
        return Ok(None);
    };
    let home = modstoke_home::find(&location.folder);
    let mods = home.as_deref().unwrap_or(&location.folder).join(MODS);
    let loader = read_loader(&location.folder, home.as_deref());
    Ok(Some(Gps5 {
        folder: location.folder.display().to_string(),
        loader_differs: loader
            .as_deref()
            .is_some_and(|loader| known_version(&location.folder, loader).is_none()),
        mods_folder: mods.display().to_string(),
        suggested_home: modstoke_home::free_home(edition.home)
            .map(|home| home.display().to_string()),
        loader_moves: loader
            .as_deref()
            .is_some_and(|bytes| after(bytes, HOME_EXPORT).is_some()),
        loader: loader.and_then(|bytes| loader_version(&bytes)),
        runner: modstoke_home::has_runner(),
        running: server::process::running(&location.executable)?,
        mods: read_mods(&mods, edition)?,
        crashes: read_crashes(&mods),
        home: home.map(|home| home.display().to_string()),
    }))
}

/// The mods folder of the closed game, before a change to it.
fn closed_mods(app: &tauri::AppHandle, id: &str) -> Result<PathBuf, String> {
    let (edition, location) = installed(app, id)?;
    games::prepare(edition.game, &location)?;
    Ok(games::mods_root(&location.folder).join(MODS))
}

/// Puts the mods in this order, each on or off.
pub(crate) fn arrange(mods: &Path, order: &[(PathBuf, bool)]) -> Result<(), String> {
    let order = order.iter().map(|(folder, enabled)| Choice {
        folder: folder.to_string_lossy().into_owned(),
        enabled: *enabled,
    });
    write_order(mods, &order.collect::<Vec<_>>())
}

fn write_order(mods: &Path, order: &[Choice]) -> Result<(), String> {
    let mut installed: Vec<_> = read_order(mods)?
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    let mut chosen: Vec<_> = order.iter().map(|choice| choice.folder.clone()).collect();
    installed.sort();
    chosen.sort();
    if installed != chosen {
        return Err("The mods folder changed in the meantime. Look at the list again.".into());
    }
    let lines: String = order
        .iter()
        .map(|choice| {
            format!(
                "{}{}\n",
                if choice.enabled { "" } else { "#" },
                choice.folder
            )
        })
        .collect();
    safe_fs::replace_durable(mods, ORDER, lines.as_bytes())
}

/// Saves which mods are on and the order they load in.
#[tauri::command(async)]
pub fn set_gps5_mods(
    app: tauri::AppHandle,
    game: String,
    order: Vec<Choice>,
) -> Result<(), String> {
    write_order(&closed_mods(&app, &game)?, &order)
}

/// Moves a mod to the Recycle Bin. Its settings stay for when it comes back.
#[tauri::command(async)]
pub fn remove_gps5_mod(app: tauri::AppHandle, game: String, folder: String) -> Result<(), String> {
    let mods = closed_mods(&app, &game)?;
    if !read_order(&mods)?.iter().any(|(name, _)| *name == folder) {
        return Err("This mod isn't in the mods folder any more.".into());
    }
    let root = mods.parent().unwrap_or(&mods);
    if vortex::deployed(root, &["", MODS]).holds(&Path::new(MODS).join(&folder)) {
        return Err("Vortex installed this mod. Remove it there.".into());
    }
    system::recycle(&mods.join(folder))
}

/// The folders of an archive that hold a mod. A mod.json marks one, and so does being in gps5_mods, because a mod's own
/// name can be that of a part, such as "interface". Only what is left is told by the parts in it.
fn mod_folders(entries: &[PathBuf]) -> BTreeSet<PathBuf> {
    let is = |part: &std::ffi::OsStr, name: &str| part.eq_ignore_ascii_case(name);
    let mut found: BTreeSet<PathBuf> = BTreeSet::new();
    let mut rest = Vec::new();
    for entry in entries {
        let parts: Vec<_> = entry.iter().collect();
        if let Some(at) = parts.iter().position(|part| is(part, MODS)) {
            if parts.len() > at + 2 && !parts[at + 1].to_string_lossy().starts_with('_') {
                found.insert(parts[..at + 2].iter().collect());
            }
        } else if parts.last().is_some_and(|name| is(name, "mod.json")) {
            found.insert(parts[..parts.len() - 1].iter().collect());
        } else {
            rest.push(parts);
        }
    }
    // A mod.json among another mod's files doesn't make a second mod.
    let all = found.clone();
    found.retain(|root| !root.ancestors().skip(1).any(|above| all.contains(above)));
    for parts in rest {
        let entry: PathBuf = parts.iter().collect();
        let is_part = |part: &&std::ffi::OsStr| PARTS.iter().any(|(known, _)| is(part, known));
        let folders = &parts[..parts.len() - 1];
        if let Some(at) = folders.iter().position(is_part) {
            if !entry.ancestors().any(|above| found.contains(above)) {
                found.insert(parts[..at].iter().collect());
            }
        }
    }
    found
}

fn open(archive: &Path) -> Result<zip::ZipArchive<File>, String> {
    let unreadable =
        |error: &dyn std::fmt::Display| format!("The archive could not be read: {error}");
    let file = File::open(archive).map_err(|error| unreadable(&error))?;
    let zip = zip::ZipArchive::new(file).map_err(|error| unreadable(&error))?;
    match zip.len() > MAX_FILES {
        true => Err("The archive has too many files for a mod.".into()),
        false => Ok(zip),
    }
}

/// The folder a mod of an archive goes into. When the archive is that folder itself, only its mod.json or the
/// archive's name can name it.
fn folder_name(mod_root: &Path, manifest: &Manifest, archive: &Path) -> String {
    let named = mod_root.file_name().or(archive.file_stem());
    let own = manifest
        .id
        .clone()
        .filter(|_| mod_root.file_name().is_none());
    own.unwrap_or_else(|| named.unwrap_or_default().to_string_lossy().into_owned())
}

fn inspect(archive: &Path, edition: &Edition, mods: &Path) -> Result<Contents, String> {
    let mut zip = open(archive)?;
    let mut entries = Vec::new();
    for index in 0..zip.len() {
        let entry = zip
            .by_index(index)
            .map_err(|error| format!("The archive could not be read: {error}"))?;
        if !entry.is_dir() {
            entries.push((PathBuf::from(entry.name().replace('/', "\\")), index));
        }
    }
    let paths: Vec<_> = entries.iter().map(|(path, _)| path.clone()).collect();
    let installed = read_mods(mods, edition)?;
    let (mut known, mut wanted, mut names) = (Vec::new(), Vec::new(), Vec::new());
    for root in mod_folders(&paths) {
        let about = root.join("mod.json");
        let about = entries
            .iter()
            .find(|(path, _)| path.as_os_str().eq_ignore_ascii_case(&about));
        let mut json = Vec::new();
        if let Some((_, index)) = about {
            let entry = zip.by_index(*index).map_err(|error| error.to_string())?;
            let read = entry.take(MAX_TEXT as u64).read_to_end(&mut json);
            read.map_err(|error| format!("The archive could not be read: {error}"))?;
        }
        let json = json.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&json);
        let manifest: Manifest = serde_json::from_slice(json).unwrap_or_default();
        let folder = folder_name(&root, &manifest, archive);
        let id = manifest.id.unwrap_or_else(|| folder.clone());
        let name = manifest.name.unwrap_or_else(|| readable(&folder));
        names.push(name.clone());
        wanted.extend(manifest.dependencies);
        known.push(Known {
            // A mod that's off stays off when another version of it comes in.
            enabled: installed
                .iter()
                .all(|found| found.id != id || found.enabled),
            id,
            name,
            version: manifest.version,
        });
    }
    known.extend(installed.iter().map(Known::from));
    let mut needs: Vec<Need> = Vec::new();
    for (id, version) in &wanted {
        let (need, problem) = check_need(id, version, &known);
        if problem.is_none() {
            continue;
        }
        match needs.iter_mut().find(|other| other.id == need.id) {
            Some(other) if is_older(&other.version, &need.version) => *other = need,
            Some(_) => {}
            None => needs.push(need),
        }
    }
    Ok(Contents {
        has_loader: paths.iter().any(|path| path == Path::new(LOADER)),
        names,
        needs,
    })
}

fn unpack(archive: &Path, staging: &Path) -> Result<Vec<PathBuf>, String> {
    let unreadable =
        |error: &dyn std::fmt::Display| format!("The archive could not be read: {error}");
    let mut zip = open(archive)?;
    let (mut entries, mut unpacked) = (Vec::new(), 0);
    for index in 0..zip.len() {
        let entry = zip.by_index(index).map_err(|error| unreadable(&error))?;
        if entry.is_dir() {
            continue;
        }
        let relative = PathBuf::from(entry.name().replace('/', "\\"));
        safe_fs::validate_relative_path(&relative)?;
        safe_fs::create_parent_dirs(staging, &relative)?;
        let mut file =
            File::create_new(staging.join(&relative)).map_err(|error| unreadable(&error))?;
        // The size an archive states for a file can be wrong, so the bytes themselves are counted.
        unpacked += std::io::copy(&mut entry.take(MAX_UNPACKED - unpacked + 1), &mut file)
            .map_err(|error| unreadable(&error))?;
        if unpacked > MAX_UNPACKED {
            return Err("The archive is too large for a mod.".into());
        }
        entries.push(relative);
    }
    Ok(entries)
}

/// Puts `from` at `to`; what was there waits in `aside` until the caller drops it.
fn swap(from: &Path, to: &Path, aside: &Path) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("{} could not be replaced: {error}", to.display());
    let had_old = to.exists();
    if had_old {
        fs::rename(to, aside).map_err(failed)?;
    }
    fs::rename(from, to).map_err(|error| {
        if had_old {
            let _ = fs::rename(aside, to);
        }
        failed(error)
    })
}

/// Installs the mods in an archive, and the loader when it is the loader's own package. Returns what was installed.
fn install(
    archive: &Path,
    edition: &Edition,
    folder: &Path,
    home: Option<&Path>,
) -> Result<Vec<String>, String> {
    let mods = home.unwrap_or(folder).join(MODS);
    let staging = tempfile::Builder::new()
        .prefix("_new-")
        .tempdir_in(home.unwrap_or(folder))
        .map_err(|error| format!("The mods folder can't be written to: {error}"))?;
    let new = staging.path().join("new");
    fs::create_dir(&new).map_err(|error| error.to_string())?;
    let entries = unpack(archive, &new)?;
    let old = staging.path().join("old");
    fs::create_dir(&old).map_err(|error| error.to_string())?;

    let mut swaps = Vec::new();
    let mut installed = Vec::new();
    let loader = new.join(LOADER);
    if loader.is_file() {
        let bytes = safe_fs::read_bounded(&new, Path::new(LOADER), MAX_LOADER)?.unwrap_or_default();
        let version =
            loader_version(&bytes).ok_or("The archive's avicap32.dll isn't the GPS5 loader.")?;
        if known_version(folder, &bytes).is_none() {
            let versions = known_builds(&bytes).into_iter().map(|(_, version)| version);
            let versions: Vec<_> = versions.collect();
            return Err(format!(
                "Loader {version} is for version {} of the game. Your {} is another one, so it can't load mods there.",
                versions.join(" or "),
                edition.game.name
            ));
        }
        if home.is_some() && after(&bytes, HOME_EXPORT).is_none() {
            return Err(
                "This loader only runs from the game folder. Move the mods back there first."
                    .into(),
            );
        }
        let managed = new.join(MODS).join(LOADER_FOLDER);
        if managed.is_dir() {
            swaps.push((managed, mods.join(LOADER_FOLDER)));
        }
        let target = loader_path(folder, home);
        if target.exists() && version_of_loader(&target).is_none() {
            return Err(format!(
                "{} belongs to another program, so the loader can't go there.",
                target.display()
            ));
        }
        swaps.push((loader, target));
        installed.push(format!("the loader {version}"));
    } else if read_loader(folder, home).is_none() {
        return Err("Install the loader first: choose its own package.".into());
    }

    for mod_root in mod_folders(&entries) {
        let source = new.join(&mod_root);
        let json = text(&source, Path::new("mod.json"))?.unwrap_or_default();
        let manifest: Manifest = serde_json::from_str(&json).unwrap_or_default();
        let fits = fit(edition.game, manifest.games(), None) != Fit::No;
        let name = folder_name(&mod_root, &manifest, archive);
        if !fits {
            return Err(format!(
                "{} isn't made for {}, so the loader would skip it.",
                manifest.name.unwrap_or_else(|| readable(&name)),
                edition.game.name
            ));
        }
        safe_fs::validate_relative_path(Path::new(&name))?;
        if name.starts_with('_') || Path::new(&name).components().count() != 1 {
            return Err(format!("{name} can't be the name of a mod's folder."));
        }
        installed.push(readable(&name));
        swaps.push((source, mods.join(name)));
    }
    let root = home.unwrap_or(folder);
    let deployed = vortex::deployed(root, &["", MODS]);
    let is_from_vortex = |to: &Path| {
        let place = to.strip_prefix(root).or(to.strip_prefix(folder));
        place.is_ok_and(|place| deployed.holds(place))
    };
    if let Some(at) = swaps.iter().position(|(_, to)| is_from_vortex(to)) {
        return Err(format!(
            "Vortex installed {} here. Update it there, or remove it there first.",
            swaps[at]
                .1
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
        ));
    }
    if installed.is_empty() {
        return Err("The archive has no mod for this game: no mod.json and none of the folders the loader reads.".into());
    }

    fs::create_dir_all(&mods).map_err(|error| error.to_string())?;
    for (number, (from, to)) in swaps.iter().enumerate() {
        let Err(error) = swap(from, to, &old.join(number.to_string())) else {
            continue;
        };
        for (number, (from, to)) in swaps[..number].iter().enumerate().rev() {
            let _ = fs::rename(to, from);
            let _ = fs::rename(old.join(number.to_string()), to);
        }
        // What couldn't be put back must not be deleted with the staging folder.
        if fs::remove_dir(&old).is_err() {
            let kept = staging.into_path().join("old");
            return Err(format!(
                "{error}. Files that were there before are in {}.",
                kept.display()
            ));
        }
        return Err(error);
    }
    let replaced: Vec<_> = swaps.into_iter().map(|(_, to)| to).collect();
    game_store::forget(edition.game, home.unwrap_or(folder), &replaced)?;
    Ok(installed)
}

/// What an archive would bring, and what its mods need that isn't here.
#[tauri::command(async)]
pub fn inspect_gps5_package(
    app: tauri::AppHandle,
    game: String,
    archive: PathBuf,
) -> Result<Contents, String> {
    let (edition, location) = installed(&app, &game)?;
    let mods = games::mods_root(&location.folder).join(MODS);
    inspect(&archive, edition, &mods)
}

#[tauri::command(async)]
pub fn install_gps5_package(
    app: tauri::AppHandle,
    game: String,
    archive: PathBuf,
) -> Result<Vec<String>, String> {
    let (edition, location) = installed(&app, &game)?;
    games::prepare(edition.game, &location)?;
    let home = modstoke_home::find(&location.folder);
    install(&archive, edition, &location.folder, home.as_deref())
}

fn setting(key: &str, value: &str, comments: &[&str]) -> Setting {
    let (mut about, mut default) = (Vec::new(), None);
    for comment in comments {
        match comment.strip_prefix("Default:") {
            Some(value) => default = Some(value.trim().to_owned()),
            None => about.push(*comment),
        }
    }
    let usual = default.as_deref().unwrap_or(value).to_lowercase();
    let words = about
        .last()
        .map(|line| line.trim_end_matches('.').replace(" or ", ", "))
        .unwrap_or_default();
    let listed: Vec<_> = words.split(", ").map(str::to_owned).collect();
    let single_words = listed.len() > 1
        && listed
            .iter()
            .all(|word| !word.is_empty() && !word.contains(' '));
    let (kind, choices) = match usual.as_str() {
        "true" | "false" => ("switch", vec!["true".into(), "false".into()]),
        "yes" | "no" => ("switch", vec!["yes".into(), "no".into()]),
        _ if single_words && listed.iter().any(|word| word.to_lowercase() == usual) => {
            ("choice", listed)
        }
        _ if usual.parse::<f64>().is_ok() => ("number", Vec::new()),
        _ => ("text", Vec::new()),
    };
    Setting {
        key: key.to_owned(),
        value: value.to_owned(),
        default,
        about: about.join(" "),
        kind,
        choices,
    }
}

fn parse_settings(config: &str) -> Vec<Setting> {
    let mut comments = Vec::new();
    let mut settings = Vec::new();
    for line in config.lines().map(str::trim) {
        if let Some(comment) = line.strip_prefix('#') {
            comments.push(comment.trim());
        } else if let Some((key, value)) = line.split_once('=') {
            settings.push(setting(key.trim(), value.trim(), &comments));
            comments.clear();
        } else {
            comments.clear();
        }
    }
    settings
}

pub(crate) fn config_name(id: &str) -> Result<PathBuf, String> {
    let name = PathBuf::from(format!("{id}.cfg"));
    safe_fs::validate_relative_path(&name)?;
    match name.components().count() {
        1 => Ok(name),
        _ => Err("This mod's id can't name a settings file.".into()),
    }
}

#[tauri::command(async)]
pub fn read_gps5_settings(
    app: tauri::AppHandle,
    game: String,
    id: String,
) -> Result<Vec<Setting>, String> {
    let (_, location) = installed(&app, &game)?;
    let folder = games::mods_root(&location.folder).join(MODS).join(CONFIG);
    Ok(parse_settings(
        &text(&folder, &config_name(&id)?)?.unwrap_or_default(),
    ))
}

/// Replaces one value and leaves every other byte of the file as it is.
fn with_value(config: &str, key: &str, value: &str) -> Option<String> {
    let mut found = false;
    let lines = config.split_inclusive('\n').map(|line| {
        let matches = !line.trim_start().starts_with('#')
            && line
                .split_once('=')
                .is_some_and(|(name, _)| name.trim() == key);
        if found || !matches {
            return line.to_owned();
        }
        found = true;
        let end = &line[line.trim_end_matches(['\r', '\n']).len()..];
        format!("{key} = {value}{end}")
    });
    let config = lines.collect();
    found.then_some(config)
}

#[tauri::command(async)]
pub fn set_gps5_setting(
    app: tauri::AppHandle,
    game: String,
    id: String,
    key: String,
    value: String,
) -> Result<(), String> {
    if value.contains(['\r', '\n']) {
        return Err("A setting has to fit on one line.".into());
    }
    let folder = closed_mods(&app, &game)?.join(CONFIG);
    let name = config_name(&id)?;
    let config = text(&folder, &name)?
        .ok_or("This mod has no settings yet. Start the game with it once.")?;
    let config = with_value(&config, &key, value.trim())
        .ok_or("This setting isn't in the mod's file any more.")?;
    safe_fs::replace_durable(&folder, &name.to_string_lossy(), config.as_bytes())
}

/// Moves the loader and its mods out of the game folder into a Modstoke home, or back.
#[tauri::command(async)]
pub fn move_gps5_mods(app: tauri::AppHandle, game: String, into_game: bool) -> Result<(), String> {
    let (edition, location) = installed(&app, &game)?;
    games::prepare(edition.game, &location)?;
    let deployed = vortex::deployed(&location.folder, &["", MODS]);
    if !into_game && (deployed.holds(Path::new(MODS)) || deployed.holds(Path::new(LOADER))) {
        return Err(
            "Vortex put mods in the game folder and keeps them there. Purge them in Vortex first."
                .into(),
        );
    }
    modstoke_home::move_mods(&location.folder, edition.home, into_game)
}

#[tauri::command(async)]
pub fn launch_gps5(app: tauri::AppHandle, game: String, mods: bool) -> Result<(), String> {
    let (edition, location) = installed(&app, &game)?;
    if server::process::running(&location.executable)? {
        return Err(format!("{} is already running.", edition.game.name));
    }
    games::prepare(edition.game, &location)?;
    match (modstoke_home::find(&location.folder), mods) {
        (Some(home), true) => modstoke_home::start_from_home(&home, &[]),
        (None, false) if location.folder.join(LOADER).is_file() => {
            Err("The mods are in the game folder, so they start with the game. Give them their own folder first.".into())
        }
        _ => games::start(edition.game, &location, &[]),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;

    fn write(root: &Path, relative: &str, text: &str) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn package(folder: &Path, name: &str, files: &[(&str, &str)]) -> PathBuf {
        let path = folder.join(name);
        let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
        for (name, text) in files {
            zip.start_file(*name, zip::write::FileOptions::default())
                .unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        path
    }

    /// The start of a _start.exe with this link time.
    pub(crate) fn game_exe(build: u32) -> Vec<u8> {
        let mut exe = vec![0; 4096];
        exe[0x3C] = 0x80;
        exe[0x88..0x8C].copy_from_slice(&build.to_le_bytes());
        exe
    }

    fn game_folder(root: &Path, name: &str, build: u32) -> PathBuf {
        let folder = root.join(name);
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join(GPS5.exe), game_exe(build)).unwrap();
        folder
    }

    #[test]
    fn reads_mods_like_the_loader() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        write(
            root,
            "load_order.txt",
            "World_Data\r\n#skip_intro\r\nnot_there\r\n",
        );
        write(
            root,
            "world_data/mod.json",
            "{ \"version\": \"1.1\", \"dependencies\": { \"base\": \"2.0\" } }",
        );
        write(root, "skip_intro/files/vid/intro.avi", "");
        write(
            root,
            "base/mod.json",
            "{ \"name\": \"The base\", \"version\": \"1.10\" }",
        );
        write(root, "base/files/Vid/a.avi", "");
        write(root, "zz/files/vid/A.avi", "");
        write(root, "_config/base.cfg", "a = 1\n");
        let mods = read_mods(root, &EDITIONS[0]).unwrap();
        let shown: Vec<_> = mods
            .iter()
            .map(|found| (found.name.as_str(), found.enabled))
            .collect();
        assert_eq!(
            shown,
            [
                ("World data", true),
                ("Skip intro", false),
                ("The base", true),
                ("Zz", true)
            ]
        );
        assert_eq!(
            mods[0].problem.as_deref(),
            Some("It needs The base 2.0 or newer, and 1.10 is installed.")
        );
        assert!(mods[2].has_settings && mods[2].problem.is_none());
        assert_eq!(
            mods[3].replaces,
            [("vid\\A.avi".to_owned(), "The base".to_owned())]
        );
    }

    #[test]
    fn compares_versions_by_number() {
        assert!(is_older("1.9", "1.10"));
        assert!(is_older("", "1.0"));
        assert!(!is_older("1.10", "1.9.5"));
        assert!(!is_older("1.0-beta", "1.0"));
    }

    #[test]
    fn saves_the_order_only_for_the_mods_that_are_there() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        write(root, "a/mod.json", "{}");
        write(root, "b/mod.json", "{}");
        let choice = |folder: &str, enabled| Choice {
            folder: folder.into(),
            enabled,
        };
        assert!(write_order(root, &[choice("a", true)]).is_err());
        write_order(root, &[choice("a", true), choice("b", true)]).unwrap();
        write_order(root, &[choice("b", false), choice("a", true)]).unwrap();
        assert_eq!(fs::read_to_string(root.join(ORDER)).unwrap(), "#b\na\n");
        assert_eq!(
            read_order(root).unwrap(),
            [("b".to_owned(), false), ("a".to_owned(), true)]
        );
    }

    #[test]
    fn changes_one_setting_and_nothing_else() {
        let config = "# vulkan or opengl\r\n# Default: vulkan\r\nrenderer = vulkan\r\n\r\n# Smooth edges: 1 (off), 2, 4 or 8 samples\r\n# Default: 4\r\nantialiasing = 4\r\nvsync=true";
        let settings = parse_settings(config);
        let kinds: Vec<_> = settings
            .iter()
            .map(|setting| (setting.key.as_str(), setting.kind))
            .collect();
        assert_eq!(
            kinds,
            [
                ("renderer", "choice"),
                ("antialiasing", "number"),
                ("vsync", "switch")
            ]
        );
        assert_eq!(settings[0].choices, ["vulkan", "opengl"]);
        assert_eq!(
            settings[1].about,
            "Smooth edges: 1 (off), 2, 4 or 8 samples"
        );
        let changed = with_value(config, "renderer", "opengl").unwrap();
        assert_eq!(
            changed,
            config.replace("renderer = vulkan", "renderer = opengl")
        );
        assert!(with_value(&changed, "vsync", "false")
            .unwrap()
            .ends_with("vsync = false"));
        assert!(with_value(config, "Default: 4", "1").is_none());
    }

    #[test]
    fn installs_the_loader_then_mods_and_keeps_the_rest() {
        let folder = tempfile::tempdir().unwrap();
        let game = game_folder(folder.path(), "game", FIRST_BUILD.0);
        let first = &EDITIONS[0];
        let lone = package(
            folder.path(),
            "my mod.zip",
            &[
                ("plugins/a.dll", "1"),
                ("mod.json", "{ \"id\": \"my_mod\" }"),
            ],
        );
        assert!(install(&lone, first, &game, None).is_err());
        assert_eq!(fs::read_dir(&game).unwrap().count(), 1);

        let own = package(
            folder.path(),
            "loader.zip",
            &[
                ("avicap32.dll", "MZ GPS5 loader 0.11\0"),
                ("gps5_mods/_loader/Gps5.Loader.dll", "new"),
                ("gps5_mods/game_fixes/plugins/game_fixes.dll", "1.17"),
            ],
        );
        assert_eq!(
            install(&own, first, &game, None).unwrap(),
            ["the loader 0.11", "Game fixes"]
        );
        assert_eq!(setup(&game).unwrap().loader.as_deref(), Some("0.11"));

        write(&game, "gps5_mods/_config/my_mod.cfg", "a = 1\n");
        write(&game, "gps5_mods/my_mod/plugins/old.dll", "0");
        assert_eq!(install(&lone, first, &game, None).unwrap(), ["My mod"]);
        assert!(game.join("gps5_mods/my_mod/plugins/a.dll").is_file());
        assert!(!game.join("gps5_mods/my_mod/plugins/old.dll").exists());
        assert!(game.join("gps5_mods/_config/my_mod.cfg").is_file());
        assert_eq!(fs::read_dir(&game).unwrap().count(), 3);

        let outside = package(folder.path(), "bad.zip", &[("../plugins/a.dll", "1")]);
        assert!(install(&outside, first, &game, None).is_err());
    }

    #[test]
    fn finds_the_mods_in_an_archive() {
        let found = |entries: &[&str]| -> Vec<String> {
            let entries: Vec<_> = entries
                .iter()
                .map(|entry| PathBuf::from(entry.replace('/', "\\")))
                .collect();
            mod_folders(&entries)
                .iter()
                .map(|root| root.display().to_string().replace('\\', "/"))
                .collect()
        };
        assert_eq!(
            found(&[
                "gps5_mods/interface/mod.json",
                "gps5_mods/interface/interface/a.html",
                "gps5_mods/files/files/b",
                "gps5_mods/_loader/x.dll",
                "gps5_mods/readme.txt"
            ]),
            ["gps5_mods/files", "gps5_mods/interface"]
        );
        assert_eq!(
            found(&[
                "interface/mod.json",
                "interface/plugins/a.dll",
                "interface/data/b"
            ]),
            ["interface"]
        );
        assert_eq!(
            found(&["mod.json", "plugins/a.dll", "files/mod.json"]),
            [""]
        );
        assert_eq!(
            found(&["My mod/plugins/a.dll", "My mod/tables/b.tsv", "readme.txt"]),
            ["My mod"]
        );
        assert_eq!(found(&["interface/a.html"]), [""]);
        assert!(found(&["readme.txt", "docs/a.txt"]).is_empty());
    }

    #[test]
    fn leaves_everything_as_it_was_when_an_install_fails() {
        let folder = tempfile::tempdir().unwrap();
        let game = game_folder(folder.path(), "game", FIRST_BUILD.0);
        let first = &EDITIONS[0];
        write(&game, "avicap32.dll", "MZ somebody else's");
        let own = package(
            folder.path(),
            "loader.zip",
            &[
                ("avicap32.dll", "MZ GPS5 loader 0.12\0"),
                ("gps5_mods/a/plugins/a.dll", "new"),
                ("gps5_mods/b/plugins/b.dll", "new"),
            ],
        );
        install(&own, first, &game, None).unwrap_err();
        assert_eq!(
            fs::read_to_string(game.join("avicap32.dll")).unwrap(),
            "MZ somebody else's"
        );
        write(&game, "avicap32.dll", "MZ GPS5 loader 0.11\0");
        write(&game, "gps5_mods/a/plugins/a.dll", "old");
        write(&game, "gps5_mods/b/plugins/b.dll", "old");
        let held = std::fs::OpenOptions::new()
            .read(true)
            .open(game.join("gps5_mods/b/plugins/b.dll"))
            .unwrap();
        let error = install(&own, first, &game, None);
        drop(held);
        error.unwrap_err();
        assert_eq!(setup(&game).unwrap().loader.as_deref(), Some("0.11"));
        for name in ["a", "b"] {
            assert_eq!(
                fs::read_to_string(game.join(format!("gps5_mods/{name}/plugins/{name}.dll")))
                    .unwrap(),
                "old"
            );
        }
        assert_eq!(
            install(&own, first, &game, None).unwrap(),
            ["the loader 0.12", "A", "B"]
        );
        assert_eq!(fs::read_dir(&game).unwrap().count(), 3);
    }

    #[test]
    fn a_loader_only_goes_into_the_builds_it_knows() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let first = game_folder(root, "first", FIRST_BUILD.0);
        let newest = game_folder(root, "newest", 0x6A00_0001);
        let old = package(root, "0.11.zip", &[(LOADER, "MZ GPS5 loader 0.11\0")]);
        let both = "MZ GPS5 builds: 6840715E 1.18; 6A000001 2027 1.02\0 GPS5 loader 0.13\0";
        let both = package(root, "0.13.zip", &[(LOADER, both)]);
        assert_eq!(
            install(&old, &EDITIONS[2], &newest, None).unwrap_err(),
            "Loader 0.11 is for version 1.18 of the game. Your Geo-Political Simulator 2027 Edition is another one, so it can't load mods there."
        );
        assert_eq!(fs::read_dir(&newest).unwrap().count(), 1);
        install(&old, &EDITIONS[0], &first, None).unwrap();
        install(&both, &EDITIONS[0], &first, None).unwrap();
        install(&both, &EDITIONS[2], &newest, None).unwrap();
        // A game that Steam has updated since is a build the loader doesn't know.
        fs::write(newest.join(GPS5.exe), game_exe(0x6A00_0002)).unwrap();
        assert!(install(&both, &EDITIONS[2], &newest, None).is_err());
    }

    #[test]
    fn keeps_the_mods_of_other_editions_out() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let game = game_folder(root, "game", 0x6A00_0001);
        write(&game, LOADER, "MZ GPS5 loader 0.13\0");
        let archive =
            |name: &str, json: &str| package(root, name, &[("mod.json", json), ("files/a", "1")]);
        let old = archive(
            "old.zip",
            "{ \"id\": \"old\", \"name\": \"Old one\", \"game\": \"1.18\" }",
        );
        let new = archive("new.zip", "{ \"id\": \"new\", \"game\": \"2027 1.02\" }");
        let both = archive(
            "both.zip",
            "{ \"id\": \"both\", \"game\": [\"1.18\", \"2027\"] }",
        );
        let any = archive("any.zip", "{ \"id\": \"any\" }");
        assert_eq!(
            install(&old, &EDITIONS[2], &game, None).unwrap_err(),
            "Old one isn't made for Geo-Political Simulator 2027 Edition, so the loader would skip it."
        );
        assert!(!game.join("gps5_mods/old").exists());
        install(&new, &EDITIONS[1], &game, None).unwrap_err();
        assert_eq!(install(&new, &EDITIONS[2], &game, None).unwrap(), ["New"]);
        assert_eq!(install(&both, &EDITIONS[2], &game, None).unwrap(), ["Both"]);
        // Mods that name no edition were made before there was a second one.
        install(&any, &EDITIONS[2], &game, None).unwrap_err();
        assert_eq!(install(&any, &EDITIONS[0], &game, None).unwrap(), ["Any"]);
    }

    #[test]
    fn reads_the_parts_of_one_edition() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        write(root, "a/mod.json", "{ \"game\": [\"1.18\", \"2027\"] }");
        write(root, "a/tables/xim.patch", "");
        write(root, "a/files/vid/intro.avi", "");
        write(root, "a/editions/2027/plugins/a.dll", "");
        write(root, "a/editions/2027/files/vid/intro.mp4", "");
        write(root, "b/mod.json", "{ \"game\": \"2027 1.02\" }");
        write(root, "b/files/vid/Intro.mp4", "");
        let read = |edition: &Edition| {
            let mods = read_mods(root, edition).unwrap();
            let shown = |found: &Mod| (found.parts.clone(), found.problem.clone());
            (shown(&mods[0]), shown(&mods[1]).1, mods[1].replaces.len())
        };
        let ((parts, problem), other, replaced) = read(&EDITIONS[0]);
        assert_eq!((parts, problem), (vec!["Game data", "Game files"], None));
        assert_eq!(
            other.unwrap(),
            "It isn't made for Geo-Political Simulator 5."
        );
        assert_eq!(replaced, 0);
        let ((parts, problem), other, replaced) = read(&EDITIONS[2]);
        assert_eq!((parts, problem), (vec!["Code", "Game files"], None));
        assert_eq!((other, replaced), (None, 1));
    }

    #[test]
    fn matches_versions_like_the_loader() {
        let fit = |wanted: &[&str], installed: Option<&str>| {
            let wanted: Vec<_> = wanted.iter().map(|name| name.to_string()).collect();
            fit(&GPS5_2027, &wanted, installed)
        };
        let is = Some("2027 1.02");
        assert!(fit(&["2027 1.02"], is) == Fit::Yes && fit(&["2027"], is) == Fit::Yes);
        assert!(fit(&["2027"], None) == Fit::Yes);
        assert!(fit(&["2027 1.01"], is) == Fit::OtherVersion);
        assert!(fit(&["1.18", "2027 1.01"], None) == Fit::OtherVersion);
        assert!(fit(&[], is) == Fit::No && fit(&["1.18", "2026", "5"], is) == Fit::No);
    }

    #[test]
    fn tells_the_editions_apart_by_their_tables() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        assert!(check_edition(&GPS5, root).is_err());
        // The 2026 Edition has the tables of the year before too.
        fs::create_dir(root.join("dat_10")).unwrap();
        fs::create_dir(root.join("dat_11")).unwrap();
        check_edition(&GPS5_2026, root).unwrap();
        assert!(check_edition(&GPS5, root).is_err() && check_edition(&GPS5_2027, root).is_err());
    }

    #[test]
    fn looks_into_an_archive_for_what_its_mods_need() {
        let folder = tempfile::tempdir().unwrap();
        let mods = folder.path().join("gps5_mods");
        write(
            &mods,
            "old/mod.json",
            r#"{ "id": "old", "version": "1.0" }"#,
        );
        write(
            &mods,
            "off/mod.json",
            r#"{ "id": "off", "name": "Off mod" }"#,
        );
        write(&mods, "load_order.txt", "#off\n");
        let look = |name: &str, files: &[(&str, &str)]| {
            let archive = package(folder.path(), name, files);
            inspect(&archive, &EDITIONS[0], &mods).unwrap()
        };
        let needs = r#"{ "id": "a", "name": "Mod A", "dependencies":
            { "b": "1.0", "far_away": "", "off": "", "old": "2.0" } }"#;
        let found = look(
            "two.zip",
            &[
                ("gps5_mods/a/mod.json", needs),
                ("gps5_mods/b/mod.json", r#"{ "id": "b", "version": "1.2" }"#),
            ],
        );
        assert_eq!(found.names, ["Mod A", "B"]);
        let found: Vec<_> = found
            .needs
            .iter()
            .map(|need| (need.name.as_str(), need.state))
            .collect();
        assert_eq!(
            found,
            [
                ("Far away", Standing::Missing),
                ("Off mod", Standing::Off),
                ("Old", Standing::Old)
            ]
        );
        let found = look("lone.zip", &[("mod.json", "{}"), ("plugins/a.dll", "")]);
        assert!(!found.has_loader && found.needs.is_empty());
        assert_eq!(found.names, ["Lone"]);
        assert!(look("loader.zip", &[("avicap32.dll", "MZ")]).has_loader);
    }
}
