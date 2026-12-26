# Game stores

ROUNDS and each edition of Geo-Political Simulator 5 have a Modstoke store with its own list per channel. Sons of the Forest keeps the store on its Overview page, which has a format of its own.

## What the player sees

The Store page of a game lists the loader and the mods, says what is installed, and has one button for each: Install, Update, Repair or Replace. The page's tab counts the updates, and [so do other places](#mod-updates). Nothing installs on its own.

- A mod brings along what it needs, the loader too. If something it needs is installed but off, the Manager asks to turn it on.
- An installed mod that lacks something says what, with a button that gets it or turns it on.
- A mod that is turned off stays off when it's updated, and keeps its place in the load order.
- A copy the player installed by hand is replaced only after they agree. It goes to `store-backups` in the Manager's local app data folder first, like any file of an installed mod they changed. It counts as an update only when the store's version is newer.
- A mod that Vortex installed is left to Vortex. See [Vortex](VORTEX.md).
- Settings are never touched: `gps5_mods/_config` and `BepInEx/config` belong to the player.
- Remove takes away only what the store installed.

## Mod updates

The Manager reads the stores of all installed games when it starts, every 30 minutes, when the player comes back to its window after 10 minutes, and when the store channel changes. This includes the Sons of the Forest store. It only compares versions: files are downloaded when the player presses Update.

The title bar then shows how many updates there are. Its list has each mod's old and new version and what is new in it, and updates one game at a time. The game's Overview page, its mods and the library say it too. While the Manager is behind other windows, Windows shows a notification, once for each new version. Settings turns that off. The Manager has to be running for all of this.

## What mods need

`dependencies` in a mod's `mod.json` names other mods by id, each with the lowest version that will do. The Manager uses the loader's rule for versions: numbers between dots, and anything after them ends the comparison.

- Before a ZIP is installed, the Manager reads the `mod.json` files in it. What they need and isn't there comes from the store first, if the player agrees. If the store doesn't have it either, the Manager says so and asks whether to install the ZIP anyway.
- Turning a mod on offers to turn on what it needs. Turning off or removing one that others need says which ones.
- In ROUNDS this works for the mods the store knows, because a BepInEx DLL doesn't carry the versions it was made for.

## Packs

A pack is a package that only names mods of the same list:

```json
{
    "kind": "pack",
    "id": "gps5.essentials",
    "name": "Essentials",
    "version": "1",
    "dependencies": [{ "id": "performance", "minVersion": "" }]
}
```

It has no files, folder or source. Its text and picture are in `catalog.json` under its id, and no loader, mod or other pack can have the same id. Installing it installs its mods with what they need and turns them on. The Manager keeps no record of the pack itself: its mods are updated and removed like any others.

Manager 0.4.0 lists a pack as something that needs a newer Manager. Packs can go into a store once a Manager that knows them is out.

Packs that players make themselves are described in [Mod packs](MOD_PACKS.md).

## Where it reads

The list and its descriptions come only from modstoke.com:

- `https://modstoke.com/store/<game>/<channel>/index.json`: packages with every file's size and SHA-256.
- `https://modstoke.com/store/<game>/<channel>/catalog.json`: names, summaries, pictures and changes. The store works without it. A mod that is only here, and not in the index, is shown as in development.

`<game>` is `rounds`, `gps5`, `gps5-2026` or `gps5-2027`. Files are named after their SHA-256 and come from `https://files.modstoke.com/store/blobs/`, or from `https://modstoke.com/store/blobs/` when that can't be reached. A loader that isn't ours, such as BepInEx, comes from its authors' release page, and only from the pages the Manager knows.

The store's format is described with the tools that publish it, in the Loader repository. Unknown fields are passed over, a package of an unknown kind shows that it needs a newer Manager, and so does a whole store with a newer `schema` or `minManager`.

## Editions and versions of Geo-Political Simulator 5

The yearly editions are separate games with their own store, mods, load order, settings and No Install folder. The Manager tells them apart by the folder their tables are in: `dat_9`, `dat_11` in the 2026 Edition and `dat_12` in the 2027 Edition. It won't take a folder of one edition for another.

Which version of the game is installed follows from the link time in the header of `_start.exe`, written as eight hexadecimal digits:

- The loader lists the ones it can load mods into, as text inside `avicap32.dll`: `GPS5 builds: 6840715E 1.18`, with `; ` before each further one, and a zero byte at the end. A loader without this text was made for 1.18.
- `index.json` can name versions that are newer than the Manager: `"builds": { "6840715E": "1.18" }`.

The `gameVersions` of a package and the `game` of a `mod.json` name versions the same way: `1.18` is one of Geo-Political Simulator 5, `2027 3.14` is one of the 2027 Edition, and `2027` stands for all of them. `game` can be a list. A `mod.json` without it is for Geo-Political Simulator 5.

A loader that doesn't know the installed version is never installed, from the store or a ZIP, so its `gameVersions` have to be exact. A mod for another version of the same edition comes with a warning. One for another edition isn't installed, because the loader would skip it.

A mod for several editions keeps what belongs to only one of them in `editions/2027` and the like, with the same folders as beside its `mod.json`. Table edits beside the `mod.json` are for the first edition in its `game`. An edition whose store has no loader yet says so in its workspace and can be played without mods. If Steam updates the game to a version the installed loader doesn't know, the workspace warns about that too.

## How an install changes files

1. Files that are already in place are left out. The rest is downloaded, and a download that broke off continues.
2. Every file is unpacked beside the mods and checked against its size and SHA-256. Nothing has changed so far.
3. The steps are written down, and the files change places with the old ones, those that go first. If one can't be replaced, all go back.
4. The record of what the store installed is the last step. It's `gps5_mods/_store.json` or `BepInEx/modstoke-store.json`, and moves with the mods into a Modstoke home and back.

An install that is cut short, by a crash or a power cut, leaves its steps behind. They are undone before the next look at the store, the next change to the mods, or the next start of the game from the Manager. The undo only moves files, so it can be cut short too and run again.

A package can only write to its own mod folder. The loader's can only write the files the Manager knows for that game: `avicap32.dll` and `gps5_mods/_loader`, or `winhttp.dll`, `doorstop_config.ini`, `.doorstop_version` and `BepInEx/core`.

## Trying a local store

A build compiled with `MODSTOKE_STORE_URL` set, such as `http://127.0.0.1:8765/store/`, reads the lists and files below that address. It must never be published.
