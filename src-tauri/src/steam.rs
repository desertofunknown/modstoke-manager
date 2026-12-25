use regex::Regex;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use winreg::{enums::*, RegKey};

pub const SOTF_APP_ID: &str = "1326470";

#[tauri::command]
pub async fn get_steam_path() -> Option<String> {
    find_game(SOTF_APP_ID, "SonsOfTheForest.exe")
}

/// A game Steam has installed, and what its library shows about it.
pub(crate) struct Installed {
    pub executable: PathBuf,
    pub size: Option<u64>,
    /// Seconds since 1970, none before the first start.
    pub last_played: Option<u64>,
    pub update_waiting: bool,
}

// Of an app manifest's StateFlags.
const UPDATE_REQUIRED: u64 = 2;
const FULLY_INSTALLED: u64 = 4;

/// Steam's own folder, which also keeps the library's artwork.
pub(crate) fn folder() -> Option<PathBuf> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let path = hklm
        .open_subkey_with_flags(r"SOFTWARE\WOW6432Node\Valve\Steam", KEY_READ)
        .and_then(|key| key.get_value::<String, _>("InstallPath"))
        .or_else(|_| {
            hklm.open_subkey_with_flags(r"SOFTWARE\Valve\Steam", KEY_READ)
                .and_then(|key| key.get_value::<String, _>("InstallPath"))
        });
    path.ok().map(PathBuf::from)
}

/// The executable of an installed game, from Steam's library folders.
pub(crate) fn find_game(app_id: &str, exe: &str) -> Option<String> {
    installed(app_id, exe)?
        .executable
        .to_str()
        .map(str::to_owned)
}

pub(crate) fn installed(app_id: &str, exe: &str) -> Option<Installed> {
    // One unreadable library must not hide the game in another.
    manifests(app_id)
        .iter()
        .find_map(|(manifest, games)| read_manifest(manifest, games, exe))
}

/// How much of a game that isn't installed yet Steam has downloaded, in percent.
pub(crate) fn downloading(app_id: &str) -> Option<u8> {
    manifests(app_id)
        .iter()
        .find_map(|(manifest, _)| downloaded(manifest))
}

/// Whether the player's Steam library has a game, installed or not.
pub(crate) fn owns(app_id: &str) -> bool {
    let Some(packages) = folder().map(|folder| folder.join(r"appcache\packageinfo.vdf")) else {
        return false;
    };
    let id = app_id.parse().unwrap_or_default();
    fs::read(packages).is_ok_and(|packages| lists_app(&packages, id))
}

// Steam keeps the packages the player has a licence for here, each with its apps as a list of numbered integers in
// binary VDF: 2, the position as text, 0 and four bytes.
fn lists_app(packages: &[u8], app_id: u32) -> bool {
    let id = app_id.to_le_bytes();
    let mut places = packages.windows(5).enumerate();
    places.any(|(at, bytes)| {
        if bytes[0] != 0 || bytes[1..] != id {
            return false;
        }
        let position = packages[..at].iter().rev();
        let digits = position.take_while(|byte| byte.is_ascii_digit()).count();
        digits > 0 && packages[..at - digits].last() == Some(&2)
    })
}

