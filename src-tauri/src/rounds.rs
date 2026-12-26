//! ROUNDS, a Mono game whose mods are BepInEx 5 plugins. They sit in the game folder, or in a Modstoke home once
//! modstoke-run has moved BepInEx there. A disabled plugin is its DLL renamed to <name>.dll.disabled.
use crate::game_store::{self, Copy};
use crate::games::{self, ModCount, Setup, ROUNDS};
use crate::{manager_update, modstoke_home, safe_fs, server};
use std::fs;
use std::path::{Path, PathBuf};

pub(crate) const DISABLED: &str = ".disabled";
// Plugins in deeper folders than this are a mod's own files, not something to turn on or off.
const MAX_DEPTH: usize = 3;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rounds {
    game: String,
    home: Option<String>,
    suggested_home: Option<String>,
    plugins: String,
    bepinex: bool,
    mods: Vec<Plugin>,
    /// The runner that moves BepInEx out of the game folder is beside the Manager.
    can_move: bool,
    running: bool,
}

#[derive(serde::Serialize)]
pub struct Plugin {
    /// The DLL's path in the plugins folder, without the suffix a disabled one has.
    file: String,
    /// The id and name the mod gives itself, when its DLL is a BepInEx plugin.
    id: Option<String>,
    name: Option<String>,
    version: Option<String>,
    enabled: bool,
}

fn plugins(root: &Path) -> PathBuf {
    root.join("BepInEx").join("plugins")
}

fn list(folder: &Path, prefix: &Path, depth: usize, found: &mut Vec<Plugin>) -> Result<(), String> {
    for entry in fs::read_dir(folder).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let metadata = fs::symlink_metadata(entry.path()).map_err(|error| error.to_string())?;
        let file = prefix.join(entry.file_name());
        if safe_fs::is_linked(&metadata) {
            continue;
        }
        if metadata.is_dir() {
            if depth < MAX_DEPTH {
                list(&entry.path(), &file, depth + 1, found)?;
            }
            continue;
        }
        let name = file.to_string_lossy();
        let enabled = !name.to_lowercase().ends_with(DISABLED);
        let file = if enabled {
            &name
        } else {
            &name[..name.len() - DISABLED.len()]
        };
        if !file.to_lowercase().ends_with(".dll") {
            continue;
        }
        let (id, name, version) = match fs::read(entry.path())
            .ok()
            .and_then(|bytes| identity(&bytes))
        {
            Some([id, name, version]) => (Some(id), Some(name), Some(version)),
            None => (
                None,
                None,
                manager_update::file_version(&entry.path())
                    .map(|[major, minor, patch]| format!("{major}.{minor}.{patch}")),
            ),
        };
        found.push(Plugin {
            file: file.to_owned(),
            id,
            name,
            version,
            enabled,
        });
    }
    Ok(())
}

fn has_bepinex(root: &Path) -> bool {
    root.join("BepInEx")
        .join("core")
        .join("BepInEx.dll")
        .is_file()
}

fn read_plugins(plugins: &Path) -> Result<Vec<Plugin>, String> {
    let mut mods = Vec::new();
    if plugins.is_dir() {
        list(plugins, Path::new(""), 1, &mut mods)?;
    }
    mods.sort_by_key(|plugin| plugin.file.to_lowercase());
    Ok(mods)
}

/// The id, name and version a plugin's BepInPlugin attribute gives it. They are three texts in a row, each after its
/// length, between the attribute's fixed first and last bytes.
pub(crate) fn identity(assembly: &[u8]) -> Option<[String; 3]> {
    let text = |at: &mut usize| {
        let length = usize::from(*assembly.get(*at)?);
        let bytes = assembly
            .get(*at + 1..*at + 1 + length)
            .filter(|_| (1..128).contains(&length))?;
        *at += 1 + length;
        let text = std::str::from_utf8(bytes).ok()?;
        (!text.chars().any(char::is_control)).then(|| text.to_owned())
    };
    let starts = assembly
        .windows(2)
        .enumerate()
        .filter(|(_, bytes)| *bytes == [1, 0]);
    starts.into_iter().find_map(|(start, _)| {
        let mut at = start + 2;
        let found = [text(&mut at)?, text(&mut at)?, text(&mut at)?];
        let is_version =
            found[2].starts_with(|first: char| first.is_ascii_digit()) && found[2].contains('.');
        (is_version && assembly.get(at..at + 2) == Some(&[0, 0])).then_some(found)
    })
}

