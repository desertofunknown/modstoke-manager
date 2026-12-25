import { invoke } from "@tauri-apps/api/core";
import type { GameId } from "../games";
import type { LoaderConsoleRead, LoaderConsoleSnapshot } from "../server/loaderConsole";

export type { LoaderConsoleCommand as Command, LoaderConsoleSnapshot as Snapshot } from "../server/loaderConsole";

/** What the running game's console has written since an entry, or why there is no console. */
export function readConsole(id: GameId, after: number | null): Promise<LoaderConsoleRead> {
    return invoke("read_game_console", { id, after });
}

export function sendCommand(
    id: GameId,
    processId: number,
    command: string,
    args: string,
    confirmed: boolean,
    after: number
): Promise<LoaderConsoleSnapshot> {
    return invoke("submit_game_command", { id, processId, command, arguments: args, confirmed, after });
}
