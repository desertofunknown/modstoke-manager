//! Mod packs of ROUNDS and Geo-Political Simulator 5: which mods, in which order, on or off, and their settings if the
//! player adds them. A pack is a small JSON file without the mods themselves. The store installs those that are missing,
//! and using the pack then arranges the mods that are there.
//!
//! The player's packs are kept in the Manager's settings folder, one file each, and shared as the same file.
use crate::game_store::{self, Copy};
use crate::games::{self, Game, ROUNDS};
use crate::mod_profile::store::{back_up, backup_folder};
use crate::{gps5, headless, rounds, safe_fs};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::Manager;

const SCHEMA: (&str, u32) = ("modstoke.pack/", 1);
const MAX_PACK: usize = 4 << 20;
const MAX_SETTINGS: usize = 256 << 10;
const MAX_MODS: usize = 512;
const MAX_NAME: usize = 80;

#[derive(Clone, Deserialize, Serialize)]
pub struct Pack {
    schema: String,
    game: String,
    name: String,
    saved: String,
    /// In the order they load in, where the game has one.
    mods: Vec<Listed>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Listed {
    id: String,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    version: Option<String>,
    enabled: bool,
    /// The mod's settings file as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    settings: Option<String>,
}

/// One of the player's packs, beside what is installed.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    file: String,
    pack: Pack,
    /// What is on now is just what the pack turns on.
    in_use: bool,
    mods: Vec<Standing>,
    /// The mods that are on now and go off with it.
    turns_off: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Standing {
    installed: bool,
    /// An earlier version than the pack was made with.
    is_older: bool,
}

/// A game's mods, in its folder or its Modstoke home.
struct Place {
    game: &'static Game,
    root: PathBuf,
}

impl Place {
    fn open(app: &tauri::AppHandle, game: &str) -> Result<Self, String> {
        let game = find(game)?;
        let location = games::require(app, game)?;
        Ok(Place {
            game,
            root: games::mods_root(&location.folder),
        })
    }

    /// Before a change to the mods.
    fn open_closed(app: &tauri::AppHandle, game: &str) -> Result<Self, String> {
        let place = Place::open(app, game)?;
        games::prepare(place.game, &games::require(app, place.game)?)?;
        Ok(place)
    }

    fn mods(&self) -> PathBuf {
        match self.game.is_gps5() {
            true => self.root.join("gps5_mods"),
            false => self.root.join("BepInEx").join("plugins"),
        }
    }

    fn copies(&self) -> Result<Vec<Copy>, String> {
        match self.game.is_gps5() {
            true => gps5::copies(&self.mods(), self.game),
            false => rounds::copies(&self.mods()),
        }
    }

    fn arrange(&self, order: &[(PathBuf, bool)]) -> Result<(), String> {
        match self.game.is_gps5() {
            true => gps5::arrange(&self.mods(), order),
            false => rounds::arrange(&self.mods(), order),
        }
    }

    /// Where the settings of the mod with this id are, from `root`.
    fn settings(&self, id: &str) -> Result<PathBuf, String> {
        let folder = match self.game.is_gps5() {
            true => Path::new("gps5_mods").join("_config"),
            false => Path::new("BepInEx").join("config"),
        };
        Ok(folder.join(gps5::config_name(id)?))
    }

    fn read_settings(&self, id: &str) -> Option<String> {
        let path = self.settings(id).ok()?;
        let bytes = safe_fs::read_bounded(&self.root, &path, MAX_SETTINGS).ok()??;
        String::from_utf8(bytes).ok()
    }

    /// What is installed, as a pack.
    fn describe(&self, name: &str, with_settings: bool) -> Result<Pack, String> {
        let mut ids = HashSet::new();
        let copies = self.copies()?.into_iter();
        let mods = copies.filter(|copy| ids.insert(copy.id.to_lowercase()));
        let mods: Vec<_> = mods
            .map(|copy| Listed {
                settings: with_settings
                    .then(|| self.read_settings(&copy.id))
                    .flatten(),
                id: copy.id,
                name: copy.name,
                version: copy.version,
                enabled: copy.enabled,
            })
            .collect();
        let pack = Pack {
            schema: format!("{}{}", SCHEMA.0, SCHEMA.1),
            game: self.game.id.into(),
            name: name.trim().into(),
            saved: headless::now_iso(),
            mods,
        };
        check(&pack, self.game)?;
        Ok(pack)
    }

