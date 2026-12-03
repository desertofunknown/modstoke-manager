<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import type {
        CatalogMode,
        FilterCountOption,
        InstalledSortMode,
        InstallFilter,
        ModTypeFilter,
        NexusSortMode
    } from "./nexusCatalog";

    export let mode: CatalogMode;
    export let showSearch = true;
    export let searchTerm = "";
    export let category: string;
    export let installFilter: InstallFilter;
    export let modType: ModTypeFilter;
    export let nexusSort: NexusSortMode;
    export let installedSort: InstalledSortMode;
    export let categoryOptions: FilterCountOption[];
    export let installOptions: FilterCountOption<InstallFilter>[];
    export let modTypeOptions: FilterCountOption<ModTypeFilter>[];
    export let canClear = false;

    const dispatch = createEventDispatcher<{ search: string; clear: void }>();
</script>

<div class="nexus-filter-row">
    {#if showSearch}
        <input
            class="generic-input key-input"
            value={searchTerm}
            on:input={event => dispatch("search", event.currentTarget.value)}
            placeholder="Search Nexus mods…"
            aria-label="Search Nexus mods"
        />
    {/if}
    <select
        bind:value={category}
        disabled={mode === "installed"}
        title={mode === "installed"
            ? "Category filters apply to the online Nexus catalog."
            : "Filter online Nexus mods by category."}
        aria-label="Filter by Nexus category"
    >
        {#each categoryOptions as option (option.value)}
            <option value={option.value}>{option.label}</option>
        {/each}
    </select>
    <select bind:value={installFilter} aria-label="Filter by installation state">
        {#each installOptions as option (option.value)}
            <option value={option.value}>{option.label}</option>
        {/each}
    </select>
    <select bind:value={modType} aria-label="Filter by mod type">
        {#each modTypeOptions as option (option.value)}
            <option value={option.value}>{option.label}</option>
        {/each}
    </select>
    {#if mode === "online"}
        <select bind:value={nexusSort} aria-label="Sort Nexus mods">
            <option value="attention">Sort: attention</option>
            <option value="updated">Sort: updated</option>
            <option value="downloads">Sort: downloads</option>
            <option value="endorsements">Sort: endorsements</option>
            <option value="name">Sort: name</option>
            <option value="version">Sort: version</option>
        </select>
    {:else}
        <select bind:value={installedSort} aria-label="Sort installed mods">
            <option value="attention">Sort: attention</option>
            <option value="name">Sort: name</option>
            <option value="source">Sort: source</option>
            <option value="location">Sort: location</option>
            <option value="state">Sort: state</option>
            <option value="version">Sort: version</option>
        </select>
    {/if}
    <button disabled={!canClear} on:click={() => dispatch("clear")}>Clear</button>
</div>

<style>
    .nexus-filter-row {
        display: grid;
        flex: 0 0 auto;
        gap: 7px;
        grid-template-columns: repeat(4, minmax(0, 1fr)) auto;
        min-width: 0;
        width: 100%;
    }

    .key-input {
        margin: 0;
        min-width: 0;
        text-align: left;
        width: 100%;
    }

    .nexus-filter-row .key-input {
        grid-column: 1 / -1;
    }

    .nexus-filter-row select,
    .nexus-filter-row .key-input {
        background: #15181e;
        border: 1px solid #343a45;
        border-radius: 7px;
        box-sizing: border-box;
        color: #cad1dc;
        font-family: inherit;
        font-size: 12px;
        font-weight: 400;
        height: 34px;
        line-height: 1.4;
        max-width: none;
        min-width: 0;
        padding: 6px 9px;
        text-transform: none;
        width: 100%;
    }

    .nexus-filter-row select:disabled {
        cursor: not-allowed;
        opacity: 0.45;
    }

    .nexus-filter-row select:focus-visible,
    .nexus-filter-row .key-input:focus-visible {
        border-color: #eeb66b;
        outline: 1px solid #eeb66b;
    }

    /* Inside the All stores preview the filters stay hidden until its controls are expanded. */
    :global(.nexus-embedded-store-preview) .nexus-filter-row {
        display: none;
    }

    :global(.nexus-embedded-store-preview.nexus-embedded-controls-expanded) .nexus-filter-row {
        display: grid;
    }
</style>
