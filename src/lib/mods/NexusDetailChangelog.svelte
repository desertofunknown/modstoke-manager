<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import type { NexusModChangelog } from "./nexus";
    import NexusRequestError from "./NexusRequestError.svelte";
    import { renderNexusRichText } from "./nexusRichText";
    import NexusRichText from "./NexusRichText.svelte";

    export let changelogs: NexusModChangelog[];
    // Why the changelog could not be loaded; empty when it loaded.
    export let error = "";
    export let loading = false;
    // The section's root, so the page can scroll to it.
    export let element: HTMLDivElement | null = null;

    const dispatch = createEventDispatcher<{ retry: void }>();

    // With nothing to list, the section shrinks to a one-line note.
    $: compact = changelogs.length === 0 && !error;
</script>

<div class:changelog-compact-note={compact} class:changelog-box={!compact} tabindex="-1" bind:this={element}>
    <span class="detail-section-title">Changelog</span>
    {#if error}
        <NexusRequestError
            title="Changelog unavailable"
            detail={error}
            action={loading ? "Retrying..." : "Retry changelog"}
            disabled={loading}
            on:retry={() => dispatch("retry")}
        />
    {:else if loading}
        <span class="changelog-empty">Loading changelog...</span>
    {:else if changelogs.length === 0}
        <span class="changelog-empty">No API-listed changelog entries were returned for this mod.</span>
    {/if}
    {#each changelogs as changelog (`${changelog.version}:${changelog.updated_at ?? ""}`)}
        <div class="changelog-row">
            <span>{changelog.version}</span>
            <NexusRichText
                html={renderNexusRichText(changelog.changes, "No changelog text was returned.")}
                variant="changelog"
            />
        </div>
    {/each}
</div>

<style>
    .changelog-box,
    .changelog-compact-note {
        box-sizing: border-box;
        padding: 4px 0;
    }

    .changelog-box {
        flex: 1 1 10em;
        max-height: clamp(180px, 28vh, 340px);
        min-height: 8.5em;
        overflow-y: auto;
    }

    .changelog-compact-note {
        align-items: center;
        color: #9da6b6;
        display: flex;
        flex: 0 0 auto;
        gap: 0.65em;
        justify-content: space-between;
        min-height: 2.7em;
    }

    .detail-section-title {
        color: #e1e5ed;
        font-size: 13px;
        font-weight: 600;
        letter-spacing: 0;
        line-height: 1.5;
    }

    .changelog-empty {
        color: #9aa5af;
        font-size: 12px;
        font-weight: 500;
    }

    .changelog-compact-note .changelog-empty {
        margin: 0;
        text-align: right;
    }

    .changelog-row {
        border-bottom: 1px solid rgba(255, 255, 255, 0.08);
        padding: 0.55em 0;
    }

    .changelog-row span {
        color: #c7d4e3;
        font-size: 12px;
        font-weight: 600;
    }

    @media (max-width: 1080px) {
        .changelog-box,
        .changelog-compact-note {
            order: 4;
        }

        .changelog-box {
            max-height: none;
            min-height: 0;
            overflow-y: visible;
        }
    }
</style>
