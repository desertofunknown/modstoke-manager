import { invoke } from "@tauri-apps/api/core";
import { derived, get, writable } from "svelte/store";
import { findOffer, isUpdate, listed, readShelf, views, type Offer } from "./game/shop";
import { GAMES, games, gamesReady, type Game } from "./games";
import { modstokeRoot, processing, storeChannel } from "./store";

/** A mod or loader that the store has a newer version of. `news` is what changed since the installed one. */
export type ModUpdate = { id: string; name: string; installed: string; version: string; news: string[] };
export type GameUpdates = { game: Game; mods: ModUpdate[] };

const EVERY = 30 * 60_000;
/** Coming back to the window looks again after this long. */
const AFTER_A_BREAK = 10 * 60_000;
const TOLD_KEY = "modstoke-told-updates";
const NOTICES_KEY = "modstoke-update-notices";

/** Whether Windows may show a notification for updates found while the Manager isn't in front. */
export const updateNotices = writable(localStorage.getItem(NOTICES_KEY) !== "off");
updateNotices.subscribe(on => localStorage.setItem(NOTICES_KEY, on ? "on" : "off"));

export const checking = writable(false);
export const checkedAt = writable(0);
const sonsUpdates = writable<ModUpdate[]>([]);

function describe(offer: Offer): ModUpdate {
    // The newest change is first. A version the list doesn't know could be any age, so only the newest counts then.
    const known = offer.changes.findIndex(change => change.version === offer.installed);
    const news = offer.changes.slice(0, known < 0 ? 1 : known).map(change => change.text);
    return { id: offer.id, name: offer.name, installed: offer.installed ?? "", version: offer.version, news };
}

/** The updates that wait, for each game that has any. */
export const updates = derived([views, sonsUpdates], ([$views, $sons]) =>
    GAMES.map((game): GameUpdates => {
        const offers = $views[game.id]?.shelf?.offers.filter(isUpdate) ?? [];
        return { game, mods: game.id === "sons" ? $sons : offers.map(describe) };
    }).filter(found => found.mods.length > 0)
);

export const countUpdates = (found: GameUpdates[]) => found.reduce((count, { mods }) => count + mods.length, 0);

/** The offers behind a game's updates, to install them. */
export const updateOffers = (found: GameUpdates) =>
    found.mods.map(mod => findOffer(get(views)[found.game.id], mod.id)).filter(offer => !!offer);

/** Sons of the Forest has a store format of its own. */
export async function checkSons() {
    const gameRoot = get(modstokeRoot);
    if (!gameRoot) return sonsUpdates.set([]);
    try {
        const channel = get(storeChannel);
        const found = await invoke<Omit<ModUpdate, "news">[]>("read_store_updates", { gameRoot, channel });
        sonsUpdates.set(found.map(mod => ({ ...mod, news: [] })));
    } catch (error) {
        // A channel without a store for it has no updates either.
        sonsUpdates.set([]);
        console.warn("Could not check the Sons of the Forest store", error);
    }
}

let lookAgain = false;

/** Looks in the stores of all games with a loader. */
export async function checkUpdates() {
    if (get(checking)) lookAgain = true;
    if (get(checking) || get(processing)) return;
    checking.set(true);
    do {
        lookAgain = false;
        const states = get(games);
        const others = GAMES.filter(game => game.id !== "sons" && states[game.id]?.loader);
        await Promise.all([checkSons(), ...others.map(game => readShelf(game.id))]);
    } while (lookAgain);
    checkedAt.set(Date.now());
    checking.set(false);
    await tell(get(updates));
}

/** Says each update once, unless the Manager is in front and shows it itself. */
async function tell(found: GameUpdates[]) {
    const told: string[] = JSON.parse(localStorage.getItem(TOLD_KEY) ?? "[]");
    const fresh = found.flatMap(({ game, mods }) =>
        mods
            .map(mod => ({ game, mod, key: `${game.id}/${mod.id}/${mod.version}` }))
            .filter(({ key }) => !told.includes(key))
    );
    if (!fresh.length) return;
    localStorage.setItem(TOLD_KEY, JSON.stringify([...told, ...fresh.map(({ key }) => key)].slice(-200)));
    if (document.hasFocus() || !get(updateNotices)) return;
    const [{ game, mod }] = fresh;
    const where = [...new Set(fresh.map(({ game }) => game.name))];
    const [title, text] =
        fresh.length === 1
            ? [
                  `${mod.name} ${mod.version} is out`,
                  `You have ${mod.installed}. Open the Manager to update ${game.name}.`
              ]
            : [`${fresh.length} mod updates`, `${listed(fresh.map(({ mod }) => mod.name))}, for ${listed(where)}.`];
    try {
        await invoke("show_notice", { title, text });
    } catch (error) {
        console.warn("Could not show a notification", error);
    }
}

/** Keeps looking while the Manager is open. */
export function watchUpdates(): () => void {
    const lookAfter = (pause: number) => {
        if (get(gamesReady) && Date.now() - get(checkedAt) >= pause) void checkUpdates();
    };
    const timer = setInterval(() => lookAfter(EVERY), 60_000);
    const onFocus = () => lookAfter(AFTER_A_BREAK);
    window.addEventListener("focus", onFocus);
    // The first look, and one at another channel's stores.
    const stop = derived([gamesReady, storeChannel, modstokeRoot], values => values).subscribe(([ready]) => {
        if (ready) void checkUpdates();
    });
    return () => {
        clearInterval(timer);
        window.removeEventListener("focus", onFocus);
        stop();
    };
}
