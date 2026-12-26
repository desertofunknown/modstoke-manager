# Vortex

`vortex/` is an extension that adds Geo-Political Simulator 5 and its 2026 and 2027 Editions to Vortex. It isn't released yet: Nexus Mods has no pages for the editions, so there is nothing to download through Vortex. Mods from other places can be installed from their archive.

## What the extension does

- Finds the three games through Steam. It tells the editions apart by the folder their tables are in, like the Manager.
- Installs Modstoke Loader's package into the game folder and mods into `gps5_mods`. A mod can be packed as `gps5_mods/<mod>`, as its own folder or without one. In the last case the folder is named after the `id` in `mod.json`, or after the archive.
- Adds a Load Order page that reads and writes `gps5_mods/load_order.txt`, the file the loader and the Manager use. A mod that is unticked there stays installed but doesn't load. The places of mods are kept while Vortex has them purged.
- Says when the loader is missing, and when a mod needs another one that is missing, too old or off.
- Warns when the Manager has moved the mods to a folder of their own. Vortex can only put mods into the game folder.

It doesn't check whether a mod or loader suits the installed version of the game. The Manager does.

## Using both programs

Vortex keeps a list of the files it put into a game (`vortex.deployment.json`, or `vortex.deployment.<type>.json`). The Manager reads it and leaves those mods and that loader to Vortex: it shows them as "from Vortex", and doesn't update, replace, remove or move them. It can still turn them on and off, change their order and their settings. Mods installed with the Manager keep working beside them, and Vortex shows them on its Load Order page as not managed by Vortex.

## Working on it

`node --test vortex/test.cjs` runs its tests, without Vortex.

To try it in Vortex, put `info.json`, `index.js` and the three pictures into a folder in `%APPDATA%\Vortex\plugins` and restart Vortex. For a package, zip those five files without a folder around them:

```powershell
Compress-Archive vortex/info.json, vortex/index.js, vortex/gps5.jpg, vortex/gps5-2026.jpg, vortex/gps5-2027.jpg modstoke-gps5-vortex.zip
```

The pictures are our own. Extensions are published on the [Vortex pages of Nexus Mods](https://www.nexusmods.com/site), not through a pull request.

When Nexus Mods adds a game, put the name it has in nexusmods.com links into `nexus` in `EDITIONS`, in `index.js`.