    /// Turns on what `pack` has on, in its order, and turns off everything else.
    fn use_pack(
        &self,
        pack: &Pack,
        with_settings: bool,
        backups: &Path,
    ) -> Result<Option<String>, String> {
        let order = plan(&self.copies()?, pack);
        let changed = match with_settings {
            true => self.changed_settings(pack)?,
            false => Vec::new(),
        };
        let kept: Vec<_> = changed
            .iter()
            .map(|(path, _)| path.clone())
            .filter(|path| self.root.join(path).is_file())
            .collect();
        let backup = match kept.is_empty() {
            true => None,
            false => {
                let folder = backup_folder(backups, &format!("{}-settings", self.game.id))?;
                back_up(&self.root, &kept, &folder, &mut |_, _, _, _| {})?;
                Some(folder)
            }
        };
        self.arrange(&order)?;
        for (path, text) in changed {
            safe_fs::create_parent_dirs(&self.root, &path)?;
            let folder = self.root.join(path.parent().unwrap_or(Path::new("")));
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            safe_fs::replace_durable(&folder, &name, text.as_bytes())?;
        }
        Ok(backup.map(|folder| folder.display().to_string()))
    }

    /// The settings files that aren't as the pack has them.
    fn changed_settings<'a>(&self, pack: &'a Pack) -> Result<Vec<(PathBuf, &'a str)>, String> {
        let mut changed = Vec::new();
        for listed in &pack.mods {
            if let Some(text) = &listed.settings {
                if self.read_settings(&listed.id).as_deref() != Some(text) {
                    changed.push((self.settings(&listed.id)?, text.as_str()));
                }
            }
        }
        Ok(changed)
    }

    fn show(&self, file: String, pack: Pack, copies: &[Copy]) -> Shown {
        let find = |id: &str| copies.iter().find(|copy| copy.id.eq_ignore_ascii_case(id));
        let stand = |listed: &Listed| {
            let copy = find(&listed.id);
            let installed = copy.and_then(|copy| copy.version.as_deref());
            let wanted = listed.version.as_deref();
            Standing {
                installed: copy.is_some(),
                is_older: installed
                    .zip(wanted)
                    .is_some_and(|(installed, wanted)| gps5::is_older(installed, wanted)),
            }
        };
        let on = |order: &mut dyn Iterator<Item = (PathBuf, bool)>| {
            let on = order.filter(|(_, enabled)| *enabled);
            let mut on: Vec<_> = on.map(|(path, _)| path).collect();
            if !self.game.is_gps5() {
                on.sort();
            }
            on
        };
        let turns_off = copies.iter().filter(|copy| {
            let mut listed = pack.mods.iter().filter(|listed| listed.enabled);
            copy.enabled && !listed.any(|listed| listed.id.eq_ignore_ascii_case(&copy.id))
        });
        let now = copies.iter().map(|copy| (copy.path.clone(), copy.enabled));
        let is_there = pack
            .mods
            .iter()
            .all(|listed| !listed.enabled || find(&listed.id).is_some());
        Shown {
            in_use: is_there
                && on(&mut now.into_iter()) == on(&mut plan(copies, &pack).into_iter()),
            mods: pack.mods.iter().map(stand).collect(),
            turns_off: turns_off.map(|copy| copy.name.clone()).collect(),
            file,
            pack,
        }
    }
}

fn find(game: &str) -> Result<&'static Game, String> {
    games::find(game)
        .filter(|game| game.is_gps5() || game.id == ROUNDS.id)
        .ok_or_else(|| "This game has no packs of this kind.".into())
}

/// Where each mod goes and whether it's on: those of the pack first, in its order, and the others off.
fn plan(copies: &[Copy], pack: &Pack) -> Vec<(PathBuf, bool)> {
    let mut order: Vec<(PathBuf, bool)> = Vec::new();
    for listed in &pack.mods {
        let mut copies = copies.iter();
        if let Some(copy) = copies.find(|copy| copy.id.eq_ignore_ascii_case(&listed.id)) {
            order.push((copy.path.clone(), listed.enabled));
        }
    }
    let is_left = |copy: &&Copy| !order.iter().any(|(path, _)| *path == copy.path);
    let left: Vec<_> = copies.iter().filter(is_left).collect();
    order.extend(left.into_iter().map(|copy| (copy.path.clone(), false)));
    order
}

