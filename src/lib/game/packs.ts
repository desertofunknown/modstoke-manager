import { invoke } from "@tauri-apps/api/core";
import { readTextFile, writeTextFile } from "@tauri-apps/plugin-fs";
import { get } from "svelte/store";
import * as dialog from "../dialog";
import type { Game, GameId } from "../games";
import { runOperation } from "../operation";
import { findOffer, getOffers, listed, showBackup, views } from "./shop";

export type PackMod = { id: string; name: string; version?: string; enabled: boolean; settings?: string };
export type Pack = { schema: string; game: GameId; name: string; saved: string; mods: PackMod[] };
/** One of the player's packs. `mods` says of each of the pack's mods, in the same order, how it stands here. */
export type SavedPack = {
    file: string;
    pack: Pack;
    inUse: boolean;
    mods: { installed: boolean; isOlder: boolean }[];
    turnsOff: string[];
};

const FILTERS = [{ name: "Mod pack", extensions: ["json"] }];

export const hasSettings = (pack: Pack) => pack.mods.some(mod => mod.settings !== undefined);

export const readPacks = (game: GameId) => invoke<SavedPack[]>("read_mod_packs", { game });

export const savePack = (game: GameId, name: string, settings: boolean, file: string | null = null) =>
    runOperation("Save a pack", "Saving the pack...", () => invoke("save_mod_pack", { game, name, settings, file }));

export async function addPack(game: GameId) {
    const path = await dialog.open({ title: "Add a pack", filters: FILTERS });
    if (typeof path !== "string") return;
    await runOperation("Add a pack", "Reading the pack...", async () =>
        invoke("add_mod_pack", { game, text: await readTextFile(path) })
    );
}

export async function sharePack({ pack }: SavedPack) {
    const name = pack.name.replace(/[<>:"/\\|?*]/g, "").trim() || "Mod pack";
    const path = await dialog.save({ title: "Share a pack", defaultPath: `${name}.json`, filters: FILTERS });
    if (!path) return;
    await runOperation("Share a pack", "Saving the file...", () => writeTextFile(path, JSON.stringify(pack, null, 2)));
}

export async function removePack(game: GameId, { file, pack }: SavedPack) {
    const question = `${pack.name} is deleted. The mods in it stay as they are.`;
    if (!(await dialog.confirm(question, { title: "Delete pack", okLabel: "Delete" }))) return;
    await runOperation("Delete pack", "Deleting the pack...", () => invoke("remove_mod_pack", { game, file }));
}

/** Gets what a pack lacks from the store, then turns its mods on and all others off. */
export async function usePack(game: Game, saved: SavedPack, onChanged: () => Promise<void>) {
    const { pack } = saved;
    const lacking = pack.mods.filter((mod, at) => mod.enabled && (!saved.mods[at].installed || saved.mods[at].isOlder));
    const offers = lacking.map(mod => findOffer(get(views)[game.id], mod.id));
    const wanted = offers.filter(
        offer => !!offer && !offer.isPack && !["current", "older", "blocked"].includes(offer.state)
    ) as NonNullable<(typeof offers)[number]>[];
    const missing = pack.mods.filter(
        (mod, at) =>
            mod.enabled &&
            !saved.mods[at].installed &&
            !wanted.some(offer => offer.id.toLowerCase() === mod.id.toLowerCase())
    );
    const steps = [
        wanted.length && `Gets ${listed(wanted.map(offer => offer.name))} from the store.`,
        saved.turnsOff.length && `Turns off ${listed(saved.turnsOff)}.`,
        missing.length &&
            `The store doesn't have ${listed(missing.map(mod => mod.name))}. Install ${missing.length === 1 ? "it" : "them"} by hand and use the pack again.`
    ].filter(Boolean);
    if (steps.length) {
        const answers = { title: `Use ${pack.name}?`, okLabel: "Use pack", cancelLabel: "Cancel" };
        if (!(await dialog.confirm(steps.join("\n\n"), answers))) return;
    }
    const settings =
        hasSettings(pack) &&
        (await dialog.confirm(
            "This pack comes with mod settings. Yours are kept in a backup folder if you take them.",
            {
                title: "Use the pack's settings?",
                okLabel: "Use them",
                cancelLabel: "Keep mine"
            }
        ));
    if (wanted.length && !(await getOffers(game.id, wanted, onChanged, false))) return;
    let backup: string | null = null;
    await runOperation("Use a pack", "Changing mods...", async () => {
        backup = await invoke<string | null>("use_mod_pack", { game: game.id, file: saved.file, settings });
    });
    await onChanged();
    if (backup) await showBackup(`${pack.name} is in use`, "Your own settings are kept in a backup folder.", backup);
}
