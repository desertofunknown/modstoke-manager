<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import LucideRefreshCw from "~icons/lucide/refresh-cw";
    import type { NexusView } from "./nexus";
    import { viewLabel, type CatalogMode } from "./nexusCatalog";

    export let mode: CatalogMode;
    export let view: NexusView;
    export let installedCount: number;
    export let refreshLabel: string;
    export let refreshTitle: string;
    export let refreshDisabled = false;

    const dispatch = createEventDispatcher<{ view: NexusView; refresh: void }>();

    const views: NexusView[] = ["all", "trending", "latest_added", "latest_updated"];
</script>

<div class="catalog-toolbar">
    <div class="catalog-mode-buttons">
        <button class:cat-btn-selected={mode === "online"} on:click={() => (mode = "online")}>Discover</button>
        <button class:cat-btn-selected={mode === "installed"} on:click={() => (mode = "installed")}>
            Installed ({installedCount})
        </button>
    </div>
    <div class="view-buttons" class:feed-hidden={mode === "installed"}>
        {#each views as option (option)}
            <button class="cat-btn" class:cat-btn-selected={view === option} on:click={() => dispatch("view", option)}>
                {viewLabel(option)}
            </button>
        {/each}
    </div>
    <button class="refresh-btn" disabled={refreshDisabled} title={refreshTitle} on:click={() => dispatch("refresh")}>
        <LucideRefreshCw aria-hidden="true" />
        {refreshLabel}
    </button>
</div>

<style>
    .catalog-toolbar {
        align-items: center;
        display: flex;
        flex: 0 0 auto;
        flex-wrap: wrap;
        gap: 10px;
        justify-content: space-between;
        min-width: 0;
    }

    .catalog-mode-buttons {
        align-items: center;
        background: #101217;
        border: 1px solid #303641;
        border-radius: 8px;
        display: flex;
        gap: 3px;
        min-width: 0;
        padding: 3px;
    }

    .catalog-toolbar .catalog-mode-buttons button {
        background: transparent;
        border-color: transparent;
        min-height: 30px;
        padding: 5px 12px;
        white-space: nowrap;
    }

    .catalog-toolbar .catalog-mode-buttons .cat-btn-selected {
        background: #2e2a24;
        border-color: #6d583c;
        color: #f0be7a;
    }

    .view-buttons {
        align-items: center;
        display: flex;
        flex: 1 1 auto;
        gap: 2px;
        justify-content: flex-end;
        min-width: 0;
    }

    .catalog-toolbar .view-buttons .cat-btn {
        background: transparent;
        border-color: transparent;
        border-radius: 6px;
        color: #9da6b6;
        padding: 6px 8px;
    }

    .catalog-toolbar .view-buttons .cat-btn-selected {
        background: #272a30;
        color: #eeb66b;
    }

    .feed-hidden {
        pointer-events: none;
        visibility: hidden;
    }

    .refresh-btn {
        align-items: center;
        display: flex;
        gap: 6px;
        white-space: nowrap;
    }

    .refresh-btn :global(svg) {
        flex: 0 0 auto;
        height: 14px;
        width: 14px;
    }

    /* Inside the All stores preview the toolbar stays hidden until its controls are expanded. */
    :global(.nexus-embedded-store-preview) .catalog-toolbar {
        display: none;
    }

    :global(.nexus-embedded-store-preview.nexus-embedded-controls-expanded) .catalog-toolbar {
        display: flex;
    }

    @media (max-width: 1120px) {
        .catalog-toolbar {
            gap: 8px;
        }

        .catalog-toolbar .catalog-mode-buttons button {
            padding: 5px 9px;
        }

        .catalog-toolbar .view-buttons .cat-btn {
            font-size: 11px;
            padding: 6px;
        }
    }

    @media (max-width: 860px) {
        .view-buttons {
            flex-basis: 100%;
            justify-content: flex-start;
            order: 3;
        }

        .feed-hidden {
            display: none;
        }
    }
</style>
