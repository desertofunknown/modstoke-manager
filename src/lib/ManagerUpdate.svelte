<script lang="ts">
    import { onDestroy } from "svelte";
    import { Channel, invoke } from "@tauri-apps/api/core";
    import * as dialog from "./dialog";
    import { questions } from "./dialog";
    import { formatSizeKb } from "./format";
    import { processing, processName, processProgress, storeChannel } from "./store";

    // What check_manager_update reports.
    type ManagerUpdate = {
        version: string;
        published: string;
        notes: string;
        kind: "setup" | "portable";
        size: number;
        sha256: string;
    };

    let update: ManagerUpdate | null = null;
    let channel = "";
    let destroyed = false;
    onDestroy(() => (destroyed = true));

    // Once at startup and again when the store channel changes.
    $: void check($storeChannel);

    async function check(next: string) {
        channel = next;
        update = null;
        try {
            const found = await invoke<ManagerUpdate | null>("check_manager_update", { channel: next });
            if (!destroyed && channel === next) update = found;
        } catch (error) {
            // No network or a broken release only means no update is offered this time.
            console.warn("Could not check for a Manager update", error);
        }
    }

    async function install() {
        if (!update || $processing) return;
        const offered = update;
        const notes = offered.notes ? `\n\n${offered.notes}` : "";
        const sure = await dialog.ask(
            `Modstoke Manager ${offered.version} is ready (${formatSizeKb(offered.size / 1024)}). The Manager closes, updates and opens again.${notes}`,
            { title: "Update Modstoke Manager", kind: "info", okLabel: "Update", cancelLabel: "Not now" }
        );
        if (!sure || $processing) return;
        processing.set(true);
        processName.set(`Downloading Modstoke Manager ${offered.version}...`);
        processProgress.set(0);
        const onProgress = new Channel<{ received: number; total: number | null }>();
        onProgress.onmessage = ({ received, total }) => {
            processProgress.set(total ? Math.min(100, (received / total) * 100) : 0);
            if (total && received >= total) processName.set(`Starting Modstoke Manager ${offered.version}...`);
        };
        try {
            // When it works the Manager closes before this returns.
            await invoke("update_manager", { channel, sha256: offered.sha256, onProgress });
        } catch (error) {
            await dialog.message(`${error}`, { title: "Modstoke Manager update", kind: "error" });
        } finally {
            processing.set(false);
            processName.set("");
            processProgress.set(0);
        }
    }
</script>

{#if update}
    <div class="manager-update">
        <span>Manager {update.version} is ready</span>
        <button type="button" disabled={$processing || $questions.length > 0} on:click={install}>Update</button>
    </div>
{/if}

<style>
    .manager-update {
        display: flex;
        align-items: center;
        gap: 10px;
        margin-right: 8px;
        padding: 3px 3px 3px 11px;
        border: 1px solid color-mix(in srgb, var(--accent) 34%, transparent);
        border-radius: 999px;
        background: color-mix(in srgb, var(--accent) 12%, transparent);
        color: var(--accent);
        font-size: 11px;
        font-weight: 600;
        white-space: nowrap;
    }
    button {
        min-height: 0;
        margin: 0;
        padding: 3px 11px;
        border: none;
        border-radius: 999px;
        background: var(--accent);
        color: var(--on-accent);
        font-size: 11px;
        font-weight: 650;
    }
    button:hover:not(:disabled) {
        background: color-mix(in srgb, var(--accent) 86%, white);
    }
    button:disabled {
        opacity: 0.45;
    }
    button:focus-visible {
        outline: 2px solid var(--accent);
        outline-offset: 2px;
    }
</style>
