# Mod packs

The Packs page of ROUNDS and of each edition of Geo-Political Simulator 5 has the store's packs and the player's own. The store's packs are described in [Game stores](GAME_STORES.md#packs). Sons of the Forest has [native packs](NATIVE_PACKS.md), which hold the mods themselves.

## What the player sees

**Save my mods** remembers which mods are installed, which of them are on and, for Geo-Political Simulator 5, their order. Their settings can be saved with them.

**Use** makes the installation match the pack:

1. Mods of the pack that are missing, or older than when it was saved, come from the store. If the store doesn't have one, the Manager names it.
2. The pack's mods are turned on or off and put in order. Other mods are turned off. Nothing is removed.
3. If the pack has settings, the Manager asks whether to use them. The player's own go to a backup folder first.

A pack that matches the installation says "In use". **Share** writes it to a file, and **Add from file** takes one from someone else. A pack only names mods, so its file is small and holds none of their files.

## The file

Packs are in `packs/<game>` in the Manager's app config folder. A shared file is the same:

```json
{
    "schema": "modstoke.pack/1",
    "game": "gps5",
    "name": "Evening game",
    "saved": "2026-12-25T20:15:00Z",
    "mods": [
        { "id": "shared_base", "name": "Shared Base", "version": "1.1", "enabled": true },
        { "id": "world_atlas", "name": "World Atlas", "version": "1.10", "enabled": false, "settings": "size = 3\n" }
    ]
}
```

`game` is `rounds`, `gps5`, `gps5-2026` or `gps5-2027`, and a pack can't be added to another game. The order of `mods` is the load order. `settings` is the text of the mod's config file. A mod is found by its `id`, so the name of its folder doesn't matter.
