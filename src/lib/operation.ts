import * as dialog from "./dialog";
import { get } from "svelte/store";
import { errorMessage } from "./format";
import { processing, processName, processProgress } from "./store";

/** Runs one change behind the progress overlay and shows why when it fails. Returns whether it worked. */
export async function runOperation(title: string, progress: string, change: () => Promise<unknown>): Promise<boolean> {
    if (get(processing)) return false;
    processing.set(true);
    processName.set(progress);
    processProgress.set(0);
    let failure = "";
    try {
        await change();
    } catch (error) {
        failure = errorMessage(error);
    } finally {
        processing.set(false);
        processName.set("");
        processProgress.set(0);
    }
    if (failure) await dialog.message(failure, { title, kind: "error" });
    return !failure;
}
