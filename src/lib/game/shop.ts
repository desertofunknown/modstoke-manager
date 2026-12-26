import { Channel, invoke } from "@tauri-apps/api/core";
import { get, writable } from "svelte/store";
import * as dialog from "../dialog";
import { errorMessage } from "../format";
import { EDITIONS, type GameId, type GameState } from "../games";
import { runOperation } from "../operation";
import { processName, processProgress, storeChannel } from "../store";
import { openFolder } from "../utils";

export type OfferState = "new" | "current" | "update" | "older" | "rebuilt" | "repair" | "yours" | "blocked";
export type Offer = {
    id: string;
    name: string;
    version: string;
    isLoader: boolean;
    isPack: boolean;
    /** The mods of a pack. */
    mods: string[];
    state: OfferState;
    reason: string | null;
    warning: string | null;
    installed: string | null;
    /** The installed copy is an earlier version, whoever installed it. */
    isNewer: boolean;
    enabled: boolean;
    /** What comes along. An installed mod only has any while something it needs is missing. */
    brings: string[];
    /** Installed mods it needs that are off. */
    wakes: { id: string; name: string }[];
    replaces: string[];
    neededBy: string[];
    size: number;
    download: number;
    summary: string;
    description: string;
    page: string | null;
    picture: { address: string; alt: string } | null;
    changes: { version: string; date: string; text: string }[];
};
/** A mod that modstoke.com shows and that can't be installed yet. */
export type Coming = Pick<Offer, "id" | "name" | "summary" | "page" | "picture">;
export type Shelf = {
    channel: string;
    published: string;
    notes: string;
    revision: string;
    needsManager: string | null;
    recovered: boolean;
    offers: Offer[];
    coming: Coming[];
};
/** `shelf` is null while a game has no store on the channel, or until the store has `answered`. */
export type View = { channel: string; loading: boolean; answered: boolean; problem: string; shelf: Shelf | null };
type Installed = { names: string[]; backup: string | null };
type Progress = { phase: string; done: number; total: number };

export const CHANNELS = [
    { id: "stable", label: "Stable" },
    { id: "test", label: "Test" }
];

export const views = writable<Partial<Record<GameId, View>>>({});

/** A repair isn't one: it would undo what the player changed in a mod, so they choose it themselves. */
export const isUpdate = (offer: Offer) =>
    offer.state === "update" || offer.state === "rebuilt" || (offer.state === "yours" && offer.isNewer);

/** Whether an installed mod doesn't work until something it needs is there and on. */
export const isLacking = (offer: Offer) =>
    offer.state === "current" && !offer.isPack && offer.enabled && offer.brings.length + offer.wakes.length > 0;

export const findOffer = (view: View | undefined, id: string | null) =>
    view?.shelf?.offers.find(offer => offer.id.toLowerCase() === id?.toLowerCase());

/** Compares versions like the loader: number by number, up to the first part that has something else in it. */
function isOlder(version: string, than: string): boolean {
    const numbers = (text: string) => (/^\d+(\.\d+)*/.exec(text)?.[0] ?? "0").split(".").map(Number);
    const [left, right] = [numbers(version), numbers(than)];
    const at = left.findIndex((number, index) => number !== (right[index] ?? 0));
    return at < 0 ? right.slice(left.length).some(number => number > 0) : left[at] < (right[at] ?? 0);
}

/** Says what an installed mod lacks. */
export function lackText(offer: Offer): string {
    const [names, what] = offer.brings.length ? [offer.brings, "missing"] : [offer.wakes.map(mod => mod.name), "off"];
    return `Needs ${listed(names)}, which ${names.length === 1 ? "is" : "are"} ${what}`;
}

/** The offers that meet these needs, and the needs that the store can't help with. */
export function matchNeeds<Need extends { id: string; version: string }>(view: View | undefined, needs: Need[]) {
    const offers: Offer[] = [];
    const unmet: Need[] = [];
    for (const need of needs) {
        const offer = findOffer(view, need.id);
        const fits = offer?.state !== "blocked" && !offer?.isPack && !isOlder(offer?.version ?? "", need.version);
        if (offer && fits) offers.push(offer);
        else unmet.push(need);
    }
    return { offers, unmet };
}

