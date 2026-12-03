<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import LucideChevronDown from "~icons/lucide/chevron-down";
    import LucideX from "~icons/lucide/x";
    import type { NexusMod } from "./nexus";
    import { nexusCategorySourceBadge, nexusCategorySourceTitle } from "./nexusCatalog";
    import type { NexusSurfaceLink, NexusSurfaceTab } from "./nexusDetailSections";

    // The catalog row, shown until the mod's full details arrive and for anything they leave out.
    export let mod: NexusMod;
    export let details: NexusMod | null;
    export let links: NexusSurfaceLink[];
    export let canGoBack = false;

    const dispatch = createEventDispatcher<{ back: void; close: void; openLink: NexusSurfaceTab }>();

    $: categorySource = details?.category_source ?? mod.category_source;
    $: categoryBadge = nexusCategorySourceBadge(categorySource);
</script>

<div class="detail-header">
    <div class="detail-title">
        <span class="panel-title" id="nexus-detail-title">
            {details?.name ?? mod.name}
        </span>
        <span class="panel-subtitle" title={nexusCategorySourceTitle(details ?? mod)}>
            {details?.category_name ?? mod.category_name ?? "Nexus"}
            {#if categoryBadge}
                <span class="category-source-badge" class:category-source-inferred={categorySource === "inferred"}>
                    {categoryBadge}
                </span>
            {/if}
            <span class="byline-divider">·</span>
            {details?.loader_type ?? mod.loader_type ?? "Unknown type"}
            <span class="byline-divider">·</span>
            {details?.author ?? details?.uploaded_by ?? mod.author ?? mod.uploaded_by ?? "Unknown author"}
        </span>
    </div>
    <div class="detail-header-actions">
        {#if canGoBack}
            <button on:click={() => dispatch("back")}>Back</button>
        {/if}
        <details class="detail-page-menu">
            <summary>On Nexus <LucideChevronDown aria-hidden="true" /></summary>
            <div class="detail-link-actions" aria-label="Nexus page sections">
                <span class="detail-link-heading">On Nexus Mods</span>
                {#each links as link (link.key)}
                    <button title={link.title} on:click={() => dispatch("openLink", link.key)}>
                        <span>{link.label}</span>
                        <small>{link.status}</small>
                    </button>
                {/each}
            </div>
        </details>
        <button class="close-detail" on:click={() => dispatch("close")} aria-label="Close Nexus mod details">
            <LucideX aria-hidden="true" /> Close
        </button>
    </div>
</div>

<style>
    .detail-header {
        align-items: center;
        display: flex;
        flex: 0 0 auto;
        gap: 18px;
        justify-content: space-between;
        min-width: 0;
        padding: 20px 22px 14px;
        position: relative;
        z-index: 4;
    }

    .detail-title {
        display: flex;
        flex-direction: column;
        min-width: 0;
    }

    .panel-title {
        color: #eef0f4;
        font-size: 21px;
        font-weight: 650;
        letter-spacing: -0.02em;
        line-height: 1.35;
    }

    .panel-subtitle {
        align-items: center;
        color: #9da6b6;
        display: flex;
        flex-wrap: wrap;
        font-size: 12px;
        gap: 4px;
        line-height: 1.5;
        margin-top: 5px;
    }

    .category-source-badge {
        border: 1px solid rgba(128, 219, 180, 0.45);
        border-radius: 7px;
        color: #9fdabf;
        flex: 0 0 auto;
        font-size: 12px;
        line-height: 1;
        padding: 0.14em 0.42em;
        text-transform: none;
    }

    .category-source-inferred {
        border-color: rgba(231, 190, 107, 0.52);
        color: #e7be6b;
    }

    .byline-divider {
        color: rgba(158, 176, 191, 0.62);
        flex: 0 0 auto;
    }

    .detail-header-actions {
        align-items: center;
        display: flex;
        flex: 0 0 auto;
        gap: 7px;
    }

    .detail-page-menu {
        position: relative;
    }

    .detail-page-menu > summary {
        align-items: center;
        background: #20242c;
        border: 1px solid #343a45;
        border-radius: 7px;
        color: #c9d0db;
        cursor: pointer;
        display: flex;
        font-size: 12px;
        font-weight: 550;
        gap: 7px;
        line-height: 1.4;
        list-style: none;
        min-height: 32px;
        padding: 0 10px;
    }

    .detail-page-menu > summary::-webkit-details-marker {
        display: none;
    }

    .detail-page-menu > summary:focus-visible {
        outline: 2px solid #eeb66b;
        outline-offset: 3px;
    }

    .detail-page-menu[open] > summary {
        border-color: #806441;
        color: #eeb66b;
    }

    .detail-page-menu summary :global(svg),
    .close-detail :global(svg) {
        flex: 0 0 auto;
        height: 14px;
        width: 14px;
    }

    .detail-link-actions {
        background: #20242c;
        border: 1px solid #414956;
        border-radius: 10px;
        box-shadow: 0 12px 30px #0005;
        display: grid;
        gap: 6px;
        grid-template-columns: repeat(2, minmax(0, 1fr));
        padding: 12px;
        position: absolute;
        right: 0;
        top: calc(100% + 8px);
        width: 300px;
    }

    .detail-link-heading {
        color: #9da6b6;
        font-size: 11px;
        grid-column: 1 / -1;
        line-height: 1.5;
        padding: 0 2px 3px;
    }

    .detail-page-menu .detail-link-actions button {
        align-items: start;
        display: flex;
        flex-direction: column;
        gap: 4px;
        line-height: 1.4;
        min-height: 52px;
        min-width: 0;
        padding: 8px;
        text-align: left;
    }

    .detail-link-actions button span,
    .detail-link-actions button small {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .detail-link-actions button small {
        color: #9da6b6;
        font-size: 11px;
        font-weight: 600;
        text-transform: none;
    }

    .close-detail {
        align-items: center;
        display: flex;
        gap: 6px;
    }

    @media (max-height: 760px) {
        .detail-header {
            padding: 15px 20px 10px;
        }

        .panel-title {
            font-size: 19px;
        }
    }

    @media (max-width: 860px) {
        .detail-header {
            align-items: flex-start;
        }

        .detail-header-actions {
            flex-wrap: wrap;
            justify-content: flex-end;
        }

        .panel-title {
            font-size: 18px;
        }
    }
</style>
