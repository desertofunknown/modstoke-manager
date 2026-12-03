<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import type { InstalledInventoryEntry } from "./modInventory";
    import NexusConflictEntry from "./NexusConflictEntry.svelte";
    import { conflictGroupSummary, inventoryEntryKey, type LocalConflict } from "./nexusConflicts";

    export let conflict: LocalConflict;
    // Key of the entry whose enabled state is being saved, if any.
    export let savingKey: string | null = null;

    const dispatch = createEventDispatcher<{
        review: void;
        toggle: InstalledInventoryEntry;
        details: InstalledInventoryEntry;
        openFolder: InstalledInventoryEntry;
    }>();
</script>

<div class="detail-conflict-box" aria-live="polite">
    <div class="detail-conflict-head">
        <div>
            <span class="detail-section-title">Local Conflict</span>
            <small>Review the duplicate deployment group before handing this file to Vortex.</small>
        </div>
        <button type="button" on:click={() => dispatch("review")}>Review Conflict</button>
        <b>{conflict.entries.length} installs</b>
    </div>
    <span class="detail-conflict-note">{conflict.label} · {conflictGroupSummary(conflict)}</span>

    <div class="detail-conflict-list">
        {#each conflict.entries as entry (inventoryEntryKey(entry))}
            <NexusConflictEntry
                {entry}
                saving={savingKey === inventoryEntryKey(entry)}
                stacked
                on:toggle={() => dispatch("toggle", entry)}
                on:details={() => dispatch("details", entry)}
                on:openFolder={() => dispatch("openFolder", entry)}
            />
        {/each}
    </div>
</div>

<style>
    .detail-conflict-box {
        background: #171a21;
        border: 1px solid rgba(253, 198, 109, 0.28);
        border-radius: 7px;
        box-sizing: border-box;
        flex: 0 0 auto;
        max-height: clamp(135px, 20vh, 230px);
        min-height: 0;
        order: 7;
        overflow: hidden;
        padding: 14px;
    }

    .detail-section-title {
        color: #e1e5ed;
        font-size: 13px;
        font-weight: 600;
        letter-spacing: 0;
        line-height: 1.5;
    }

    .detail-conflict-head {
        align-items: center;
        display: flex;
        gap: 0.65em;
        justify-content: space-between;
        min-width: 0;
    }

    .detail-conflict-head > div {
        display: flex;
        flex: 1 1 auto;
        flex-direction: column;
        gap: 0.16em;
        min-width: 0;
    }

    .detail-conflict-head small {
        color: #9aa5af;
        font-size: 11px;
        font-weight: 500;
        line-height: 1.22;
    }

    .detail-conflict-head b {
        background: rgba(255, 255, 255, 0.06);
        border: 1px solid rgba(255, 255, 255, 0.1);
        color: #eeb66b;
        flex: 0 0 auto;
        font-size: 11px;
        font-weight: 600;
        padding: 0.2em 0.5em;
        text-transform: none;
    }

    .detail-conflict-note {
        color: #9aa5af;
        display: block;
        font-size: 12px;
        font-weight: 500;
        margin-top: 0.45em;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .detail-conflict-list {
        display: flex;
        flex-direction: column;
        gap: 0.45em;
        margin-top: 0.5em;
        max-height: calc(clamp(135px, 20vh, 230px) - 4.5em);
        min-height: 0;
        overflow-y: auto;
        padding-right: 0.2em;
    }
</style>