pub(crate) fn copies(plugins: &Path) -> Result<Vec<Copy>, String> {
    let copies = read_plugins(plugins)?.into_iter().filter_map(|plugin| {
        let path = match plugin.enabled {
            true => PathBuf::from(&plugin.file),
            false => PathBuf::from(format!("{}{DISABLED}", plugin.file)),
        };
        let [id, name, version] = identity(&fs::read(plugins.join(&path)).ok()?)?;
        Some(Copy {
            id,
            name,
            path,
            version: Some(version),
            enabled: plugin.enabled,
        })
    });
    Ok(copies.collect())
}

pub(crate) fn bepinex_version(root: &Path) -> Option<String> {
    let core = root.join("BepInEx").join("core").join("BepInEx.dll");
    let version = manager_update::file_version(&core)
        .map(|[major, minor, patch]| format!("{major}.{minor}.{patch}"));
    core.is_file().then(|| version.unwrap_or_default())
}

pub(crate) fn setup(folder: &Path) -> Result<Setup, String> {
    let home = modstoke_home::find(folder);
    let root = home.as_deref().unwrap_or(folder);
    if !has_bepinex(root) {
        return Ok(Setup::default());
    }
    let mods = read_plugins(&plugins(root))?;
    Ok(Setup {
        version: None,
        loader: bepinex_version(root),
        mods: Some(ModCount {
            on: mods.iter().filter(|plugin| plugin.enabled).count(),
            total: mods.len(),
        }),
        home,
    })
}

fn read(game: &Path, running: bool) -> Result<Rounds, String> {
    let home = modstoke_home::find(game);
    let root = home.as_deref().unwrap_or(game);
    let plugins = plugins(root);
    Ok(Rounds {
        game: game.display().to_string(),
        bepinex: has_bepinex(root),
        plugins: plugins.display().to_string(),
        home: home.map(|home| home.display().to_string()),
        suggested_home: modstoke_home::free_home(HOME_NAME).map(|home| home.display().to_string()),
        mods: read_plugins(&plugins)?,
        can_move: modstoke_home::has_host(),
        running,
    })
}

#[tauri::command(async)]
pub fn read_rounds(app: tauri::AppHandle) -> Result<Option<Rounds>, String> {
    let Some(location) = games::locate(&app, &ROUNDS)? else {
        return Ok(None);
    };
    read(
        &location.folder,
        server::process::running(&location.executable)?,
    )
    .map(Some)
}

/// The plugins folder of the closed game, before a change to it.
fn closed_plugins(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let location = games::require(app, &ROUNDS)?;
    games::prepare(&ROUNDS, &location)?;
    Ok(plugins(&games::mods_root(&location.folder)))
}

fn set_enabled(plugins: &Path, file: &str, enabled: bool) -> Result<(), String> {
    let on = PathBuf::from(file);
    let off = PathBuf::from(format!("{file}{DISABLED}"));
    let (from, to) = if enabled { (&off, &on) } else { (&on, &off) };
    if !safe_fs::validate_target(plugins, from)? {
        return Err(format!("{file} isn't in the plugins folder any more."));
    }
    if safe_fs::validate_target(plugins, to)? {
        return Err(format!(
            "{} is already in the plugins folder.",
            to.display()
        ));
    }
    fs::rename(plugins.join(from), plugins.join(to))
        .map_err(|error| format!("{file} could not be renamed: {error}"))
}

/// Turns the plugins at these paths on or off. All of them, or none when one can't be renamed.
pub(crate) fn arrange(plugins: &Path, order: &[(PathBuf, bool)]) -> Result<(), String> {
    let mut done: Vec<(String, bool)> = Vec::new();
    for (path, enabled) in order {
        let path = path.to_string_lossy();
        let was_enabled = !path.to_lowercase().ends_with(DISABLED);
        if was_enabled == *enabled {
            continue;
        }
        let file = match was_enabled {
            true => &path[..],
            false => &path[..path.len() - DISABLED.len()],
        };
        if let Err(error) = set_enabled(plugins, file, *enabled) {
            for (file, enabled) in done.iter().rev() {
                let _ = set_enabled(plugins, file, !enabled);
            }
            return Err(error);
        }
        done.push((file.to_owned(), *enabled));
    }
    Ok(())
}