fn check_name(name: &str) -> Result<(), String> {
    match name.trim().is_empty()
        || name.chars().count() > MAX_NAME
        || name.chars().any(char::is_control)
    {
        true => Err(format!(
            "A pack needs a name of at most {MAX_NAME} characters."
        )),
        false => Ok(()),
    }
}

fn check(pack: &Pack, game: &Game) -> Result<(), String> {
    check_name(&pack.name)?;
    if pack.game != game.id {
        let other = games::find(&pack.game).map_or("another game", |game| game.name);
        return Err(format!("This pack is for {other}, not for {}.", game.name));
    }
    if pack.mods.is_empty() {
        return Err("There are no mods for a pack.".into());
    }
    let mut ids = HashSet::new();
    for listed in &pack.mods {
        let is_text = |text: &str| {
            !text.trim().is_empty() && text.len() <= 200 && !text.chars().any(char::is_control)
        };
        let is_readable = is_text(&listed.id)
            && is_text(&listed.name)
            && listed.version.as_deref().is_none_or(is_text);
        if !is_readable || !ids.insert(listed.id.to_lowercase()) {
            return Err("The pack's list of mods can't be read.".into());
        }
        if let Some(settings) = &listed.settings {
            gps5::config_name(&listed.id)?;
            if settings.len() > MAX_SETTINGS || settings.contains('\0') {
                return Err(format!(
                    "The pack's settings for {} can't be read.",
                    listed.name
                ));
            }
        }
    }
    match pack.mods.len() > MAX_MODS {
        true => Err(format!("A pack can have {MAX_MODS} mods at most.")),
        false => Ok(()),
    }
}

fn parse(text: &str, game: &Game) -> Result<Pack, String> {
    #[derive(Deserialize)]
    struct Head {
        schema: String,
    }
    if text.len() > MAX_PACK {
        return Err("This file is too large for a pack.".into());
    }
    let text = text.trim_start_matches('\u{FEFF}');
    let head: Head =
        serde_json::from_str(text).map_err(|_| "This file isn't a Modstoke mod pack.")?;
    let schema = head
        .schema
        .strip_prefix(SCHEMA.0)
        .and_then(|version| version.parse::<u32>().ok())
        .ok_or("This file isn't a Modstoke mod pack.")?;
    if schema > SCHEMA.1 {
        return Err("This pack needs a newer Modstoke Manager.".into());
    }
    let pack =
        serde_json::from_str(text).map_err(|error| format!("The pack can't be read: {error}"))?;
    check(&pack, game)?;
    Ok(pack)
}

/// The packs in `folder` by their file's name. A file that can't be read is passed over.
fn read_all(folder: &Path, game: &Game) -> Result<Vec<(String, Pack)>, String> {
    let mut packs = Vec::new();
    if !folder.is_dir() {
        return Ok(packs);
    }
    for entry in fs::read_dir(folder)
        .map_err(|error| error.to_string())?
        .flatten()
    {
        let file = entry.file_name();
        if !Path::new(&file)
            .extension()
            .is_some_and(|kind| kind == "json")
        {
            continue;
        }
        let bytes = safe_fs::read_bounded(folder, Path::new(&file), MAX_PACK);
        let text = bytes
            .ok()
            .flatten()
            .and_then(|bytes| String::from_utf8(bytes).ok());
        if let Some(pack) = text.and_then(|text| parse(&text, game).ok()) {
            packs.push((file.to_string_lossy().into_owned(), pack));
        }
    }
    packs.sort_by_key(|(_, pack)| pack.name.to_lowercase());
    Ok(packs)
}

