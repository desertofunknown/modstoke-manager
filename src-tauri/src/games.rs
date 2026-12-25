//! The games the Manager has a workspace for: where each is installed, what Steam knows about it and its artwork.
//!
//! No game's art ships with the Manager. Covers, heroes and logos come from the copy Steam keeps for the player's own
//! library, and the webview loads them from gameart://<game>/<file>.
use crate::installation_profiles::{self, InspectedTarget};
use crate::{game_store, gps5, modstoke_home, native_inventory, rounds, safe_fs, server, steam};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use tauri::Manager;

const LOCATIONS_FILE: &str = "game-locations.json";
const MAX_LOCATIONS: usize = 64 * 1024;

pub(crate) struct Game {
    pub id: &'static str,
    pub name: &'static str,
    pub app_id: &'static str,
    pub exe: &'static str,
}

impl Game {
    /// Geo-Political Simulator 5 or one of its yearly editions, which gps5.rs looks after.
    pub fn is_gps5(&self) -> bool {
        self.exe == GPS5.exe
    }
}

const SONS: Game = Game {
    id: "sons",
    name: "Sons of the Forest",
    app_id: steam::SOTF_APP_ID,
    exe: "SonsOfTheForest.exe",
};
pub(crate) const ROUNDS: Game = Game {
    id: "rounds",
    name: "ROUNDS",
    app_id: "1557740",
    exe: "ROUNDS.exe",
};
pub(crate) const GPS5: Game = Game {
    id: "gps5",
    name: "Geo-Political Simulator 5",
    app_id: "3107770",
    exe: "_start.exe",
};
pub(crate) const GPS5_2026: Game = Game {
    id: "gps5-2026",
    name: "Geo-Political Simulator 2026 Edition",
    app_id: "4021780",
    exe: GPS5.exe,
};
pub(crate) const GPS5_2027: Game = Game {
    id: "gps5-2027",
    name: "Geo-Political Simulator 2027 Edition",
    app_id: "5218850",
    exe: GPS5.exe,
};
const GAMES: [&Game; 5] = [&SONS, &ROUNDS, &GPS5, &GPS5_2026, &GPS5_2027];

pub(crate) fn find(id: &str) -> Option<&'static Game> {
    GAMES.into_iter().find(|game| game.id == id)
}

