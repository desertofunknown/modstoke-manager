//! A Modstoke home: the folder Modstoke runs from once modstoke-run has moved it out of the game folder, which then
//! stays as Steam installed it. The home's modstoke-home.txt names the game folder. Modstoke's own folders (Modstoke,
//! BepInEx, dotnet, RedLoader's Mods and Libs) sit in the home as they sat in the game folder; the Native Host and
//! its boot config sit in boot\, and the package's loose files in from-game-folder\.
//!
//! For an installation that was moved, the Manager's installation root is the home, so mods, profiles, the console
//! and Loader updates all work there; the game folder is only for starting the game.
use crate::safe_fs;
use std::fs;
use std::path::{Component, Path, PathBuf};

pub(crate) const RECORD: &str = "modstoke-home.txt";
pub(crate) const RUNNER: &str = "modstoke-run.exe";
const BOOT: &str = "boot";
const FROM_GAME: &str = "from-game-folder";
const CONFIG: &str = "doorstop_config.ini";
// What the Loader package puts in the game folder's root for Windows to load, which a home keeps in boot\.
const BOOT_FILES: [&str; 3] = ["winhttp.dll", ".doorstop_version", CONFIG];
// Top-level folders a home keeps under the same name as the game folder did.
const SAME_PLACE: [&str; 9] = [
    "Modstoke",
    "OpenACAI",
    "BepInEx",
    "dotnet",
    "Mods",
    "Libs",
    "UserData",
    "_Redloader",
    "Scripts",
];
// doorstop_config.ini paths relative to the file's own folder, one level down in a home.
const CONFIG_PATHS: [&str; 6] = [
    "target_assembly",
    "coreclr_path",
    "corlib_dir",
    "hostfxr_path",
    "runtime_config_path",
    "boot_config_override",
];
const MAX_RECORD_BYTES: usize = 1 << 20;

/// The game a home was moved from.
pub(crate) struct Record {
    pub game_dir: PathBuf,
    pub exe: String,
}

pub(crate) fn read_record(home: &Path) -> Option<Record> {
    let bytes = safe_fs::read_bounded(home, Path::new(RECORD), MAX_RECORD_BYTES).ok()??;
    let text = String::from_utf8(bytes).ok()?;
    let (mut game_dir, mut exe) = (None, None);
    for line in text.lines() {
        match line.split_once('\t') {
            Some(("game", dir)) => game_dir = Some(PathBuf::from(dir)),
            Some(("exe", name)) => exe = Some(name.to_owned()),
            _ => {}
        }
    }
    let exe = exe.filter(|name| {
        [
            "SonsOfTheForest.exe",
            "SonsOfTheForestDS.exe",
            "ROUNDS.exe",
            "_start.exe",
        ]
        .iter()
        .any(|known| name.eq_ignore_ascii_case(known))
    })?;
    Some(Record {
        game_dir: game_dir?,
        exe,
    })
}

fn key(path: &Path) -> String {
    let resolved = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    safe_fs::strip_verbatim_prefix(&resolved.to_string_lossy())
        .trim_end_matches('\\')
        .to_lowercase()
}

/// Where homes go unless the player picks another place: %LOCALAPPDATA%\Modstoke.
pub(crate) fn homes_folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Modstoke"))
}

fn holds_modstoke(home: &Path) -> bool {
    ["Modstoke", "OpenACAI"]
        .iter()
        .any(|name| home.join(name).join("Runtime").is_dir())
}

/// The home this game folder was moved into, if any.
pub(crate) fn find(game_root: &Path) -> Option<PathBuf> {
    let wanted = key(game_root);
    let mut found = None;
    for entry in fs::read_dir(homes_folder()?).ok()?.flatten() {
        let home = entry.path();
        let plain_folder = fs::symlink_metadata(&home)
            .is_ok_and(|metadata| metadata.is_dir() && !safe_fs::is_linked(&metadata));
        if !plain_folder {
            continue;
        }
        let Some(record) = read_record(&home) else {
            continue;
        };
        if key(&record.game_dir) != wanted {
            continue;
        }
        // A move that was undone leaves no record; one stopped part-way still counts, so the Manager can finish
        // putting it back.
        if holds_modstoke(&home) {
            return Some(home);
        }
        found.get_or_insert(home);
    }
    found
}