/// Writes a pack over `file`, or to a new one named after it.
fn write(folder: &Path, pack: &Pack, file: Option<String>) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let file = match file {
        Some(file) => file,
        None => {
            let letters = pack.name.chars().map(|letter| {
                let letter = letter.to_ascii_lowercase();
                if letter.is_ascii_alphanumeric() {
                    letter
                } else {
                    '-'
                }
            });
            let stem: String = letters.take(40).collect();
            // Always with a number, so no name can be one that Windows keeps for itself.
            (1..)
                .map(|number| format!("{}-{number}.json", stem.trim_matches('-')))
                .find(|name| !folder.join(name).exists())
                .unwrap_or_default()
        }
    };
    let bytes = serde_json::to_vec_pretty(pack).map_err(|error| error.to_string())?;
    if bytes.len() > MAX_PACK {
        return Err(
            "The settings of these mods are too large for a pack. Save it without them.".into(),
        );
    }
    safe_fs::replace_durable(folder, &file, &bytes)
}

fn packs_folder(app: &tauri::AppHandle, game: &Game) -> Result<PathBuf, String> {
    let folder = app
        .path()
        .app_config_dir()
        .map_err(|error| format!("Could not find the Manager's settings folder: {error}"))?;
    Ok(folder.join("packs").join(game.id))
}

/// The pack in `file`, which has to be one of those the list shows.
fn read_one(folder: &Path, game: &Game, file: &str) -> Result<Pack, String> {
    let mut packs = read_all(folder, game)?.into_iter();
    packs
        .find(|(name, _)| name == file)
        .map(|(_, pack)| pack)
        .ok_or_else(|| "This pack isn't there any more.".into())
}

#[tauri::command(async)]
pub fn read_mod_packs(app: tauri::AppHandle, game: String) -> Result<Vec<Shown>, String> {
    let place = Place::open(&app, &game)?;
    let copies = place.copies()?;
    let packs = read_all(&packs_folder(&app, place.game)?, place.game)?;
    let packs = packs.into_iter();
    Ok(packs
        .map(|(file, pack)| place.show(file, pack, &copies))
        .collect())
}

/// Saves what is installed now as a pack, over `file` when the player replaces one.
#[tauri::command(async)]
pub fn save_mod_pack(
    app: tauri::AppHandle,
    game: String,
    name: String,
    settings: bool,
    file: Option<String>,
) -> Result<(), String> {
    let place = Place::open(&app, &game)?;
    let folder = packs_folder(&app, place.game)?;
    if let Some(file) = &file {
        read_one(&folder, place.game, file)?;
    }
    write(&folder, &place.describe(&name, settings)?, file)
}

/// Keeps a pack someone shared. Returns its name.
#[tauri::command(async)]
pub fn add_mod_pack(app: tauri::AppHandle, game: String, text: String) -> Result<String, String> {
    let game = find(&game)?;
    let pack = parse(&text, game)?;
    write(&packs_folder(&app, game)?, &pack, None)?;
    Ok(pack.name)
}

#[tauri::command(async)]
pub fn remove_mod_pack(app: tauri::AppHandle, game: String, file: String) -> Result<(), String> {
    let game = find(&game)?;
    let folder = packs_folder(&app, game)?;
    read_one(&folder, game, &file)?;
    fs::remove_file(folder.join(file)).map_err(|error| error.to_string())
}

/// Arranges the mods that are there as the pack has them. Returns where the settings it replaced went.
#[tauri::command(async)]
pub fn use_mod_pack(
    app: tauri::AppHandle,
    game: String,
    file: String,
    settings: bool,
) -> Result<Option<String>, String> {
    let place = Place::open_closed(&app, &game)?;
    let pack = read_one(&packs_folder(&app, place.game)?, place.game, &file)?;
    let backups = game_store::data_folder(&app, "store-backups")?;
    place.use_pack(&pack, settings, &backups)
}