// What the Manager shows, and the names Steam has used for it. Newer clients keep each file in a folder of its own.
const ART: [(&str, &[&str], &str); 4] = [
    (
        "cover.jpg",
        &["library_600x900.jpg", "library_capsule.jpg"],
        "image/jpeg",
    ),
    ("hero.jpg", &["library_hero.jpg"], "image/jpeg"),
    (
        "header.jpg",
        &["library_header.jpg", "header.jpg"],
        "image/jpeg",
    ),
    ("logo.png", &["logo.png"], "image/png"),
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameState {
    id: &'static str,
    executable: Option<String>,
    folder: Option<String>,
    /// Steam installed this copy. One from elsewhere starts by its executable.
    from_steam: bool,
    size: Option<u64>,
    last_played: Option<u64>,
    update_waiting: bool,
    /// How much of a game that isn't there yet Steam has downloaded, in percent.
    downloading: Option<u8>,
    /// It isn't on this PC, and the player's Steam library has it.
    in_library: bool,
    running: bool,
    /// What the game's version is called, when the Manager or the installed loader knows it.
    version: Option<String>,
    /// The loader's version, or empty when it is installed but doesn't say.
    loader: Option<String>,
    mods: Option<ModCount>,
    /// The mods' own folder outside the game, once they were moved there.
    home: Option<String>,
    art: Vec<&'static str>,
    art_revision: String,
    problem: Option<String>,
}

#[derive(Serialize)]
pub struct ModCount {
    pub on: usize,
    pub total: usize,
}

/// What a game's own module knows about its mods.
#[derive(Default)]
pub(crate) struct Setup {
    pub version: Option<String>,
    pub loader: Option<String>,
    pub mods: Option<ModCount>,
    pub home: Option<PathBuf>,
}

/// A copy of a game on this PC.
pub(crate) struct Location {
    pub executable: PathBuf,
    pub folder: PathBuf,
    pub from_steam: bool,
}

fn config_folder(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map_err(|error| format!("Could not find the Manager's settings folder: {error}"))
}

fn read_locations(folder: &Path) -> Result<BTreeMap<String, PathBuf>, String> {
    if !folder.is_dir() {
        return Ok(BTreeMap::new());
    }
    match safe_fs::read_bounded(folder, Path::new(LOCATIONS_FILE), MAX_LOCATIONS)? {
        Some(bytes) => serde_json::from_slice(&bytes)
            .map_err(|error| format!("{LOCATIONS_FILE} could not be read: {error}")),
        None => Ok(BTreeMap::new()),
    }
}

/// The copy the player chose for `game`, or the one Steam installed.
pub(crate) fn locate(app: &tauri::AppHandle, game: &Game) -> Result<Option<Location>, String> {
    let from_steam = steam::installed(game.app_id, game.exe).map(|copy| copy.executable);
    let chosen = read_locations(&config_folder(app)?)?
        .remove(game.id)
        .filter(|executable| executable.is_file());
    let Some(executable) = chosen.or_else(|| from_steam.clone()) else {
        return Ok(None);
    };
    let folder = executable
        .parent()
        .ok_or("The game's executable has no folder.")?
        .to_owned();
    Ok(Some(Location {
        from_steam: from_steam.is_some_and(|steam| {
            installation_profiles::path_key(&steam.to_string_lossy())
                == installation_profiles::path_key(&executable.to_string_lossy())
        }),
        executable,
        folder,
    }))
}

pub(crate) fn require(app: &tauri::AppHandle, game: &Game) -> Result<Location, String> {
    locate(app, game)?.ok_or_else(|| format!("{} isn't installed.", game.name))
}

pub(crate) fn require_closed(game: &Game, location: &Location) -> Result<(), String> {
    match server::process::running(&location.executable)? {
        true => Err(format!("Close {} first.", game.name)),
        false => Ok(()),
    }
}

/// Comes before every change to a game's mods and before its start: nothing may be half installed then.
pub(crate) fn prepare(game: &Game, location: &Location) -> Result<(), String> {
    require_closed(game, location)?;
    game_store::undo_unfinished(game, &location.folder)
}

/// Starts a copy from its own folder, or through Steam when Steam installed it.
pub(crate) fn start(game: &Game, location: &Location, arguments: &[&str]) -> Result<(), String> {
    if location.from_steam {
        return steam::launch(game.app_id, arguments);
    }
    std::process::Command::new(&location.executable)
        .args(arguments)
        .current_dir(&location.folder)
        .spawn()
        .map(drop)
        .map_err(|error| format!("{} could not be started: {error}", game.name))
}

fn sons_setup(installation: &InspectedTarget) -> Result<Setup, String> {
    let Some(root) = installation.root.as_deref() else {
        return Ok(Setup::default());
    };
    let manifest = Path::new("BepInEx/plugins/OpenACAILoader/openacai-loader.manifest.json");
    let loader = safe_fs::read_bounded(Path::new(root), manifest, 8 << 20)?
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .map(|manifest| manifest["version"].as_str().unwrap_or_default().to_owned());
    let packages = native_inventory::read_inventory(root)?.packages;
    Ok(Setup {
        version: None,
        loader,
        mods: Some(ModCount {
            on: packages
                .iter()
                .filter(|package| package.state != "disabled")
                .count(),
            total: packages.len(),
        }),
        home: installation.home.as_deref().map(PathBuf::from),
    })
}

fn art_folder(app_id: &str) -> Option<PathBuf> {
    let folder = steam::folder()?
        .join("appcache")
        .join("librarycache")
        .join(app_id);
    folder.is_dir().then_some(folder)
}

fn find_art(folder: &Path, names: &[&str]) -> Option<PathBuf> {
    let direct = names
        .iter()
        .map(|name| folder.join(name))
        .find(|path| path.is_file());
    direct.or_else(|| {
        fs::read_dir(folder)
            .ok()?
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .find_map(|entry| {
                names
                    .iter()
                    .map(|name| entry.path().join(name))
                    .find(|path| path.is_file())
            })
    })
}

/// The artwork Steam has for a game, and a revision that changes when Steam replaces any of it.
fn read_art(app_id: &str) -> (Vec<&'static str>, String) {
    let Some(folder) = art_folder(app_id) else {
        return Default::default();
    };
    let mut newest = 0;
    let mut files = Vec::new();
    for (file, names, _) in ART {
        let Some(path) = find_art(&folder, names) else {
            continue;
        };
        let modified = fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .ok();
        let seconds = modified
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |age| age.as_secs());
        newest = newest.max(seconds);
        files.push(file);
    }
    (files, format!("{newest:x}"))
}

/// Serves Steam's artwork at gameart://<game>/<file>.
pub fn serve_art<R: tauri::Runtime>(
    _context: tauri::UriSchemeContext<'_, R>,
    request: tauri::http::Request<Vec<u8>>,
    responder: tauri::UriSchemeResponder,
) {
    let path = request
        .uri()
        .path()
        .trim_start_matches('/')
        .replace("%2F", "/");
    tauri::async_runtime::spawn_blocking(move || {
        let found = path.split_once('/').and_then(|(id, name)| {
            let game = find(id)?;
            let (_, names, kind) = ART.iter().find(|(file, ..)| *file == name)?;
            Some((
                fs::read(find_art(&art_folder(game.app_id)?, names)?).ok()?,
                *kind,
            ))
        });
        let response = match found {
            Some((bytes, kind)) => tauri::http::Response::builder()
                .header("Content-Type", kind)
                .header("Cache-Control", "max-age=86400")
                .body(bytes),
            None => tauri::http::Response::builder()
                .status(404)
                .body(Vec::new()),
        };
        responder.respond(response.unwrap_or_default());
    });
}

