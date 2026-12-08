<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import type { InstalledInventoryEntry } from "./modInventory";
    import NexusCardFrame from "./NexusCardFrame.svelte";
    import { loaderTypeLabel, type CardFact } from "./nexusCatalog";
    import type { LocalConflict } from "./nexusConflicts";
    import type { UpdateVerdict } from "./nexusVersions";

    export let entry: InstalledInventoryEntry;
    // The mod's Nexus id when the install is known to come from Nexus; the Nexus buttons need it.
    export let nexusModId: number | null;
    export let verdict: UpdateVerdict;
    export let conflict: LocalConflict | null;
    export let tracked = false;
    export let savingTrack = false;
    export let endorsed = false;
    export let endorsing = false;

    const dispatch = createEventDispatcher<{
        toggle: boolean;
        openFolder: void;
        track: void;
        endorse: void;
        details: void;
        openPage: void;
        reviewConflict: void;
    }>();

    let facts: CardFact[];
    $: facts = [
        { label: "Version", value: entry.version ?? "-" },
        { label: "Update", value: verdict.label, tone: verdict.tone, title: verdict.reason },
        { label: "Location", value: entry.expectedLocation },
        { label: "State", value: entry.enabled ? "Enabled" : "Disabled" },
        { label: "Store", value: entry.store }
    ];
    $: location = entry.vortexPackage
        ? `Vortex package: ${entry.vortexPackage}`
        : entry.packagePath || (entry.assemblyPath ?? "No package path was detected.");
    $: status = conflict
        ? `Conflict: ${conflict.entries.length} matching installs`
        : entry.installSource === "vortex"
          ? "Managed by Vortex deployment metadata"
          : "Managed by Modstoke Manager";
</script>

<NexusCardFrame
    kind="installed"
    name={entry.name}
    description={location}
    {facts}
    install={entry}
    marked={entry.enabled}
    hasConflict={!!conflict}
    {status}
    on:toggle
>
    {#snippet media()}
        <div class="inventory-icon">
            <span>{entry.loaderType === "bepinex-plugin" ? "BEP" : "RED"}</span>
        </div>
    {/snippet}

    {#snippet byline()}
        {loaderTypeLabel(entry)} · {entry.author ?? "Unknown author"}
    {/snippet}

    {#snippet actions()}
        <button on:click={() => dispatch("openFolder")}>Open Folder</button>
        {#if nexusModId}
            <button class="track-btn" disabled={savingTrack} on:click={() => dispatch("track")}>
                {savingTrack ? "Saving..." : tracked ? "Tracked" : "Track"}
            </button>
            {#if endorsed}
                <button class="endorsed-btn" disabled>Endorsed</button>
            {:else}
                <button class="endorse-btn" disabled={endorsing} on:click={() => dispatch("endorse")}>
                    {endorsing ? "Endorsing..." : "Endorse"}
                </button>
            {/if}
            <button class="row-detail-btn" on:click={() => dispatch("details")}>Details</button>
            <button on:click={() => dispatch("openPage")}>Nexus Page</button>
        {/if}
        {#if conflict}
            <button class="conflict-review-btn" on:click={() => dispatch("reviewConflict")}>Review Conflict</button>
        {/if}
    {/snippet}
</NexusCardFrame>

<style>
    .inventory-icon {
        align-items: center;
        background: #242a34;
        border: 1px solid #383f4c;
        border-radius: 8px;
        color: #a5afbd;
        display: flex;
        font-size: 13px;
        font-weight: 650;
        height: 60px;
        justify-content: center;
        letter-spacing: 0.02em;
    }
</style>
