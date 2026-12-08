<script lang="ts">
    import { createEventDispatcher, type Snippet } from "svelte";
    import { describeInstallSource, type InstalledInventoryEntry } from "./modInventory";
    import type { CardFact } from "./nexusCatalog";

    // A catalog card opens the detail window from its title and summary; an installed card is plain text there.
    export let kind: "catalog" | "installed";
    export let name: string;
    export let bylineTitle: string | undefined = undefined;
    export let description: string;
    export let facts: CardFact[];
    // The install this card stands for, if the mod is in the game folder.
    export let install: InstalledInventoryEntry | null;
    export let marked: boolean;
    export let hasConflict: boolean;
    export let status: string;
    export let media: Snippet;
    export let byline: Snippet;
    export let actions: Snippet;

    const dispatch = createEventDispatcher<{ details: void; toggle: boolean }>();
</script>

{#snippet heading()}
    <span class="mod-title">{name}</span>
    <span class="mod-byline" title={bylineTitle}>{@render byline()}</span>
{/snippet}

{#snippet factLine()}
    <div class="facts" class:inventory-facts={kind === "installed"}>
        {#each facts as fact (fact.label)}
            <span>
                {fact.label}
                <b
                    title={fact.title}
                    class:update-state-update={fact.tone === "update"}
                    class:update-state-current={fact.tone === "current"}
                    class:update-state-tracked={fact.tone === "tracked"}
                    class:update-state-review={fact.tone === "review"}
                >
                    {fact.value}
                </b>
            </span>
        {/each}
    </div>
{/snippet}

<article
    class="nexus-card"
    class:inventory-card={kind === "installed"}
    class:nexus-installed={marked}
    class:nexus-conflict={hasConflict}
>
    {@render media()}

    <div class="nexus-body">
        <div class="card-head">
            {#if kind === "catalog"}
                <button class="title-stack title-button" on:click={() => dispatch("details")}>
                    {@render heading()}
                </button>
            {:else}
                <div class="title-stack">{@render heading()}</div>
            {/if}
            <div class="card-pills">
                {#if hasConflict}
                    <span class="source-pill conflict-pill">Conflict</span>
                {/if}
                <span
                    class="source-pill"
                    class:source-vortex={install?.installSource === "vortex"}
                    class:source-native={install?.installSource === "native"}
                    class:source-manual={install?.installSource === "manual"}
                >
                    {describeInstallSource(install)}
                </span>
            </div>
        </div>

        {#if kind === "catalog"}
            <button class="description-content description-button" on:click={() => dispatch("details")}>
                {description}
            </button>
            {@render factLine()}
        {:else}
            {@render factLine()}
            <span class="description-content">{description}</span>
        {/if}

        <div class="nexus-card-footer">
            {#if install}
                <label class="nexus-enable" class:vortex-disabled={install.installSource === "vortex"}>
                    <input
                        type="checkbox"
                        checked={install.enabled}
                        disabled={install.installSource === "vortex"}
                        on:change={event => dispatch("toggle", event.currentTarget.checked)}
                    />
                    <span>{install.enabled ? "Enabled" : "Disabled"}</span>
                </label>
            {/if}
            <span class="match-detail" class:conflict-detail={hasConflict} class:missing-match={!install}>
                {status}
            </span>

            <div class="button-row">{@render actions()}</div>
        </div>
    </div>
</article>

<style>
    .nexus-card {
        background: #171a21;
        border: 1px solid #303641;
        border-radius: 10px;
        box-sizing: border-box;
        display: grid;
        flex: 0 0 auto;
        gap: 16px;
        grid-template-columns: clamp(116px, 13vw, 164px) minmax(0, 1fr);
        min-height: 148px;
        overflow: hidden;
        padding: 14px;
        scroll-margin-top: 8px;
        transition:
            border-color 140ms ease,
            background 140ms ease;
    }

    .nexus-card:hover {
        background: #1a1e26;
        border-color: #454d5b;
    }

    .nexus-installed {
        border-left-color: #668f7a;
    }

    .nexus-conflict {
        border-left-color: #d2a161;
    }

    .inventory-card {
        grid-template-columns: 60px minmax(0, 1fr);
        min-height: 134px;
    }

    .nexus-body {
        display: flex;
        flex-direction: column;
        gap: 7px;
        min-width: 0;
        text-align: left;
    }

    .card-head {
        align-items: flex-start;
        display: flex;
        gap: 10px;
        justify-content: space-between;
        min-width: 0;
    }

    .card-pills {
        display: flex;
        flex: 0 1 auto;
        flex-wrap: wrap;
        gap: 4px;
        justify-content: flex-end;
        max-width: 180px;
        min-width: 0;
    }

    .title-stack {
        display: flex;
        flex: 1 1 auto;
        flex-direction: column;
        gap: 4px;
        min-width: 0;
    }

    /* Two classes deep so they win over the page's button look. */
    .card-head .title-button,
    .nexus-body .description-button {
        background: transparent;
        border: 0;
        border-radius: 3px;
        min-height: 0;
        padding: 0;
        text-align: left;
    }

    .mod-title {
        color: #eef0f4;
        font-size: 15px;
        font-weight: 650;
        letter-spacing: -0.012em;
        line-height: 1.4;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .mod-byline {
        align-items: center;
        color: #9da6b6;
        display: flex;
        flex-wrap: wrap;
        font-size: 11px;
        font-weight: 400;
        gap: 4px;
        line-height: 1.4;
        overflow: hidden;
    }

    .description-content,
    .nexus-body .description-button {
        -webkit-box-orient: vertical;
        -webkit-line-clamp: 2;
        color: #acb5c3;
        display: -webkit-box;
        font-size: 12px;
        font-weight: 400;
        line-clamp: 2;
        line-height: 1.55;
        margin: 0;
        overflow: hidden;
        overflow-wrap: anywhere;
    }

    .description-button {
        width: 100%;
    }

    .facts {
        color: #7f8999;
        display: flex;
        flex-wrap: wrap;
        font-size: 11px;
        gap: 3px 14px;
        line-height: 1.5;
        min-width: 0;
    }

    .facts span {
        max-width: 100%;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .facts b {
        color: #c5cdd9;
        font-weight: 500;
        margin-left: 3px;
    }

    .facts .update-state-update,
    .facts .update-state-review {
        color: #eeb66b;
    }

    .facts .update-state-current {
        color: #a3c6b3;
    }

    .facts .update-state-tracked {
        color: #c7d4e3;
    }

    .nexus-card-footer {
        align-items: center;
        display: flex;
        flex-wrap: wrap;
        gap: 8px;
        margin-top: 3px;
        min-width: 0;
    }

    .match-detail {
        color: #8f9aaa;
        flex: 1 1 160px;
        font-size: 11px;
        line-height: 1.4;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .nexus-enable {
        align-items: center;
        color: #a3c6b3;
        display: inline-flex;
        flex: 0 0 auto;
        font-size: 11px;
        gap: 6px;
        line-height: 1.5;
    }

    .nexus-enable:not(:has(input:checked)) {
        color: #aeb7c5;
    }

    .vortex-disabled {
        color: #9da6b6;
    }

    .nexus-enable input[type="checkbox"] {
        accent-color: #eeb66b;
        appearance: auto;
        flex: 0 0 auto;
        float: none;
        height: 14px;
        margin: 0;
        padding: 0;
        transform: none;
        width: 14px;
    }

    .nexus-enable input[type="checkbox"]::before {
        display: none;
    }

    .source-pill {
        background: #252a33;
        border: 1px solid #363d49;
        border-radius: 5px;
        color: #aeb7c5;
        font-size: 10px;
        font-weight: 500;
        line-height: 1.4;
        max-width: 150px;
        overflow: hidden;
        padding: 3px 6px;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .source-native,
    .source-vortex {
        color: #b8c8d8;
    }

    .source-manual,
    .conflict-pill,
    .conflict-detail {
        color: #eeb66b;
    }

    .conflict-pill {
        border-color: #806441;
    }

    /* The buttons come from the card that fills this frame, so they are styled through :global. */
    .button-row {
        align-items: center;
        display: flex;
        flex: 1 1 100%;
        flex-wrap: wrap;
        gap: 6px;
        margin-left: 0;
        min-width: 0;
    }

    .button-row :global(button) {
        white-space: nowrap;
    }

    .button-row :global(.vortex-install-btn) {
        order: -2;
    }

    .button-row :global(.row-detail-btn) {
        order: -1;
    }

    .nexus-card .button-row :global(.vortex-install-btn) {
        background: #eeb66b;
        border-color: #eeb66b;
        color: #211b13;
        font-weight: 650;
    }

    .nexus-card .button-row :global(.vortex-install-btn:not(:disabled):hover) {
        background: #f6c583;
        border-color: #f6c583;
        color: #211b13;
    }

    .button-row :global(.track-btn),
    .button-row :global(.endorse-btn) {
        background: transparent;
        border-color: transparent;
        color: #9da6b6;
    }

    .button-row :global(.preview-load-btn) {
        color: #c7d4e3;
    }

    .button-row :global(.conflict-review-btn) {
        color: #eeb66b;
    }

    .button-row :global(.endorsed-btn) {
        color: #a3c6b3;
    }

    /* Inside the All stores preview a card shows its picture, title, summary and main buttons only. */
    :global(.nexus-embedded-store-preview) .nexus-card {
        gap: 12px;
        grid-template-columns: 120px minmax(0, 1fr);
        min-height: 126px;
        padding: 12px;
    }

    :global(.nexus-embedded-store-preview) .nexus-body {
        gap: 6px;
    }

    :global(.nexus-embedded-store-preview) .mod-title {
        font-size: 14px;
    }

    :global(.nexus-embedded-store-preview) .card-head {
        flex-wrap: wrap;
        gap: 5px;
    }

    :global(.nexus-embedded-store-preview) .card-pills {
        justify-content: flex-start;
        max-width: 100%;
    }

    :global(.nexus-embedded-store-preview) .facts,
    :global(.nexus-embedded-store-preview) .match-detail,
    :global(.nexus-embedded-store-preview) .nexus-enable,
    :global(.nexus-embedded-store-preview) .button-row :global(.track-btn),
    :global(.nexus-embedded-store-preview) .button-row :global(.endorse-btn),
    :global(.nexus-embedded-store-preview) .button-row :global(.endorsed-btn) {
        display: none;
    }

    :global(.nexus-embedded-store-preview) .button-row {
        gap: 5px;
    }

    :global(.nexus-embedded-store-preview) .button-row :global(button) {
        font-size: 11px;
        min-height: 30px;
        padding: 5px 8px;
    }

    @media (max-width: 860px) {
        .nexus-card {
            gap: 12px;
            grid-template-columns: 112px minmax(0, 1fr);
            padding: 12px;
        }

        .card-head {
            flex-wrap: wrap;
            gap: 6px;
        }

        .card-pills {
            justify-content: flex-start;
            max-width: 100%;
        }
    }
</style>