fn read_game(app: &tauri::AppHandle, game: &'static Game) -> GameState {
    let mut problem = None;
    let mut note = |error: String| {
        problem.get_or_insert(error);
    };
    // Sons of the Forest has its own list of installations, because a dedicated server is one too.
    let sons = (game.id == SONS.id)
        .then(|| installation_profiles::player_installation(app))
        .and_then(|found| found.map_err(&mut note).ok().flatten());
    let location = match &sons {
        Some(installation) => Some(PathBuf::from(&installation.target.executable)),
        None => locate(app, game)
            .map_err(&mut note)
            .ok()
            .flatten()
            .map(|location| location.executable),
    };
    let steam = steam::installed(game.app_id, game.exe);
    let setup = location.as_deref().and_then(|executable| {
        let folder = executable.parent()?;
        match (&sons, game.id) {
            (Some(installation), _) => sons_setup(installation),
            (None, "rounds") => rounds::setup(folder),
            _ if game.is_gps5() => gps5::setup(folder),
            _ => Ok(Setup::default()),
        }
        .map_err(&mut note)
        .ok()
    });
    let setup = setup.unwrap_or_default();
    let running = location.as_deref().is_some_and(|executable| {
        server::process::running(executable)
            .map_err(&mut note)
            .unwrap_or(false)
    });
    let (art, art_revision) = read_art(game.app_id);
    let same = |copy: &steam::Installed| {
        location.as_deref().is_some_and(|executable| {
            installation_profiles::path_key(&copy.executable.to_string_lossy())
                == installation_profiles::path_key(&executable.to_string_lossy())
        })
    };
    let steam = steam.filter(same);
    let missing = location.is_none();
    GameState {
        id: game.id,
        folder: location
            .as_deref()
            .and_then(Path::parent)
            .map(|folder| folder.display().to_string()),
        executable: location.map(|executable| executable.display().to_string()),
        from_steam: steam.is_some(),
        size: steam.as_ref().and_then(|copy| copy.size),
        last_played: steam.as_ref().and_then(|copy| copy.last_played),
        update_waiting: steam.is_some_and(|copy| copy.update_waiting),
        downloading: missing.then(|| steam::downloading(game.app_id)).flatten(),
        in_library: missing && steam::owns(game.app_id),
        running,
        version: setup.version,
        loader: setup.loader,
        mods: setup.mods,
        home: setup.home.map(|home| home.display().to_string()),
        art,
        art_revision,
        problem,
    }
}

#[tauri::command(async)]
pub fn read_games(app: tauri::AppHandle) -> Vec<GameState> {
    GAMES
        .into_iter()
        .map(|game| read_game(&app, game))
        .collect()
}

/// The ids of the games that are running, which the Manager asks for every few seconds.
#[tauri::command(async)]
pub fn read_running_games(executables: BTreeMap<String, PathBuf>) -> Result<Vec<String>, String> {
    let mut running = Vec::new();
    for (id, executable) in executables {
        if server::process::running(&executable)? {
            running.push(id);
        }
    }
    Ok(running)
}

/// Uses the copy of a game at `executable`, or the one Steam installed when it is null.
#[tauri::command(async)]
pub fn set_game_location(
    app: tauri::AppHandle,
    id: String,
    executable: Option<PathBuf>,
) -> Result<(), String> {
    let game = find(&id)
        .filter(|game| game.id != SONS.id)
        .ok_or("This game's folder is chosen in its own workspace.")?;
    let folder = config_folder(&app)?;
    let mut locations = read_locations(&folder)?;
    match executable {
        Some(executable) => {
            let named = executable
                .file_name()
                .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case(game.exe));
            if !named || !executable.is_file() {
                return Err(format!(
                    "Choose {} in the folder of {}.",
                    game.exe, game.name
                ));
            }
            if game.is_gps5() {
                gps5::check_edition(game, executable.parent().unwrap_or(&executable))?;
            }
            locations.insert(id, executable);
        }
        None => {
            locations.remove(&id);
        }
    }
    let bytes = serde_json::to_vec_pretty(&locations).map_err(|error| error.to_string())?;
    fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    safe_fs::replace_durable(&folder, LOCATIONS_FILE, &bytes)
}

/// Lets Steam install a game, which asks the player where to first.
#[tauri::command(async)]
pub fn install_game(id: String) -> Result<(), String> {
    steam::install(
        find(&id)
            .ok_or("The Manager doesn't know this game.")?
            .app_id,
    )
}

/// Where a game's mods are: their own folder outside the game, or the game's.
pub(crate) fn mods_root(folder: &Path) -> PathBuf {
    modstoke_home::find(folder).unwrap_or_else(|| folder.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_artwork_in_either_layout_steam_uses() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        assert_eq!(find_art(root, &["library_hero.jpg"]), None);
        let nested = root.join("b2a2c884").join("library_hero.jpg");
        fs::create_dir(nested.parent().unwrap()).unwrap();
        fs::write(&nested, b"new").unwrap();
        assert_eq!(find_art(root, &["library_hero.jpg"]), Some(nested));
        let direct = root.join("header.jpg");
        fs::write(&direct, b"old").unwrap();
        assert_eq!(
            find_art(root, &["library_header.jpg", "header.jpg"]),
            Some(direct)
        );
    }
}