/// The game folder and record of `root` when it is a home whose game is still there.
pub(crate) fn game_of(root: &Path) -> Option<Record> {
    let record = read_record(root)?;
    safe_fs::validate_target(&record.game_dir, Path::new(&record.exe))
        .ok()?
        .then_some(record)
}

pub(crate) fn is_home(root: &Path) -> bool {
    game_of(root).is_some()
}

/// Whether `root` is a game folder with `exe`, or a home moved from one.
pub(crate) fn has_game(root: &Path, exe: &str) -> Result<bool, String> {
    if safe_fs::validate_target(root, Path::new(exe))? {
        return Ok(true);
    }
    Ok(game_of(root).is_some_and(|record| record.exe.eq_ignore_ascii_case(exe)))
}

/// Where a file of the Loader package, named as it sits in a game folder, sits in a home.
pub(crate) fn package_path(relative: &Path) -> PathBuf {
    let Some(Component::Normal(first)) = relative.components().next() else {
        return relative.to_owned();
    };
    let first = first.to_string_lossy();
    let single = relative.components().count() == 1;
    if single
        && BOOT_FILES
            .iter()
            .any(|name| first.eq_ignore_ascii_case(name))
    {
        return Path::new(BOOT).join(relative);
    }
    if SAME_PLACE
        .iter()
        .any(|name| first.eq_ignore_ascii_case(name))
    {
        return relative.to_owned();
    }
    Path::new(FROM_GAME).join(relative)
}

pub(crate) fn is_boot_config(relative: &Path) -> bool {
    relative.components().count() == 1
        && relative
            .as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case(CONFIG)
}

/// Points a doorstop_config.ini's relative paths one level up for a home's boot\, or back for a game folder.
/// Absolute paths and other keys stay as they are.
pub(crate) fn shift_config(text: &str, into_home: bool) -> String {
    // Only the path text changes, so a shift there and back gives the same bytes, line endings and spacing included.
    text.split_inclusive('\n')
        .map(|line| {
            let Some(equals) = line.find('=') else {
                return line.to_owned();
            };
            let key = line[..equals].trim();
            let rest = &line[equals + 1..];
            let start = equals + 1 + (rest.len() - rest.trim_start().len());
            let value = line[start..].trim_end();
            let relative =
                !value.is_empty() && !value.contains(':') && !Path::new(value).has_root();
            if !relative
                || !CONFIG_PATHS
                    .iter()
                    .any(|known| key.eq_ignore_ascii_case(known))
            {
                return line.to_owned();
            }
            if into_home {
                return format!("{}..\\{}", &line[..start], &line[start..]);
            }
            match value.starts_with("..\\") || value.starts_with("../") {
                true => format!("{}{}", &line[..start], &line[start + 3..]),
                false => line.to_owned(),
            }
        })
        .collect()
}

