import { writable, get } from "svelte/store";
import * as path from "@tauri-apps/api/path";

export const gameExePath = writable("");
// Where Modstoke's files are for the selected player installation: its game folder, or the Modstoke home they were
// moved into. Empty until an installation is selected.
export const modstokeRoot = writable("");
export const isPathValid = writable(false);
export const isDotnetInstalled = writable(false);

export const processing = writable(false);
export const processName = writable("");
export const processProgress = writable(0);

// The Modstoke store channel: what the store card installs from, and what the Manager updates itself from.
export const storeChannel = writable(localStorage.getItem("modstoke-store-channel") ?? "stable");
storeChannel.subscribe(channel => localStorage.setItem("modstoke-store-channel", channel));

/** Where the selected player installation's mods and Modstoke Loader are installed. */
export async function getDirectoryPath(): Promise<string> {
    const root = get(modstokeRoot);
    if (root) return root;
    return await path.dirname(get(gameExePath));
}

/** The folder with the game's executable, which Steam manages. */
export async function getGameFolder(): Promise<string> {
    return await path.dirname(get(gameExePath));
}