/// The manifests of an app in Steam's library folders, each with the folder its games are in.
fn manifests(app_id: &str) -> Vec<(String, PathBuf)> {
    let Some(steam_install) = folder() else {
        return Vec::new();
    };
    let re = Regex::new(r#"\s"(?:\d|path)"\s+"(.+)""#).unwrap();
    let mut steam_paths = vec![steam_install.join(r"steamapps")];

    if let Ok(file) = File::open(steam_install.join(r"steamapps\libraryfolders.vdf")) {
        for text in BufReader::new(file).lines().map_while(Result::ok) {
            if let Some(cap) = re.captures(&text) {
                steam_paths.push(PathBuf::from(cap[1].replace(r"\\", r"\")).join(r"steamapps"));
            }
        }
    }
    let read = |path: &PathBuf| {
        let manifest = fs::read_to_string(path.join(format!(r"appmanifest_{app_id}.acf"))).ok()?;
        Some((manifest, path.join("common")))
    };
    steam_paths.iter().filter_map(read).collect()
}

fn value(manifest: &str, key: &str) -> Option<String> {
    let entry = Regex::new(&format!(r#"(?m)^\t"{key}"\s+"(.*)"\r?$"#)).unwrap();
    entry.captures(manifest).map(|found| found[1].to_owned())
}

fn number(manifest: &str, key: &str) -> Option<u64> {
    value(manifest, key)?.parse().ok()
}

fn downloaded(manifest: &str) -> Option<u8> {
    if number(manifest, "StateFlags")? & FULLY_INSTALLED != 0 {
        return None;
    }
    let total = number(manifest, "BytesToDownload").unwrap_or(0);
    let done = number(manifest, "BytesDownloaded").unwrap_or(0);
    Some((done.min(total) * 100).checked_div(total).unwrap_or(0) as u8)
}

fn read_manifest(manifest: &str, games: &Path, exe: &str) -> Option<Installed> {
    let number = |key: &str| number(manifest, key);
    let executable = games.join(value(manifest, "installdir")?).join(exe);
    executable.is_file().then(|| Installed {
        executable,
        size: number("SizeOnDisk").filter(|size| *size > 0),
        last_played: number("LastPlayed").filter(|time| *time > 0),
        update_waiting: number("StateFlags").is_some_and(|flags| flags & UPDATE_REQUIRED != 0),
    })
}

pub fn steam_executable() -> Result<PathBuf, String> {
    let current =
        RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(r"Software\Valve\Steam", KEY_READ);
    let executable = current
        .as_ref()
        .ok()
        .and_then(|key| key.get_value::<String, _>("SteamExe").ok())
        .map(PathBuf::from)
        .or_else(|| {
            current
                .as_ref()
                .ok()
                .and_then(|key| key.get_value::<String, _>("SteamPath").ok())
                .map(|path| Path::new(&path).join("steam.exe"))
        })
        .or_else(|| {
            let machine = RegKey::predef(HKEY_LOCAL_MACHINE);
            [r"SOFTWARE\WOW6432Node\Valve\Steam", r"SOFTWARE\Valve\Steam"]
                .iter()
                .find_map(|path| {
                    machine
                        .open_subkey_with_flags(path, KEY_READ)
                        .ok()
                        .and_then(|key| key.get_value::<String, _>("InstallPath").ok())
                        .map(|path| Path::new(&path).join("steam.exe"))
                })
        })
        .ok_or("Steam could not be located. Open Steam and try again.")?;
    if !executable.is_absolute()
        || !executable.is_file()
        || !executable
            .file_name()
            .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("steam.exe"))
    {
        return Err("The registered Steam executable is unavailable.".into());
    }
    Ok(executable)
}

// Steam starts itself first when it isn't running, then the game with its usual launch options.
#[tauri::command(async)]
pub fn launch_game_through_steam() -> Result<(), String> {
    launch(SOTF_APP_ID, &[])
}

pub(crate) fn launch(app_id: &str, arguments: &[&str]) -> Result<(), String> {
    std::process::Command::new(steam_executable()?)
        .args(["-applaunch", app_id])
        .args(arguments)
        .spawn()
        .map(drop)
        .map_err(|_| "Steam could not be started. Open Steam and try again.".into())
}

pub(crate) fn install(app_id: &str) -> Result<(), String> {
    std::process::Command::new(steam_executable()?)
        .arg(format!("steam://install/{app_id}"))
        .spawn()
        .map(drop)
        .map_err(|_| "Steam could not be started. Open Steam and try again.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_a_game_that_is_still_downloading() {
        let manifest = |flags: &str, total: &str| {
            format!("\"AppState\"\n{{\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"BytesToDownload\"\t\t\"{total}\"\n\t\"BytesDownloaded\"\t\t\"3290879824\"\n}}\n")
        };
        assert_eq!(downloaded(&manifest("1026", "6459568320")), Some(50));
        assert_eq!(downloaded(&manifest("1026", "0")), Some(0));
        assert_eq!(downloaded(&manifest("6", "6459568320")), None);
        assert_eq!(downloaded(""), None);
    }

    #[test]
    fn finds_the_apps_of_the_players_packages() {
        let mut packages = b"\x00appids\x00\x020\x00".to_vec();
        packages.extend(1_557_740u32.to_le_bytes());
        packages.extend(b"\x0212\x00");
        packages.extend(5_218_850u32.to_le_bytes());
        packages.extend(b"\x08\x02billingtype\x00");
        packages.extend(3_107_770u32.to_le_bytes());
        assert!(lists_app(&packages, 1_557_740) && lists_app(&packages, 5_218_850));
        assert!(!lists_app(&packages, 3_107_770) && !lists_app(&packages, 4_021_780));
    }

    #[test]
    fn reads_an_app_manifest() {
        let games = tempfile::tempdir().unwrap();
        fs::create_dir(games.path().join("ROUNDS")).unwrap();
        let manifest = "\"AppState\"\r\n{\r\n\t\"appid\"\t\t\"1557740\"\r\n\t\"StateFlags\"\t\t\"6\"\r\n\t\"installdir\"\t\t\"ROUNDS\"\r\n\t\"LastPlayed\"\t\t\"1798000000\"\r\n\t\"SizeOnDisk\"\t\t\"964107800\"\r\n\t\"InstalledDepots\"\r\n\t{\r\n\t\t\"1557741\"\r\n\t\t{\r\n\t\t\t\"size\"\t\t\"1\"\r\n\t\t}\r\n\t}\r\n}\r\n";
        assert!(read_manifest(manifest, games.path(), "ROUNDS.exe").is_none());
        fs::write(games.path().join("ROUNDS").join("ROUNDS.exe"), b"MZ").unwrap();
        let game = read_manifest(manifest, games.path(), "ROUNDS.exe").unwrap();
        assert_eq!(game.size, Some(964_107_800));
        assert_eq!(game.last_played, Some(1_798_000_000));
        assert!(game.update_waiting);
    }
}