/// Lays a staged Loader package out the way a home holds it, before it is checked against the home and committed.
pub(crate) fn rebase_loader_staging(staging: &Path) -> Result<(), String> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(staging).map_err(|error| error.to_string())? {
        entries.push(entry.map_err(|error| error.to_string())?.file_name());
    }
    for name in entries {
        let relative = PathBuf::from(&name);
        let target = package_path(&relative);
        if target == relative {
            continue;
        }
        let destination = staging.join(&target);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        if is_boot_config(&relative) {
            let text = fs::read_to_string(staging.join(&relative))
                .map_err(|error| format!("The package's {CONFIG} could not be read: {error}"))?;
            fs::write(&destination, shift_config(&text, true))
                .map_err(|error| error.to_string())?;
            fs::remove_file(staging.join(&relative)).map_err(|error| error.to_string())?;
        } else {
            fs::rename(staging.join(&relative), &destination).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

/// The SHA-256 a Loader package file would have in the game folder, read from where `root` keeps it: the boot config
/// in a home is compared as the game folder's copy would read.
pub(crate) fn package_file_sha256(root: &Path, relative: &Path) -> Result<Option<String>, String> {
    if !is_home(root) {
        return safe_fs::target_hash(root, relative);
    }
    let placed = package_path(relative);
    if !is_boot_config(relative) {
        return safe_fs::target_hash(root, &placed);
    }
    let Some(bytes) = safe_fs::read_bounded(root, &placed, MAX_RECORD_BYTES)? else {
        return Ok(None);
    };
    let text = String::from_utf8(bytes).map_err(|_| format!("{CONFIG} is not UTF-8 text."))?;
    Ok(Some(crate::hashing::sha256_hex(
        shift_config(&text, false).as_bytes(),
    )))
}

#[cfg(feature = "app")]
pub(crate) use app::*;

#[cfg(feature = "app")]
mod app {
    use super::*;
    use crate::installation_profiles::{self, InspectedTarget, TargetKind};
    use serde_json::Value;
    use std::process::Command;
    use std::time::{Duration, Instant};
    use tauri::Manager;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    #[derive(serde::Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct HomeState {
        /// The home this installation runs from, once moved.
        home: Option<String>,
        /// Where a move would go.
        suggested_home: Option<String>,
        /// The game folder holds a Modstoke install.
        in_game_folder: bool,
        /// The installed Loader ships modstoke-run, so the move can be offered.
        runner_available: bool,
        /// modstoke-run's dry run of a move (not moved yet), or its status of the home (moved).
        report: Option<Value>,
        /// The Steam launch option that starts this home's Modstoke from Steam's Play button.
        launch_option: Option<String>,
    }

    fn require(executable: &str, installation_id: &str) -> Result<InspectedTarget, String> {
        installation_profiles::require_selected(
            executable,
            installation_id,
            None,
            "The installation is unavailable.",
            "The installation changed. Select its current executable again.",
        )
    }

    fn game_folder(selected: &InspectedTarget) -> Result<PathBuf, String> {
        selected
            .game_root
            .as_deref()
            .map(PathBuf::from)
            .ok_or_else(|| "The installation has no resolved folder.".into())
    }

    fn exe_name(selected: &InspectedTarget) -> &'static str {
        match selected.target.kind {
            TargetKind::Player => "SonsOfTheForest.exe",
            TargetKind::Server => "SonsOfTheForestDS.exe",
        }
    }

    fn suggested_home(selected: &InspectedTarget) -> Option<PathBuf> {
        free_home(match selected.target.kind {
            TargetKind::Player => "SonsOfTheForest",
            TargetKind::Server => "SonsOfTheForestDS",
        })
    }

    /// A home under %LOCALAPPDATA%\Modstoke named after the game, numbered when another game's move holds the name.
    pub(crate) fn free_home(stem: &str) -> Option<PathBuf> {
        let base = homes_folder()?;
        (1..100)
            .map(|number| match number {
                1 => base.join(stem),
                _ => base.join(format!("{stem} {number}")),
            })
            .find(|home| read_record(home).is_none())
    }

    /// The runner the installed Loader shipped, copied out of the game folder, which a move empties.
    fn staged_runner(app: &tauri::AppHandle, game: &Path) -> Result<Option<PathBuf>, String> {
        let Some(shipped) = ["Modstoke", "OpenACAI"]
            .iter()
            .map(|root| Path::new(root).join("Runtime").join(RUNNER))
            .find(|relative| safe_fs::validate_target(game, relative).unwrap_or(false))
        else {
            return Ok(None);
        };
        let folder = app
            .path()
            .app_local_data_dir()
            .map_err(|error| error.to_string())?
            .join("runner");
        fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        let copy = folder.join(RUNNER);
        let source = game.join(shipped);
        let current = safe_fs::hash_file(&source)?;
        if safe_fs::target_hash(&folder, Path::new(RUNNER))?.as_deref() != Some(current.as_str()) {
            fs::copy(&source, &copy)
                .map_err(|error| format!("modstoke-run could not be prepared: {error}"))?;
        }
        Ok(Some(copy))
    }

    /// Runs modstoke-run with --json and returns its report, error included.
    pub(crate) fn run_json(runner: &Path, args: &[&std::ffi::OsStr]) -> Result<Value, String> {
        let mut command = Command::new(runner);
        command.args(args).arg("--json");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let output = command
            .output()
            .map_err(|error| format!("modstoke-run could not be started: {error}"))?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let last = stdout
            .lines()
            .rev()
            .find(|line| line.trim_start().starts_with('{'));
        match last.map(serde_json::from_str::<Value>) {
            Some(Ok(report)) => Ok(report),
            _ => Err(format!(
                "modstoke-run gave no report. {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )),
        }
    }

    fn launch_option(home: &Path) -> String {
        format!("\"{}\" %command%", home.join(RUNNER).display())
    }

    fn state(app: &tauri::AppHandle, selected: &InspectedTarget) -> Result<HomeState, String> {
        if let Some(home) = selected.home.as_deref().map(PathBuf::from) {
            let runner = home.join(RUNNER);
            let report = if safe_fs::validate_target(&home, Path::new(RUNNER))? {
                Some(run_json(
                    &runner,
                    &["status".as_ref(), "--home".as_ref(), home.as_os_str()],
                )?)
            } else {
                None
            };
            return Ok(HomeState {
                launch_option: Some(launch_option(&home)),
                home: Some(home.display().to_string()),
                suggested_home: None,
                in_game_folder: false,
                runner_available: report.is_some(),
                report,
            });
        }
        let game = game_folder(selected)?;
        let suggested = suggested_home(selected);
        let runner = staged_runner(app, &game)?;
        let report = match (&runner, &suggested) {
            (Some(runner), Some(home)) => Some(run_json(
                runner,
                &[
                    "move-in".as_ref(),
                    game.as_os_str(),
                    "--home".as_ref(),
                    home.as_os_str(),
                    "--dry-run".as_ref(),
                ],
            )?),
            _ => None,
        };
        Ok(HomeState {
            home: None,
            suggested_home: suggested.map(|home| home.display().to_string()),
            in_game_folder: holds_modstoke(&game),
            runner_available: runner.is_some(),
            report,
            launch_option: None,
        })
    }

    #[tauri::command]
    pub async fn read_modstoke_home(
        app: tauri::AppHandle,
        executable: String,
        installation_id: String,
    ) -> Result<HomeState, String> {
        tauri::async_runtime::spawn_blocking(move || {
            let selected = require(&executable, &installation_id)?;
            state(&app, &selected)
        })
        .await
        .map_err(|error| error.to_string())?
    }

    fn require_closed(selected: &InspectedTarget) -> Result<(), String> {
        let running = crate::server::process::any_running(
            &[exe_name(selected)],
            "Sons of the Forest",
            "Modstoke can't be moved until the game's state is known.",
        )?;
        if running {
            return Err(match selected.target.kind {
                TargetKind::Player => "Close Sons of the Forest before moving Modstoke.",
                TargetKind::Server => "Stop the dedicated server before moving Modstoke.",
            }
            .into());
        }
        Ok(())
    }

    /// Moves Modstoke out of the game folder into a home. A move that stops part-way is put back at once.
    #[tauri::command]
    pub async fn move_modstoke_home(
        app: tauri::AppHandle,
        executable: String,
        installation_id: String,
    ) -> Result<Value, String> {
        tauri::async_runtime::spawn_blocking(move || {
            let selected = require(&executable, &installation_id)?;
            if selected.home.is_some() {
                return Err("Modstoke already runs from its own folder for this installation.".into());
            }
            require_closed(&selected)?;
            let game = game_folder(&selected)?;
            // No update lock here: its file would stay in the game folder, and the Manager is a single instance whose
            // page runs one operation at a time.
            crate::mod_update::require_no_pending_updates(&game)?;
            let home = suggested_home(&selected).ok_or("LOCALAPPDATA is not set, so there is nowhere to move Modstoke.")?;
            let runner = staged_runner(&app, &game)?.ok_or(
                "This Modstoke Loader can't move itself yet. Update it on the Loaders page first.",
            )?;
            let report = run_json(&runner, &["move-in".as_ref(), game.as_os_str(), "--home".as_ref(), home.as_os_str()])?;
            let moved = report.get("moved").and_then(Value::as_u64).unwrap_or(0);
            let error = report.get("error").and_then(Value::as_str).map(str::to_owned);
            match error {
                None => Ok(report),
                Some(error) if moved == 0 => Err(error),
                Some(error) => {
                    // Undo what moved, so the game folder is as it was.
                    let undo = run_json(&runner, &["move-out".as_ref(), "--home".as_ref(), home.as_os_str()]);
                    let undone = undo
                        .as_ref()
                        .is_ok_and(|undo| undo.get("error").is_some_and(Value::is_null));
                    Err(if undone {
                        format!("The move stopped, and everything that had moved went back:\n{error}")
                    } else {
                        format!(
                            "The move stopped part-way:\n{error}\nPut everything back with \"Move back into the game folder\"."
                        )
                    })
                }
            }
        })
        .await
        .map_err(|error| error.to_string())?
    }

    /// Puts everything the move carried back into the game folder.
    #[tauri::command]
    pub async fn move_modstoke_back(
        executable: String,
        installation_id: String,
    ) -> Result<Value, String> {
        tauri::async_runtime::spawn_blocking(move || {
            let selected = require(&executable, &installation_id)?;
            let home = selected
                .home
                .as_deref()
                .map(PathBuf::from)
                .ok_or("Modstoke already runs from the game folder for this installation.")?;
            require_closed(&selected)?;
            let _lock = crate::mod_update::acquire_update_lock(&home)?;
            crate::mod_update::require_no_pending_updates(&home)?;
            let runner = home.join(RUNNER);
            if !safe_fs::validate_target(&home, Path::new(RUNNER))? {
                return Err(format!(
                    "{} has no {RUNNER} to move Modstoke back with.",
                    home.display()
                ));
            }
            let report = run_json(
                &runner,
                &["move-out".as_ref(), "--home".as_ref(), home.as_os_str()],
            )?;
            match report.get("error").and_then(Value::as_str) {
                Some(error) => Err(error.to_owned()),
                None => Ok(report),
            }
        })
        .await
        .map_err(|error| error.to_string())?
    }

    /// Steam's running client, from the registry key Steam keeps for games.
    fn steam_running() -> bool {
        use winreg::{enums::HKEY_CURRENT_USER, RegKey};
        let Ok(key) =
            RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam\ActiveProcess")
        else {
            return false;
        };
        let pid: u32 = key.get_value("pid").unwrap_or(0);
        let user: u32 = key.get_value("ActiveUser").unwrap_or(0);
        pid != 0
            && user != 0
            && crate::loader_console::process(pid)
                .is_some_and(|(image, _)| image.to_lowercase().ends_with("\\steam.exe"))
    }

    // The game attaches to the Steam that runs and signs in; started without one it would quit.
    fn ensure_steam() -> Result<(), String> {
        if steam_running() {
            return Ok(());
        }
        Command::new(crate::steam::steam_executable()?)
            .arg("-silent")
            .spawn()
            .map_err(|_| "Steam could not be started. Open Steam and try again.")?;
        let deadline = Instant::now() + Duration::from_secs(90);
        while Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(500));
            if steam_running() {
                // Signed in; give the client a moment before a game asks it for the user.
                std::thread::sleep(Duration::from_secs(3));
                return Ok(());
            }
        }
        Err("Steam didn't finish starting. Open Steam, sign in, and start the game again.".into())
    }

    /// Starts a game moved into a home through the home's runner, with `arguments` for the game.
    pub(crate) fn start_from_home(home: &Path, arguments: &[&str]) -> Result<(), String> {
        let record = game_of(home).ok_or("The Modstoke home no longer names an installed game.")?;
        if !safe_fs::validate_target(home, Path::new(RUNNER))? {
            return Err(format!("{} has no {RUNNER}.", home.display()));
        }
        ensure_steam()?;
        let mut command = Command::new(home.join(RUNNER));
        command
            .arg(record.game_dir.join(&record.exe))
            .args(arguments)
            .current_dir(&record.game_dir);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        command
            .spawn()
            .map(drop)
            .map_err(|error| format!("The game could not be started: {error}"))
    }

    /// modstoke-run and the Native Host this Manager was built with, if any.
    const CARRIED: Option<(&[u8], &[u8])> = include!(concat!(env!("OUT_DIR"), "/runner.rs"));

    fn runner_beside() -> Option<PathBuf> {
        let beside = std::env::current_exe().ok()?.parent()?.to_owned();
        ["runner", "rounds"]
            .iter()
            .map(|name| beside.join(name).join(RUNNER))
            .find(|runner| runner.is_file())
    }

    pub(crate) fn has_runner() -> bool {
        CARRIED.is_some() || runner_beside().is_some()
    }

    /// Whether the runner comes with the Native Host too, which a home for BepInEx 5 needs.
    pub(crate) fn has_host() -> bool {
        CARRIED.is_some()
            || runner_beside()
                .is_some_and(|runner| runner.with_file_name(BOOT).join("winhttp.dll").is_file())
    }

    fn unpack(path: &Path, bytes: &[u8]) -> Result<(), String> {
        if fs::read(path).is_ok_and(|current| current == bytes) {
            return Ok(());
        }
        fs::create_dir_all(path.parent().unwrap())
            .and_then(|()| fs::write(path, bytes))
            .map_err(|error| format!("Could not write {}: {error}", path.display()))
    }

    // Beside the homes, where modstoke-run also finds the Native Host in its own boot folder.
    fn runner() -> Result<PathBuf, String> {
        let Some((runner, host)) = CARRIED else {
            return runner_beside().ok_or(
                "This Manager was built without modstoke-run, which moves the mods.".into(),
            );
        };
        let folder = homes_folder()
            .ok_or("LOCALAPPDATA is not set.")?
            .join("Runner");
        unpack(&folder.join(BOOT).join("winhttp.dll"), host)?;
        unpack(&folder.join(RUNNER), runner)?;
        Ok(folder.join(RUNNER))
    }

    fn failed(report: &Value) -> Option<String> {
        report
            .get("error")
            .and_then(Value::as_str)
            .map(str::to_owned)
    }

    fn move_out_of_game(runner: &Path, game: &Path, name: &str) -> Result<(), String> {
        let home = free_home(name)
            .ok_or("LOCALAPPDATA is not set, so there is nowhere to move the mods.")?;
        let arguments = [
            "move-in".as_ref(),
            game.as_os_str(),
            "--home".as_ref(),
            home.as_os_str(),
        ];
        let report = run_json(runner, &arguments)?;
        let Some(error) = failed(&report) else {
            return Ok(());
        };
        if report.get("moved").and_then(Value::as_u64).unwrap_or(0) == 0 {
            return Err(error);
        }
        match run_json(
            runner,
            &["move-out".as_ref(), "--home".as_ref(), home.as_os_str()],
        ) {
            Ok(undo) if failed(&undo).is_none() => Err(format!(
                "The move stopped, and everything that had moved went back:\n{error}"
            )),
            _ => Err(format!(
                "The move stopped part-way:\n{error}\nPut everything back with \"Move back\"."
            )),
        }
    }

    /// Moves a game's mods into a home called `name`, or back into the game folder.
    pub(crate) fn move_mods(game: &Path, name: &str, into_game: bool) -> Result<(), String> {
        match (find(game), into_game) {
            (Some(home), true) => {
                let arguments = ["move-out".as_ref(), "--home".as_ref(), home.as_os_str()];
                failed(&run_json(&home.join(RUNNER), &arguments)?).map_or(Ok(()), Err)
            }
            (None, false) => move_out_of_game(&runner()?, game, name),
            (Some(_), false) => Err("The mods already have their own folder.".into()),
            (None, true) => Err("The mods are already in the game folder.".into()),
        }
    }

    #[tauri::command]
    pub async fn launch_game_from_home(
        executable: String,
        installation_id: String,
    ) -> Result<(), String> {
        tauri::async_runtime::spawn_blocking(move || {
            let selected = require(&executable, &installation_id)?;
            if selected.target.kind != TargetKind::Player {
                return Err("Start a dedicated server from the Servers page.".into());
            }
            let home = selected
                .home
                .as_deref()
                .map(PathBuf::from)
                .ok_or("This installation starts through Steam.")?;
            start_from_home(&home, &[])
        })
        .await
        .map_err(|error| error.to_string())?
    }

    /// The SHA-256 of a Loader package file as the game folder would hold it, wherever `root` keeps it.
    #[tauri::command]
    pub async fn loader_file_sha256(root: String, path: String) -> Result<Option<String>, String> {
        tauri::async_runtime::spawn_blocking(move || {
            let relative = PathBuf::from(path.replace('/', "\\"));
            safe_fs::validate_relative_path(&relative)?;
            package_file_sha256(Path::new(&root), &relative)
        })
        .await
        .map_err(|error| error.to_string())?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_package_files_like_the_runner() {
        assert_eq!(
            package_path(Path::new("winhttp.dll")),
            Path::new("boot\\winhttp.dll")
        );
        assert_eq!(
            package_path(Path::new("doorstop_config.ini")),
            Path::new("boot\\doorstop_config.ini")
        );
        assert_eq!(
            package_path(Path::new("LICENSE")),
            Path::new("from-game-folder\\LICENSE")
        );
        assert_eq!(
            package_path(Path::new("LICENSES\\dotnet.txt")),
            Path::new("from-game-folder\\LICENSES\\dotnet.txt")
        );
        assert_eq!(
            package_path(Path::new("Modstoke\\Runtime\\Modstoke.Loader.dll")),
            Path::new("Modstoke\\Runtime\\Modstoke.Loader.dll")
        );
        assert_eq!(
            package_path(Path::new("dotnet\\host\\fxr")),
            Path::new("dotnet\\host\\fxr")
        );
    }

    #[test]
    fn shifts_only_relative_config_paths_and_back() {
        let config = "# x\r\n[General]\r\nenabled = true\r\ntarget_assembly = Modstoke\\Runtime\\Modstoke.Bootstrap.dll\r\n\
                      boot_config_override =\r\n[Il2Cpp]\r\ncoreclr_path = C:\\dotnet\\coreclr.dll\r\n\
                      hostfxr_path = dotnet\\host\\fxr\\11.0.0\\hostfxr.dll\r\n";
        let home = shift_config(config, true);
        assert!(
            home.contains("target_assembly = ..\\Modstoke\\Runtime\\Modstoke.Bootstrap.dll\r\n")
        );
        assert!(home.contains("hostfxr_path = ..\\dotnet\\host\\fxr\\11.0.0\\hostfxr.dll\r\n"));
        assert!(home.contains("coreclr_path = C:\\dotnet\\coreclr.dll\r\n"));
        assert!(home.contains("boot_config_override =\r\n"));
        assert_eq!(shift_config(&home, false), config);
        let mixed = "[General]\ntarget_assembly=Modstoke\\Runtime\\Modstoke.Bootstrap.dll\r\ncorlib_dir =  dotnet\\shared\n";
        let shifted = shift_config(mixed, true);
        assert_eq!(
            shifted,
            "[General]\ntarget_assembly=..\\Modstoke\\Runtime\\Modstoke.Bootstrap.dll\r\ncorlib_dir =  ..\\dotnet\\shared\n"
        );
        assert_eq!(shift_config(&shifted, false), mixed);
    }

    #[test]
    fn finds_a_home_by_its_game_folder() {
        let game = tempfile::tempdir().unwrap();
        fs::write(game.path().join("SonsOfTheForest.exe"), b"MZ").unwrap();
        let home = tempfile::tempdir().unwrap();
        fs::create_dir_all(home.path().join("Modstoke").join("Runtime")).unwrap();
        fs::write(
            home.path().join(RECORD),
            format!("# x\r\ngame\t{}\r\nexe\tSonsOfTheForest.exe\r\nitem\tmodstoke\tModstoke\tModstoke\r\n", game.path().display()),
        )
        .unwrap();
        assert!(is_home(home.path()));
        assert!(has_game(home.path(), "SonsOfTheForest.exe").unwrap());
        assert!(!has_game(home.path(), "SonsOfTheForestDS.exe").unwrap());
        assert!(has_game(game.path(), "SonsOfTheForest.exe").unwrap());
        assert!(!is_home(game.path()));
        fs::remove_file(game.path().join("SonsOfTheForest.exe")).unwrap();
        assert!(!is_home(home.path()));
    }

    fn snapshot(root: &Path) -> std::collections::BTreeMap<String, String> {
        let mut files = Vec::new();
        safe_fs::collect_files(root, &mut files).unwrap();
        files
            .iter()
            .map(|file| {
                let relative = file
                    .strip_prefix(root)
                    .unwrap()
                    .display()
                    .to_string()
                    .to_lowercase();
                (relative, safe_fs::hash_file(file).unwrap())
            })
            .collect()
    }

    fn run(runner: &Path, args: &[&std::ffi::OsStr]) -> serde_json::Value {
        let output = std::process::Command::new(runner)
            .args(args)
            .arg("--json")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let line = stdout
            .lines()
            .rev()
            .find(|line| line.starts_with('{'))
            .expect("a JSON report");
        serde_json::from_str(line).unwrap()
    }

    fn check_package(root: &Path) -> usize {
        let manifest = ["Modstoke", "OpenACAI"]
            .iter()
            .map(|top| {
                root.join(top)
                    .join("Runtime")
                    .join("openacai-loader-files.json")
            })
            .find(|path| path.is_file())
            .expect("the Loader's file manifest");
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(manifest).unwrap()).unwrap();
        let files = manifest["files"].as_array().unwrap();
        for file in files {
            let relative = PathBuf::from(file["path"].as_str().unwrap().replace('/', "\\"));
            let found = package_file_sha256(root, &relative).unwrap();
            assert!(
                found.as_deref().is_some_and(|hash| hash.eq_ignore_ascii_case(file["sha256"].as_str().unwrap())),
                "{} reads {found:?} from {}",
                relative.display(),
                root.display()
            );
        }
        files.len()
    }

    // A real Loader package installed into a fake game, moved with the real modstoke-run, updated in its home by the
    // Manager, and moved back: the game folder must come back exactly as installed.
    #[cfg(feature = "app")]
    #[test]
    #[ignore = "needs MODSTOKE_TEST_RUNNER and MODSTOKE_TEST_LOADER_ZIP"]
    fn moves_updates_and_moves_back_a_real_install() {
        let runner = PathBuf::from(std::env::var_os("MODSTOKE_TEST_RUNNER").unwrap());
        let package = std::env::var("MODSTOKE_TEST_LOADER_ZIP").unwrap();
        let base = tempfile::tempdir().unwrap();
        let game = base.path().join("game");
        let local = base.path().join("local");
        fs::create_dir_all(game.join("SonsOfTheForest_Data")).unwrap();
        fs::create_dir_all(local.join("Modstoke")).unwrap();
        fs::write(game.join("SonsOfTheForest.exe"), b"MZ game").unwrap();
        fs::write(game.join("UnityPlayer.dll"), b"MZ unity").unwrap();
        fs::write(
            game.join("SonsOfTheForest_Data").join("boot.config"),
            b"gfx-enable-gfx-jobs=1\n",
        )
        .unwrap();
        crate::mod_update::install_zip_archive(package.clone(), game.display().to_string())
            .unwrap();
        let installed = snapshot(&game);
        let shipped = check_package(&game);

        std::env::set_var("LOCALAPPDATA", &local);
        let home = local.join("Modstoke").join("SonsOfTheForest");
        let report = run(
            &runner,
            &[
                "move-in".as_ref(),
                game.as_os_str(),
                "--home".as_ref(),
                home.as_os_str(),
            ],
        );
        assert!(report["error"].is_null(), "move-in: {report}");
        let vanilla = snapshot(&game);
        assert_eq!(
            vanilla.keys().collect::<Vec<_>>(),
            [
                "sonsoftheforest.exe",
                "sonsoftheforest_data\\boot.config",
                "unityplayer.dll"
            ]
        );
        assert_eq!(key(&find(&game).expect("the home")), key(&home));
        assert!(has_game(&home, "SonsOfTheForest.exe").unwrap());
        assert_eq!(check_package(&home), shipped);

        // The same package again, as a Loader update would land in the home.
        crate::mod_update::install_zip_archive(package, home.display().to_string()).unwrap();
        assert!(home.join("boot").join("winhttp.dll").is_file());
        assert!(!home.join("winhttp.dll").exists() && !home.join("doorstop_config.ini").exists());
        assert!(
            home.join("from-game-folder").join("LICENSE").is_file()
                && !home.join("LICENSE").exists()
        );
        let config = fs::read_to_string(home.join("boot").join("doorstop_config.ini")).unwrap();
        assert!(config.contains("= ..\\"), "{config}");
        assert_eq!(check_package(&home), shipped);
        assert_eq!(
            snapshot(&game),
            vanilla,
            "the update wrote into the game folder"
        );

        let report = run(
            &runner,
            &["move-out".as_ref(), "--home".as_ref(), home.as_os_str()],
        );
        assert!(report["error"].is_null(), "move-out: {report}");
        assert_eq!(snapshot(&game), installed);
        assert!(find(&game).is_none());
    }

    #[test]
    fn lays_a_staged_package_out_as_a_home_holds_it() {
        let staging = tempfile::tempdir().unwrap();
        let root = staging.path();
        fs::write(root.join("winhttp.dll"), b"host").unwrap();
        fs::write(
            root.join("doorstop_config.ini"),
            "target_assembly = Modstoke\\Runtime\\Modstoke.Bootstrap.dll\n",
        )
        .unwrap();
        fs::write(root.join("LICENSE"), b"MIT").unwrap();
        fs::create_dir_all(root.join("Modstoke").join("Runtime")).unwrap();
        fs::write(root.join("Modstoke").join("Runtime").join("a.dll"), b"a").unwrap();
        rebase_loader_staging(root).unwrap();
        assert!(root.join("boot").join("winhttp.dll").is_file());
        assert!(root.join("from-game-folder").join("LICENSE").is_file());
        assert!(root
            .join("Modstoke")
            .join("Runtime")
            .join("a.dll")
            .is_file());
        assert!(!root.join("winhttp.dll").exists());
        assert_eq!(
            fs::read_to_string(root.join("boot").join("doorstop_config.ini")).unwrap(),
            "target_assembly = ..\\Modstoke\\Runtime\\Modstoke.Bootstrap.dll\n"
        );
    }
}
