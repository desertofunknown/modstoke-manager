import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { derived, get, writable } from "svelte/store";
import { installationProfiles } from "./installationProfiles";

export type GameId = "sons" | "rounds" | "gps5" | "gps5-2026" | "gps5-2027";

export type Game = {
    id: GameId;
    name: string;
    /** What the switch between the editions of Geo-Political Simulator 5 calls this one. */
    edition?: string;
    appId: number;
    executable: string;
    /** What loads this game's mods. */
    loader: string;
    accent: string;
    /** Where the hero picture's subject is, for narrow crops. */
    focus: string;
    /** The square of Steam's artwork the rail shows: file, centre and width as shares of the picture's width and height. */
    tile: { art: Art; x: number; y: number; width: number; ratio: number };
    publisher: string;
    /** The empty edges around the logo in Steam's picture of it: top, right, bottom, left. */
    logoEdges: string;
};

type Art = "cover.jpg" | "hero.jpg" | "header.jpg" | "logo.png";

export type GameState = {
    id: GameId;
    executable: string | null;
    folder: string | null;
    fromSteam: boolean;
    size: number | null;
    lastPlayed: number | null;
    updateWaiting: boolean;
    /** How much of a game that isn't there yet Steam has downloaded, in percent. */
    downloading: number | null;
    /** It isn't on this PC, and the player's Steam library has it. */
    inLibrary: boolean;
    running: boolean;
    /** What the game's version is called. Null for one that no known loader is for. */
    version: string | null;
    loader: string | null;
    mods: { on: number; total: number } | null;
    home: string | null;
    art: Art[];
    artRevision: string;
    problem: string | null;
};

export const GAMES: Game[] = [
    {
        id: "sons",
        name: "Sons of the Forest",
        appId: 1326470,
        publisher: "Endnight Games",
        executable: "SonsOfTheForest.exe",
        loader: "Modstoke Loader",
        accent: "#eeb66b",
        focus: "50% 40%",
        tile: { art: "cover.jpg", x: 0.52, y: 0.258, width: 0.76, ratio: 1.5 },
        logoEdges: "1.9% 11.6% 1.4% 18.4%"
    },
    {
        id: "rounds",
        name: "ROUNDS",
        appId: 1557740,
        publisher: "Landfall",
        executable: "ROUNDS.exe",
        loader: "BepInEx",
        accent: "#ffd21f",
        focus: "20% 45%",
        tile: { art: "hero.jpg", x: 0.195, y: 0.48, width: 0.29, ratio: 0.323 },
        logoEdges: "9.7% 0% 56.9% 0.6%"
    },
    {
        id: "gps5",
        name: "Geo-Political Simulator 5",
        edition: "GPS5",
        appId: 3107770,
        publisher: "Eversim",
        executable: "_start.exe",
        loader: "Modstoke Loader",
        accent: "#6cc4ff",
        focus: "72% 60%",
        tile: { art: "logo.png", x: 0.17, y: 0.72, width: 0.2, ratio: 0.5625 },
        logoEdges: "12.8% 2.8% 12.8% 4.2%"
    },
    {
        id: "gps5-2026",
        name: "Geo-Political Simulator 2026 Edition",
        edition: "2026",
        appId: 4021780,
        publisher: "Eversim",
        executable: "_start.exe",
        loader: "Modstoke Loader",
        accent: "#5fd3c4",
        focus: "84% 60%",
        tile: { art: "hero.jpg", x: 0.305, y: 0.52, width: 0.15, ratio: 0.323 },
        logoEdges: "13.9% 3.4% 2.5% 13.4%"
    },
    {
        id: "gps5-2027",
        name: "Geo-Political Simulator 2027 Edition",
        edition: "2027",
        appId: 5218850,
        publisher: "Eversim",
        executable: "_start.exe",
        loader: "Modstoke Loader",
        accent: "#a9b4ff",
        focus: "38% 40%",
        tile: { art: "hero.jpg", x: 0.44, y: 0.28, width: 0.18, ratio: 0.323 },
        logoEdges: "4.4% 6.6% 13.3% 10.6%"
    }
];

/** Geo-Political Simulator 5 and its yearly editions, which are games of their own and share one workspace. */
export const EDITIONS = GAMES.filter(game => game.edition);

/** What the window shows: the library, the Manager's own settings, or a game's workspace. */
export type Place = "library" | "settings" | GameId;

const PLACE_KEY = "modstoke-place";
const RECENT_KEY = "modstoke-recent-game";
const EDITION_KEY = "modstoke-gps5-edition";

