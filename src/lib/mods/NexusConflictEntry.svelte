<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import { describeInstallSource, type InstalledInventoryEntry } from "./modInventory";
    import { loaderTypeLabel } from "./nexusCatalog";
    import { conflictEntryPath, numericNexusId } from "./nexusConflicts";

    export let entry: InstalledInventoryEntry;
    export let saving = false;
    // The detail window is narrow, so the actions go under the entry there.
    export let stacked = false;

    const dispatch = createEventDispatcher<{ toggle: void; details: void; openFolder: void }>();

    $: managedByVortex = entry.installSource === "vortex";
    $: toggleLabel = saving ? "Saving..." : managedByVortex ? "Use Vortex" : entry.enabled ? "Disable" : "Enable";
</script>

<div class="conflict-entry" class:stacked>
    <div class="conflict-entry-main">
        <span>{entry.name}</span>
        <small>
            {describeInstallSource(entry)} · {loaderTypeLabel(entry)} · {entry.expectedLocation}
            · {entry.enabled ? "Enabled" : "Disabled"}
        </small>
        <small>{conflictEntryPath(entry)}</small>
    </div>
    <div class="conflict-entry-actions">
        <span>{entry.version ?? "-"}</span>
        <button
            class:disable-action={entry.enabled}
            disabled={managedByVortex || saving}
            on:click={() => dispatch("toggle")}
        >
            {toggleLabel}
        </button>
        {#if numericNexusId(entry.nexusModId)}
            <button on:click={() => dispatch("details")}>Details</button>
        {/if}
        <button on:click={() => dispatch("openFolder")}>Open Folder</button>
    </div>
</div>

<style>
    .conflict-entry {
        align-items: center;
        border-top: 1px solid #ffffff0a;
        display: flex;
        gap: 12px;
        justify-content: space-between;
        min-width: 0;
        padding-top: 8px;
    }

    .conflict-entry-main {
        display: flex;
        flex: 1 1 auto;
        flex-direction: column;
        gap: 3px;
        min-width: 0;
    }

    .conflict-entry-main span {
        color: #d8dde6;
        font-size: 12px;
        font-weight: 550;
    }

    .conflict-entry small {
        color: #9da6b6;
        font-size: 11px;
    }

    .conflict-entry-main span,
    .conflict-entry-main small {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .conflict-entry-actions {
        align-items: center;
        display: flex;
        flex: 0 0 auto;
        gap: 8px;
    }

    .conflict-entry-actions span {
        color: #eeb66b;
        font-size: 11px;
    }

    .conflict-entry-actions .disable-action {
        color: #efa6a2;
    }

    .stacked {
        align-items: stretch;
        flex-direction: column;
        gap: 0.45em;
    }

    .stacked .conflict-entry-actions {
        flex-wrap: wrap;
        width: 100%;
    }

    .stacked .conflict-entry-actions span {
        flex: 1 1 4.5em;
        max-width: none;
    }

    .stacked .conflict-entry-actions button {
        flex: 1 1 8em;
        min-width: 0;
    }
</style>
