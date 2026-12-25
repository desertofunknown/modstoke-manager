//! What the workspaces' console shows: what a game's loader has written to its log since the last look, and the live
//! console of a loader that has one.
use crate::games::{self, ROUNDS};
use crate::loader_console::{self, ConsoleRead, Snapshot};
use crate::safe_fs;
use serde::Serialize;
use std::fs::File;
use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

// A first look at a long log starts this far from its end.
const FIRST_READ: u64 = 512 * 1024;
const MAX_READ: u64 = 4 * 1024 * 1024;
const CONSOLE: &str = "gps5_mods/_cache/console-endpoint.json";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogRead {
    path: String,
    /// The log doesn't exist yet.
    missing: bool,
    /// The game started a new log, so earlier lines belong to another session.
    restarted: bool,
    /// Lines before the first one shown were left out.
    shortened: bool,
    text: String,
    /// Where the next read continues.
    next: u64,
}

fn read(path: &Path, after: u64) -> Result<LogRead, String> {
    let mut log = LogRead {
        path: path.display().to_string(),
        missing: false,
        restarted: false,
        shortened: false,
        text: String::new(),
        next: 0,
    };
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            log.missing = true;
            log.restarted = after > 0;
            return Ok(log);
        }
        Err(error) => return Err(format!("The log could not be opened: {error}")),
    };
    let size = file.metadata().map_err(|error| error.to_string())?.len();
    log.restarted = after > size;
    let after = if log.restarted { 0 } else { after };
    let start = match after {
        0 => size.saturating_sub(FIRST_READ),
        _ => after,
    };
    log.shortened = after == 0 && start > 0;
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(start))
        .and_then(|_| file.take(MAX_READ).read_to_end(&mut bytes))
        .map_err(|error| format!("The log could not be read: {error}"))?;
    // The game may be in the middle of a line, which the next read gets whole.
    let end = bytes
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |at| at + 1);
    let begin = match log.shortened {
        true => bytes[..end]
            .iter()
            .position(|byte| *byte == b'\n')
            .map_or(0, |at| at + 1),
        false => 0,
    };
    log.text = String::from_utf8_lossy(&bytes[begin..end]).into_owned();
    log.next = start + end as u64;
    Ok(log)
}

fn log_path(app: &tauri::AppHandle, id: &str) -> Result<PathBuf, String> {
    let (game, log) = match games::find(id) {
        Some(game) if game.id == ROUNDS.id => (game, "BepInEx\\LogOutput.log"),
        Some(game) if game.is_gps5() => (game, "gps5_mods\\loader.log"),
        _ => return Err("This game has no log the Manager can show.".into()),
    };
    Ok(games::mods_root(&games::require(app, game)?.folder).join(log))
}

#[tauri::command(async)]
pub fn read_game_log(app: tauri::AppHandle, id: String, after: u64) -> Result<LogRead, String> {
    read(&log_path(&app, &id)?, after)
}

/// The pipe and process of the running game's console, or why there is none.
fn live_console(app: &tauri::AppHandle, id: &str) -> Result<Result<(String, u32), String>, String> {
    let game = games::find(id)
        .filter(|game| game.is_gps5())
        .ok_or("This game has no console the Manager can use.")?;
    let offline = "Commands work while the game runs with its mod loader.";
    let location = games::require(app, game)?;
    let root = games::mods_root(&location.folder);
    Ok(
        match safe_fs::read_bounded(&root, Path::new(CONSOLE), 4096)? {
            Some(bytes) => loader_console::read_endpoint(
                &bytes,
                &location.executable.to_string_lossy(),
                offline,
            ),
            None => Err(offline.into()),
        },
    )
}

#[tauri::command]
pub async fn read_game_console(
    app: tauri::AppHandle,
    id: String,
    after: Option<i64>,
) -> Result<ConsoleRead, String> {
    loader_console::read_live(live_console(&app, &id)?, after).await
}

#[tauri::command]
pub async fn submit_game_command(
    app: tauri::AppHandle,
    id: String,
    process_id: u32,
    command: String,
    arguments: String,
    confirmed: bool,
    after: i64,
) -> Result<Snapshot, String> {
    let live = live_console(&app, &id)?;
    loader_console::submit_live(live, process_id, &command, &arguments, confirmed, after).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn continues_after_the_last_whole_line_and_notices_a_new_session() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("loader.log");
        assert!(read(&path, 0).unwrap().missing);
        fs::write(&path, "first\nsecond\nthi").unwrap();
        let log = read(&path, 0).unwrap();
        assert_eq!((log.text.as_str(), log.next), ("first\nsecond\n", 13));
        fs::write(&path, "first\nsecond\nthird\n").unwrap();
        let log = read(&path, log.next).unwrap();
        assert_eq!((log.text.as_str(), log.restarted), ("third\n", false));
        fs::write(&path, "new\n").unwrap();
        let log = read(&path, log.next).unwrap();
        assert_eq!((log.text.as_str(), log.restarted), ("new\n", true));
    }

    #[test]
    fn starts_near_the_end_of_a_long_log() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("loader.log");
        fs::write(&path, "a line of the log\n".repeat(60_000)).unwrap();
        let log = read(&path, 0).unwrap();
        assert!(
            log.shortened && log.text.starts_with("a line") && log.text.len() as u64 <= FIRST_READ
        );
        assert_eq!(log.next, 18 * 60_000);
    }
}
