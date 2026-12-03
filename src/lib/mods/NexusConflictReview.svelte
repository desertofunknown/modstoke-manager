<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import type { InstalledInventoryEntry } from "./modInventory";
    import NexusConflictEntry from "./NexusConflictEntry.svelte";
    import { conflictGroupSummary, inventoryEntryKey, type LocalConflict } from "./nexusConflicts";

    export let conflicts: LocalConflict[];
    // Installed entries that sit in any conflict group.
    export let entryCount: number;
    // Key of the entry whose enabled state is being saved, if any.
    export let savingKey: string | null = null;

    const dispatch = createEventDispatcher<{
        showInstalled: void;
        toggle: InstalledInventoryEntry;
        details: InstalledInventoryEntry;
        openFolder: InstalledInventoryEntry;
    }>();
</script>

<div class="conflict-review" aria-live="polite">
    <div class="conflict-review-head">
        <div>
            <span class="detail-section-title">Conflict Review</span>
            <p>
                {conflicts.length} duplicate deployment {conflicts.length === 1 ? "group" : "groups"} detected across
                {entryCount} installed entries.
            </p>
        </div>
        <button on:click={() => dispatch("showInstalled")}>Show All Installed</button>
    </div>
    <div class="conflict-group-list">
        {#each conflicts as conflict (conflict.key)}
            <section class="conflict-group">
                <div class="conflict-group-title">
                    <span>{conflict.label}</span>
                    <small>{conflictGroupSummary(conflict)}</small>
                </div>
                {#each conflict.entries as entry (inventoryEntryKey(entry))}
                    <NexusConflictEntry
                        {entry}
                        saving={savingKey === inventoryEntryKey(entry)}
                        on:toggle={() => dispatch("toggle", entry)}
                        on:details={() => dispatch("details", entry)}
                        on:openFolder={() => dispatch("openFolder", entry)}
                    />
                {/each}
            </section>
        {/each}
    </div>
</div>

<style>
    .conflict-review {
        background: #211e1a;
        border: 1px solid #685438;
        border-radius: 8px;
        box-sizing: border-box;
        display: flex;
        flex: 0 1 auto;
        flex-direction: column;
        gap: 10px;
        max-height: 200px;
        min-height: 0;
        padding: 12px;
    }

    .conflict-review-head,
    .conflict-group-title {
        align-items: center;
        display: flex;
        gap: 12px;
        justify-content: space-between;
        min-width: 0;
    }

    .detail-section-title {
        color: #e1e5ed;
        font-size: 13px;
        font-weight: 600;
        letter-spacing: 0;
        line-height: 1.5;
    }

    .conflict-review-head p {
        color: #9da6b6;
        font-size: 12px;
        line-height: 1.5;
        margin: 4px 0 0;
    }

    .conflict-review-head button {
        flex: 0 0 auto;
    }

    .conflict-group-list {
        display: flex;
        flex-direction: column;
        gap: 10px;
        min-height: 0;
        overflow-y: auto;
    }

    .conflict-group {
        border-top: 1px solid #39362f;
        display: grid;
        gap: 8px;
        padding: 8px 0 0;
    }

    .conflict-group-title span {
        color: #d8dde6;
        font-size: 12px;
        font-weight: 550;
    }

    .conflict-group-title small {
        color: #9da6b6;
        font-size: 11px;
    }

    .conflict-group-title span,
    .conflict-group-title small {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }
</style>