export const findGame = (id: string | null) => GAMES.find(game => game.id === id);

export const place = writable<Place>(findGame(localStorage.getItem(PLACE_KEY))?.id ?? "library");
/** The game whose workspace was open last, which the library puts first. */
export const recentGame = writable<GameId | null>(findGame(localStorage.getItem(RECENT_KEY))?.id ?? null);
const lastEdition = writable<GameId | null>(findGame(localStorage.getItem(EDITION_KEY))?.id ?? null);
place.subscribe(value => {
    if (value === "settings") return;
    localStorage.setItem(PLACE_KEY, value);
    if (value === "library") return;
    localStorage.setItem(RECENT_KEY, value);
    recentGame.set(value);
    if (!findGame(value)?.edition) return;
    localStorage.setItem(EDITION_KEY, value);
    lastEdition.set(value);
});

/** The page each workspace was left on. */
export const pages = writable<Partial<Record<GameId, string>>>({});

export const games = writable<Partial<Record<GameId, GameState>>>({});
/** The edition its workspace opens with: the one that's open or was last, or else the newest one that's there. */
export const openEdition = derived([games, place, lastEdition], ([states, here, last]) => {
    const edition = EDITIONS.find(game => game.id === here);
    if (edition) return edition.id;
    const installed = EDITIONS.map(game => game.id).filter(id => states[id]?.executable);
    return installed.find(id => id === last) ?? installed.at(-1);
});
export const gamesError = writable("");
export const gamesReady = writable(false);

let reading: Promise<void> | null = null;
let readAgain = false;

/** Looks for the games again. Calls while one look is under way share the next one. */
export function refreshGames(): Promise<void> {
    if (reading) {
        readAgain = true;
        return reading;
    }
    reading = (async () => {
        do {
            readAgain = false;
            try {
                const found = await invoke<GameState[]>("read_games");
                games.set(Object.fromEntries(found.map(state => [state.id, state])));
                gamesError.set("");
            } catch (error) {
                gamesError.set(String(error));
            }
        } while (readAgain);
        gamesReady.set(true);
        reading = null;
    })();
    return reading;
}

async function refreshRunning() {
    const states = Object.values(get(games));
    if (states.some(state => state.downloading !== null)) return refreshGames();
    const known = states.filter(state => state.executable);
    if (!known.length) return;
    const executables = Object.fromEntries(known.map(state => [state.id, state.executable]));
    const running = await invoke<string[]>("read_running_games", { executables });
    if (known.some(state => running.includes(state.id) !== state.running)) await refreshGames();
}

/** Keeps the list current: games open, close and get installed outside the Manager. */
export function watchGames(): () => void {
    const timer = setInterval(() => {
        if (!document.hidden) refreshRunning().catch(error => console.warn("Could not check for running games", error));
    }, 3000);
    const onFocus = () => void refreshGames();
    window.addEventListener("focus", onFocus);
    // Sons of the Forest is found through its own list of installations.
    const stop = installationProfiles.subscribe(() => void refreshGames());
    return () => {
        clearInterval(timer);
        window.removeEventListener("focus", onFocus);
        stop();
    };
}

/** A picture from Steam's own copy of the game's artwork, none when Steam has no such file. */
export function artwork(state: GameState | undefined, file: Art): string | null {
    if (!state?.art.includes(file)) return null;
    return `${convertFileSrc(`${state.id}/${file}`, "gameart")}?v=${state.artRevision}`;
}

export function playedAgo(seconds: number): string {
    const start = (time: Date) => new Date(time.getFullYear(), time.getMonth(), time.getDate()).getTime();
    const played = new Date(seconds * 1000);
    const days = Math.round((start(new Date()) - start(played)) / 86_400_000);
    if (days <= 0) return "Played today";
    if (days === 1) return "Played yesterday";
    if (days < 30) return `Played ${days} days ago`;
    return `Played ${played.toLocaleDateString("en", { day: "numeric", month: "long", year: "numeric" })}`;
}

/** Where a game is that isn't on this PC. */
export function missingText(state: GameState | undefined): string {
    if (state && state.downloading !== null) return `Downloading in Steam, ${state.downloading} %`;
    return state?.inLibrary ? "In your Steam library" : "Not found on this PC";
}

export function modsText(state: GameState): string {
    if (!state.mods) return "No mod loader yet";
    const { on, total } = state.mods;
    if (total === 0) return "No mods yet";
    return on === total ? `${on} ${on === 1 ? "mod" : "mods"} on` : `${on} of ${total} mods on`;
}
