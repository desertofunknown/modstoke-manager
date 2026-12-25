import { invoke } from "@tauri-apps/api/core";
import * as dialog from "./dialog";
import { get, writable } from "svelte/store";
import { findGame, games, type GameId } from "./games";
import { selectedInstallation, type InspectedInstallation } from "./installationProfiles";
import {
    ensureLatestOpenAcaiLoader,
    getInstalledLoaderVersion,
    storeLoaderChannel
} from "./installers/openAcaiLoaderUpdater";
import { runOperation } from "./operation";
import { gameExePath, isPathValid, processName } from "./store";

/** The game that was started and has no window yet. */
export const starting = writable<GameId | null>(null);
let startTimer: ReturnType<typeof setTimeout>;

games.subscribe(states => {
    const id = get(starting);
    if (id && states[id]?.running) starting.set(null);
});

export async function launch(id: GameId, mods = true): Promise<void> {
    const { name, edition } = findGame(id)!;
    const startEdition = () => invoke("launch_gps5", { game: id, mods });
    const start = id === "sons" ? launchSons : edition ? startEdition : () => invoke("launch_rounds", { mods });
    let started = true;
    const worked = await runOperation(`Start ${name}`, `Starting ${name}...`, async () => {
        started = (await start()) !== false;
    });
    if (!worked || !started) return;
    starting.set(id);
    clearTimeout(startTimer);
    // Steam may ask something first, or not start the game at all.
    startTimer = setTimeout(() => starting.set(null), 45_000);
}

async function launchSons(): Promise<boolean> {
    const installation = get(selectedInstallation);
    const executable = get(gameExePath);
    if (!get(isPathValid) || installation?.target.kind !== "player" || !installation.available || !installation.root)
        throw new Error("Choose your Sons of the Forest installation on the Overview page first.");
    processName.set("Preparing Sons of the Forest...");
    const steamExecutable = await invoke<string | null>("get_steam_path");
    const steamInstallation = steamExecutable
        ? await invoke<InspectedInstallation>("inspect_installation_target", { executable: steamExecutable })
        : null;
    if (!steamInstallation?.available || steamInstallation.target.id !== installation.target.id) {
        await dialog.message(
            "Steam does not point to this installation. Open its folder to launch this copy through your usual launcher.",
            { title: "Selected installation", kind: "info" }
        );
        return false;
    }
    await invoke("check_player_launch_ready", { gameRoot: installation.root });
    if ((await getInstalledLoaderVersion()) && !(await storeLoaderChannel())) await ensureLatestOpenAcaiLoader(true);

    const unchanged = () => {
        const selected = get(selectedInstallation);
        return (
            get(isPathValid) &&
            get(gameExePath) === executable &&
            selected?.target.id === installation.target.id &&
            selected.root === installation.root
        );
    };
    if (!unchanged()) return false;
    await invoke("check_player_launch_ready", { gameRoot: installation.root });
    if (!unchanged()) return false;
    // A game whose Modstoke moved into its own folder starts through that folder's runner; Steam's Play button would
    // start it without mods.
    if (installation.home) {
        processName.set("Starting Sons of the Forest with Modstoke...");
        await invoke("launch_game_from_home", { executable, installationId: installation.target.id });
    } else {
        await invoke("launch_game_through_steam");
    }
    return true;
}