export const listed = (names: string[]) =>
    names.length < 2 ? names.join("") : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`;

/** Reads a game's store. What was read before stays up meanwhile, unless it's another channel's. */
export async function readShelf(game: GameId) {
    const channel = get(storeChannel);
    const last = get(views)[game];
    const before = last?.channel === channel ? last : null;
    const view: View = {
        channel,
        loading: true,
        answered: before?.answered ?? false,
        problem: "",
        shelf: before?.shelf ?? null
    };
    const show = (change: Partial<View>) =>
        views.update(all => (all[game]?.channel === channel ? { ...all, [game]: { ...view, ...change } } : all));
    views.update(all => ({ ...all, [game]: view }));
    try {
        show({
            loading: false,
            answered: true,
            shelf: await invoke<Shelf | null>("read_game_store", { game, channel })
        });
    } catch (error) {
        show({ loading: false, problem: errorMessage(error) });
    }
}

/** Whether there is no loader yet for the version of an edition that's installed: not here, and not in its store. */
export function lacksLoader(state: GameState | undefined, view: View | undefined): boolean {
    if (!state?.executable || state.loader || state.version || !EDITIONS.some(game => game.id === state.id))
        return false;
    return !!view?.answered && !view.shelf?.offers.some(offer => offer.isLoader && offer.state !== "blocked");
}

/** Looks in the stores of the editions the Manager knows no loader for, once per channel. */
export function findLoaders(states: Partial<Record<GameId, GameState>>, channel: string) {
    for (const { id } of EDITIONS) {
        const state = states[id];
        const isOpen = state?.executable && !state.loader && !state.version;
        if (isOpen && get(views)[id]?.channel !== channel) void readShelf(id);
    }
}

const PHASES: Record<string, string> = {
    download: "Downloading...",
    unpack: "Unpacking...",
    backup: "Backing up your own copy...",
    install: "Installing..."
};

/** Installs `packages` from `shelf`. Returns what came of it, or nothing when it failed and the player was told. */
async function install(game: GameId, shelf: Shelf, packages: string[], replace: boolean) {
    const onProgress = new Channel<Progress>();
    onProgress.onmessage = ({ phase, done, total }) => {
        processName.set(PHASES[phase] ?? "Installing...");
        processProgress.set(total > 0 ? Math.min(100, (done / total) * 100) : 0);
    };
    let installed: Installed | null = null;
    await runOperation("Install from the store", "Looking at the store...", async () => {
        const { channel, revision } = shelf;
        const request = { game, channel, revision, packages, replace, onProgress };
        installed = await invoke<Installed>("install_from_store", request);
    });
    await readShelf(game);
    return installed as Installed | null;
}

export async function remove(game: GameId, offer: Offer) {
    let backup: string | null = null;
    await runOperation("Remove mod", `Removing ${offer.name}...`, async () => {
        backup = await invoke<string | null>("remove_from_store", { game, id: offer.id });
    });
    await readShelf(game);
    return backup as string | null;
}

/** Turns on mods that are there and leaves the others as they are. Returns whether it worked. */
export function turnOn(game: GameId, ids: string[]) {
    return runOperation("Turn on mods", "Turning on mods...", () => invoke("turn_on_mods", { game, ids }));
}

export async function showBackup(title: string, text: string, folder: string) {
    const answers = { title, okLabel: "Open folder", cancelLabel: "Close" };
    if (await dialog.confirm(text, answers)) await openFolder(folder);
}

/**
 * Installs what the player chose with everything it needs, and asks before it takes the place of their own copies.
 * Returns whether all of it is there now. Without `mayWake` nothing that's off is turned on.
 */
export async function getOffers(
    game: GameId,
    chosen: Offer[],
    onChanged: () => Promise<void>,
    mayWake = true
): Promise<boolean> {
    const shelf = get(views)[game]?.shelf;
    if (!shelf || !chosen.length) return false;
    const replaces = [...new Set(chosen.flatMap(offer => offer.replaces))];
    if (replaces.length) {
        const question =
            `You installed ${listed(replaces)} by hand. The store's copy takes ${replaces.length === 1 ? "its" : "their"} ` +
            "place, and yours is kept in a backup folder. Settings stay as they are.";
        const answers = { title: "Replace your own copy?", okLabel: "Replace", cancelLabel: "Cancel" };
        if (!(await dialog.confirm(question, answers))) return false;
    }
    // An update leaves a mod that's off alone, and what it needs too.
    const wakes = new Map(
        chosen.filter(offer => mayWake && offer.enabled).flatMap(offer => offer.wakes.map(mod => [mod.id, mod]))
    );
    const names = [...wakes.values()].map(mod => mod.name);
    // Their button has said so already when that's all there is to do.
    const isPlain = chosen.every(offer => isLacking(offer) || offer.isPack);
    const question = `${listed(chosen.map(offer => offer.name))} won't work while ${listed(names)} ${names.length === 1 ? "is" : "are"} off.`;
    const answers = { title: "Turn on what it needs?", okLabel: "Turn on", cancelLabel: "Leave off" };
    const wake = names.length > 0 && (isPlain || (await dialog.confirm(question, answers)));
    let done: Installed | null = null;
    // What is all there may only need something turned on.
    const isThere = (offer: Offer) => offer.brings.length === 0 && (offer.state === "current" || offer.isPack);
    if (!chosen.every(isThere)) {
        const ids = chosen.map(offer => offer.id);
        done = await install(game, shelf, ids, replaces.length > 0);
        if (!done) {
            await onChanged();
            return false;
        }
    }
    const worked = !wake || (await turnOn(game, [...wakes.keys()]));
    if (wake) await readShelf(game);
    await onChanged();
    if (done?.backup) {
        const text = "Your own files that were replaced are kept in a backup folder.";
        await showBackup(`Installed ${done.names.join(", ")}`, text, done.backup);
    }
    return worked;
}