#[tauri::command(async)]
pub fn set_rounds_mod(app: tauri::AppHandle, file: String, enabled: bool) -> Result<(), String> {
    set_enabled(&closed_plugins(&app)?, &file, enabled)
}

/// Moves a mod's DLL to the Recycle Bin, or its whole folder when the store made that for it.
#[tauri::command(async)]
pub fn remove_rounds_mod(app: tauri::AppHandle, file: String) -> Result<(), String> {
    let plugins = closed_plugins(&app)?;
    let folder = file
        .split(['/', '\\'])
        .next()
        .filter(|folder| folder.len() < file.len());
    if let (Some(folder), Some(root)) = (folder, plugins.ancestors().nth(2)) {
        if game_store::installed_folder(&ROUNDS, root, folder) {
            return crate::system::recycle(&plugins.join(folder));
        }
    }
    let off = format!("{file}{DISABLED}");
    for name in [file.as_str(), off.as_str()] {
        if safe_fs::validate_target(&plugins, Path::new(name))? {
            return crate::system::recycle(&plugins.join(name));
        }
    }
    Err(format!("{file} isn't in the plugins folder any more."))
}

/// Copies a mod's DLL into the plugins folder, over an older copy of it, or over one with the same name.
pub(crate) fn add(plugins: &Path, source: &Path) -> Result<(), String> {
    let name = source.file_name().ok_or("Choose a mod's DLL file.")?;
    let is_dll = source
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("dll"));
    if !is_dll || !source.is_file() {
        return Err("Choose a mod's DLL file.".into());
    }
    fs::create_dir_all(plugins).map_err(|error| error.to_string())?;
    // An update of a disabled mod stays disabled.
    let disabled = PathBuf::from(format!("{}{DISABLED}", name.to_string_lossy()));
    let added = fs::read(source).ok().and_then(|bytes| identity(&bytes));
    let older = copies(plugins)?
        .into_iter()
        .find(|copy| added.as_ref().is_some_and(|[id, ..]| *id == copy.id));
    let target = match older {
        Some(copy) => copy.path,
        None if safe_fs::validate_target(plugins, &disabled)? => disabled,
        None => PathBuf::from(name),
    };
    safe_fs::validate_target(plugins, &target)?;
    // Copied beside the old file first, so a copy that fails leaves the old mod working.
    let staged = plugins.join(format!("{}.new", name.to_string_lossy()));
    fs::copy(source, &staged)
        .and_then(|_| fs::rename(&staged, plugins.join(&target)))
        .map_err(|error| {
            let _ = fs::remove_file(&staged);
            format!("The mod could not be copied: {error}")
        })?;
    match (target.iter().next(), plugins.ancestors().nth(2)) {
        (Some(folder), Some(root)) => game_store::forget(&ROUNDS, root, &[plugins.join(folder)]),
        _ => Ok(()),
    }
}

#[tauri::command(async)]
pub fn add_rounds_mod(app: tauri::AppHandle, source: String) -> Result<(), String> {
    add(&closed_plugins(&app)?, Path::new(&source))
}

const HOME_NAME: &str = "ROUNDS";

/// Moves BepInEx and its mods out of the game folder into a Modstoke home, or back.
#[tauri::command(async)]
pub fn move_rounds_mods(app: tauri::AppHandle, into_game: bool) -> Result<(), String> {
    let location = games::require(&app, &ROUNDS)?;
    games::prepare(&ROUNDS, &location)?;
    modstoke_home::move_mods(&location.folder, HOME_NAME, into_game)
}

#[tauri::command(async)]
pub fn launch_rounds(app: tauri::AppHandle, mods: bool) -> Result<(), String> {
    let location = games::require(&app, &ROUNDS)?;
    if server::process::running(&location.executable)? {
        return Err("ROUNDS is already running.".into());
    }
    games::prepare(&ROUNDS, &location)?;
    match (modstoke_home::find(&location.folder), mods) {
        (Some(home), true) => modstoke_home::start_from_home(&home, &[]),
        // BepInEx's own loader, UnityDoorstop, reads this switch.
        (None, false) => games::start(&ROUNDS, &location, &["--doorstop-enabled", "false"]),
        _ => games::start(&ROUNDS, &location, &[]),
    }
}
