# Modstoke Manager

Modstoke Manager is a Windows mod manager by OpenACAI. It finds your games and gives each one its own workspace. It is based on [RedManager](https://github.com/ToniMacaroni/RedManager) by Toni Macaroni.

| Game                      | In its workspace                                                                                                    |
| ------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| Sons of the Forest        | Installed mods, SOTF Mods and Nexus Mods catalogs, server browser, Loader console, dedicated servers, creator tools |
| ROUNDS                    | BepInEx mods, packs, store, console                                                                                 |
| Geo-Political Simulator 5 | Mods with load order and settings, packs, store, console, crash reports                                             |

The 2026 and 2027 Editions of Geo-Political Simulator share its workspace, each with its own mods and settings. There is no mod loader for them yet, and the Manager says so.

**No Install** keeps the loader and mods of any of them outside the game folder, so Steam's updates and file checks never touch them.

![Modstoke Manager overview](docs/screenshots/overview.png)

![Browse mods from SOTF Mods and Nexus Mods side by side](docs/screenshots/browse-mods.png)

The current Manager source is on the [`openacai-tauri2-svelte5-shell` branch](https://github.com/desertofunknown/modstoke-manager/tree/openacai-tauri2-svelte5-shell). Some installed paths, such as the program file `OpenACAI Mod Manager.exe`, still use OpenACAI names for compatibility. The Manager reads the community server list and the loader release feed from modstoke.com; its mod catalog addresses are unchanged. See the [rename compatibility notes](docs/BRAND_COMPATIBILITY.md) and [changelog](CHANGELOG.md).

## Download the Windows app

Download **Modstoke Manager 0.5.0** for Windows x64 from modstoke.com:

- [Installer, Windows x64](https://modstoke.com/downloads/manager/0.5.0/Modstoke-Manager-0.5.0-x64-setup.exe), 6.3 MB
- SHA256 `41161bc750645ef783bf5898f7586052e2b66614e045d212f893ed5b6b399a12`
- [Release notes](https://modstoke.com/releases/#manager-0-5-0) and [install guide](https://modstoke.com/guides/install-modstoke-manager/)

The installer and the programs it installs are signed by **OpenACAI Inc**. You can [check a download's hash and signature](docs/TROUBLESHOOTING.md#check-a-downloaded-executable) before running it. The older signed 0.2.0 files, which still display OpenACAI Mod Manager, remain in [`prebuilt/`](prebuilt/) for reference.

## Get started

These steps describe Manager 0.5.0. Manager 0.4.0 offers you the new version itself; with an older one, run the installer once.

1. Run the Manager on Windows 10 or 11. WebView2 is required; the installer bootstraps it if needed.
2. Open a game from the library. The Manager finds your games through Steam, and you can choose a copy that Steam doesn't list yourself.
3. For Sons of the Forest, use **Installed mods** for your loadout, **Browse mods** for the catalogs, and **Loader & console** to install or repair the loader and to follow the console of a running game. Nexus file installation is handed to Vortex; manage Vortex deployments there.
4. Open **Dedicated servers** to add an existing server installation (`SonsOfTheForestDS.exe`), choose its data folder, and edit its name, player limit, game settings and Admin staff permissions. From there you can start, stop or restart the server, follow its logs and Loader console, install packages, and manage world backups. See the [server setup guide](docs/DEDICATED_SERVERS.md).
5. Open **Server browser** to find community servers. Before joining through Steam, the Manager checks the server's current details and compares its required mods with the files in your selected game installation.
6. Use **Multiplayer** for server requirement lists, Modstoke Client participation, package recovery and Admin staff permissions for games you host. Use **Settings** to choose a skin; the default, Match the game, uses the Sons of the Forest skin when a player installation is saved.

**Loader & console** installs and repairs [Modstoke Loader 0.4.2-net11-preview](https://modstoke.com/releases/#loader-0-4-2-net11-preview), a preview for .NET 11. The Manager reads its release manifest from [modstoke.com](https://modstoke.com/releases/loader/latest/OpenACAILoader.manifest.json), downloads the package from `modstoke.com/downloads/loader/`, checks the package's published hash and every installed file's hash, and keeps your Loader settings. Loader 0.4.0-net11-preview cannot be installed by Manager 0.3.0; use 0.4.1 or later. The 0.2.0 files request an old GitHub address that is no longer available. See [troubleshooting](docs/TROUBLESHOOTING.md#loader-install-says-the-manifest-is-unavailable) if the Loader page reports an error.

Sign in with your Nexus Mods account through your browser. The Manager uses Nexus's OAuth sign-in with PKCE and never asks for a personal API key. See the [Nexus integration notes](docs/NEXUS_API_REVIEW.md) for account handling and the OAuth registration.

## Command-line tool for hosted servers

**modstoke-native 0.1.0** manages native and RedLoader mods in a dedicated-server folder without the Manager's window, for server hosting panels. It applies the Manager's own rules. See [the command reference](docs/NATIVE_CLI.md).

- [Windows x64](https://modstoke.com/downloads/modstoke-native/0.1.0/modstoke-native-0.1.0-windows-x64.exe), 2.5 MB, signed by **OpenACAI Inc**
- [Linux x64](https://modstoke.com/downloads/modstoke-native/0.1.0/modstoke-native-0.1.0-linux-x64), 3.0 MB, a static build with no dependencies
- [SHA256SUMS.txt](https://modstoke.com/downloads/modstoke-native/0.1.0/SHA256SUMS.txt) for both

## Develop on Windows

Install Node.js 22.12 or newer, Rust/Cargo, and the [Tauri 2 Windows prerequisites](https://v2.tauri.app/start/prerequisites/#windows), including Visual Studio C++ build tools and WebView2. You can build the Manager without installing the game or a .NET SDK. Building the separate loader package has different requirements.

```powershell
git clone --branch openacai-tauri2-svelte5-shell --single-branch https://github.com/desertofunknown/modstoke-manager.git
cd modstoke-manager
npm ci
npm run check
npm run tauri dev
```

For a local Windows build:

```powershell
npm run tauri build
```

The executable is `src-tauri/target/release/OpenACAI Mod Manager.exe` (the filename is kept for compatibility), and the NSIS installer is under `src-tauri/target/release/bundle/nsis/`. Local builds are unsigned. Builds committed to `prebuilt/` must be signed first; see [code signing](docs/SIGNING.md). `npm run build` builds only the web frontend.

The Svelte frontend lives in `src/`, and the Rust/Tauri backend in `src-tauri/`. Loader, SDK, and Admin are separate projects. Admin is not included in this repository or its Manager downloads.

## Credits and licenses

OpenACAI-authored Manager changes are licensed under [GPL-3.0-or-later](https://github.com/desertofunknown/modstoke-manager/blob/openacai-tauri2-svelte5-shell/LICENSE). The RedManager source retains its [Apache-2.0 license](https://github.com/desertofunknown/modstoke-manager/blob/openacai-tauri2-svelte5-shell/LICENSES/Apache-2.0.txt). See the [third-party notices](https://github.com/desertofunknown/modstoke-manager/blob/openacai-tauri2-svelte5-shell/THIRD_PARTY_NOTICES.md) and [upstream lineage](https://github.com/desertofunknown/modstoke-manager/blob/openacai-tauri2-svelte5-shell/UPSTREAMS.md) for other components.

The Manager ships no game's art. It shows the covers and logos Steam keeps on your PC. Its Sons of the Forest skin reads the menu frame and title screen backdrop, which belong to Endnight Games, and the game's copy of Google's Roboto font from your own installation, and keeps them only in your local app data. Modstoke Manager is independent and is not affiliated with or endorsed by Endnight Games, Landfall or Eversim.
