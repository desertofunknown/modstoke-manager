# Modstoke branding

Modstoke is a family of independent modding tools published by OpenACAI, a nonprofit. Use the credit **by OpenACAI** with the product name.

| Product                 | Name             |
| ----------------------- | ---------------- |
| Desktop manager         | Modstoke Manager |
| Game loader             | Modstoke Loader  |
| Admin mod               | Modstoke Admin   |
| Development kit         | Modstoke SDK     |
| Website and mod catalog | Modstoke         |

The website is **modstoke.com**. The Manager reads the community server list and the loader release feed from it. The website and mod catalog are separate work, and the Manager's mod catalog addresses are unchanged.

Retain the notices for upstream software.

## Games

One name covers every game: **Modstoke Loader**, followed by "for Sons of the Forest" or "for Geo-Political Simulator 5" where the game isn't clear from the page. A loader we didn't write keeps its own name, so ROUNDS shows BepInEx.

| Game                      | Maker          | Loader          | Accent    | Emblem  |
| ------------------------- | -------------- | --------------- | --------- | ------- |
| Sons of the Forest        | Endnight Games | Modstoke Loader | `#eeb66b` | Conifer |
| ROUNDS                    | Landfall       | BepInEx         | `#ffd21f` | Orbit   |
| Geo-Political Simulator 5 | Eversim        | Modstoke Loader | `#6cc4ff` | Globe   |

The yearly editions of Geo-Political Simulator 5 share its emblem and have accents of their own: `#5fd3c4` for 2026 and `#a9b4ff` for 2027.

Modstoke is not affiliated with or endorsed by any of these makers. Each game's overview page, banner and mod page says so and names the maker.

Don't bundle a game's art or logo. The Manager shows the pictures Steam already keeps on the player's PC, and the Sons of the Forest skin reads the game's own files. Without them it shows the emblems in `src/lib/game/GameEmblem.svelte`, which are our own drawings.

The accent colors buttons, focus and highlights inside that game's workspace. The library, the settings and the Modstoke mark stay amber.

To add a game, give it a row here, an entry in `src/lib/games.ts` and `src-tauri/src/games.rs`, and an emblem in the same line style: a 64 × 64 grid with 3-pixel strokes.

## Product artwork

`public/modstoke-mark.svg` is the source for the manager's amber M and ember mark. Application and installer icons are generated from it with `tauri icon`. `docs/assets/modstoke-banner.svg` is the source for the Nexus page banner, and `docs/assets/modstoke-banner.png` is the export uploaded there. A loader's banner uses the same layout with the game's name, accent and emblem; it lives with the loader. The mark keeps its shape and colors on all of them.

Display names do not determine installed identities. See [rename compatibility](BRAND_COMPATIBILITY.md) before changing package names, paths or integration IDs.

## Publisher artwork

`docs/assets/openacai-mark.svg` preserves the symbol-only SVG recreation of the public OpenACAI Inc mark.

Reference sources:

- OpenACAI Inc BBB Business Profile: `https://www.bbb.org/us/mo/farmington/profile/non-profit-organizations/openacai-inc-0734-1000042204`
- OpenACAI website: `https://openacai.com/`

Only the OpenACAI symbol portion is used. The BBB seal and the OpenACAI Inc wordmark from the source image are not included in the manager assets.
