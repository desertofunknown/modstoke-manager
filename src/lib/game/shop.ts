import { Channel, invoke } from "@tauri-apps/api/core";
import { get, writable } from "svelte/store";
import { errorMessage } from "../format";
import { EDITIONS, type GameId, type GameState } from "../games";
import { runOperation } from "../operation";
import { processName, processProgress, storeChannel } from "../store";

export type OfferState = "new" | "current" | "update" | "older" | "rebuilt" | "repair" | "yours" | "blocked";
export type Offer = {
    id: string;
    name: string;
    version: string;
    isLoader: boolean;
    state: OfferState;
    reason: string | null;
    warning: string | null;
    installed: string | null;
    enabled: boolean;
    brings: string[];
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
export const isUpdate = (offer: Offer) => offer.state === "update" || offer.state === "rebuilt";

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
export async function install(game: GameId, shelf: Shelf, packages: string[], replace: boolean) {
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