/// Turns on the mods with these ids and leaves the rest as they are.
#[tauri::command(async)]
pub fn turn_on_mods(app: tauri::AppHandle, game: String, ids: Vec<String>) -> Result<(), String> {
    let place = Place::open_closed(&app, &game)?;
    let copies = place.copies()?.into_iter().map(|copy| {
        let is_wanted = ids.iter().any(|id| id.eq_ignore_ascii_case(&copy.id));
        (copy.path, copy.enabled || is_wanted)
    });
    place.arrange(&copies.collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::GPS5;

    fn place(root: &Path) -> Place {
        Place {
            game: &GPS5,
            root: root.to_owned(),
        }
    }

    fn put(root: &Path, path: &str, text: &str) {
        let path = root.join("gps5_mods").join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn put_mod(root: &Path, id: &str, version: &str) {
        let about = format!(r#"{{ "id": "{id}", "version": "{version}" }}"#);
        put(root, &format!("{id}/mod.json"), &about);
    }

    fn order(root: &Path) -> String {
        fs::read_to_string(root.join("gps5_mods/load_order.txt")).unwrap()
    }

    #[test]
    fn brings_back_the_mods_order_and_settings_it_was_saved_with() {
        let folder = tempfile::tempdir().unwrap();
        let (root, packs, backups) = (
            folder.path().join("game"),
            folder.path().join("packs"),
            folder.path().join("backups"),
        );
        for (id, version) in [("one", "1.0"), ("two", "2.0"), ("three", "3.0")] {
            put_mod(&root, id, version);
        }
        put(&root, "load_order.txt", "two\n#one\nthree\n");
        put(&root, "_config/two.cfg", "speed = 1\n");
        let place = place(&root);
        write(&packs, &place.describe("Mine ", true).unwrap(), None).unwrap();

        put_mod(&root, "four", "1.0");
        put(&root, "load_order.txt", "one\n#two\nfour\nthree\n");
        put(&root, "_config/two.cfg", "speed = 2\n");
        let read = || read_all(&packs, &GPS5).unwrap();
        let [(file, pack)] = &read()[..] else {
            panic!("not one pack");
        };
        assert_eq!((file.as_str(), pack.name.as_str()), ("mine-1.json", "Mine"));
        let copies = place.copies().unwrap();
        let shown = place.show(file.clone(), pack.clone(), &copies);
        assert!(!shown.in_use);
        assert_eq!(shown.turns_off, ["One", "Four"]);

        // Without its settings, the player's own stay.
        assert_eq!(place.use_pack(pack, false, &backups).unwrap(), None);
        assert_eq!(order(&root), "two\n#one\nthree\n#four\n");
        let settings = root.join("gps5_mods/_config/two.cfg");
        assert_eq!(fs::read_to_string(&settings).unwrap(), "speed = 2\n");
        let copies = place.copies().unwrap();
        assert!(place.show(file.clone(), pack.clone(), &copies).in_use);

        let backup = place.use_pack(pack, true, &backups).unwrap().unwrap();
        assert_eq!(fs::read_to_string(&settings).unwrap(), "speed = 1\n");
        let kept = Path::new(&backup).join("gps5_mods/_config/two.cfg");
        assert_eq!(fs::read_to_string(kept).unwrap(), "speed = 2\n");
        assert_eq!(place.use_pack(pack, true, &backups).unwrap(), None);
    }

    #[test]
    fn shows_what_a_pack_lacks() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        put_mod(root, "one", "1.0");
        put_mod(root, "two", "2.0");
        let place = place(root);
        let pack = place.describe("Both", false).unwrap();
        fs::remove_dir_all(root.join("gps5_mods/two")).unwrap();
        put_mod(root, "one", "0.9");
        let shown = place.show("a".into(), pack, &place.copies().unwrap());
        assert!(!shown.in_use);
        assert!(shown.mods[0].installed && shown.mods[0].is_older);
        assert!(!shown.mods[1].installed);
    }

    #[test]
    fn refuses_what_is_not_a_pack_for_this_game() {
        let text = |schema: &str, game: &str, id: &str| {
            format!(
                r#"{{ "schema": "{schema}", "game": "{game}", "name": "A", "saved": "", "colour": 1,
                    "mods": [{{ "id": "{id}", "name": "B", "enabled": true, "settings": "" }}] }}"#
            )
        };
        let refused = |text: &str| parse(text, &GPS5).err().unwrap();
        parse(&text("modstoke.pack/1", "gps5", "b"), &GPS5).unwrap();
        assert!(refused(&text("modstoke.pack/2", "gps5", "b")).contains("newer"));
        assert!(refused(&text("modstoke.store/2", "gps5", "b")).contains("isn't"));
        assert!(refused(&text("modstoke.pack/1", "rounds", "b")).contains("for ROUNDS"));
        assert!(refused("{}").contains("isn't"));
        for id in ["../b", "a/b", "C:b", ""] {
            refused(&text("modstoke.pack/1", "gps5", id));
        }
    }
}
