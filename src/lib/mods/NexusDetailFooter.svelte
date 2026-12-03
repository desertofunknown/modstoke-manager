<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import LucideChevronDown from "~icons/lucide/chevron-down";
    import type { DeploymentChecklistItem, DetailSectionTarget } from "./nexusDetailSections";
    import NexusDeploymentChecks from "./NexusDeploymentChecks.svelte";

    export let fileLabel: string;
    export let checklist: DeploymentChecklistItem[];
    export let showFileReview = false;
    export let fileReviewTitle = "";
    export let showDependencyReview = false;
    export let dependencyReviewText = "";
    export let dependencyReviewTitle = "";
    export let canInstall: boolean;
    export let installLabel: string;
    export let tracked: boolean;
    export let savingTrack = false;
    export let installed: boolean;
    export let endorsed = false;
    export let endorsing = false;
    export let hasConflict = false;
    export let refreshingInventory = false;
    export let element: HTMLDivElement | null = null;

    const dispatch = createEventDispatcher<{
        section: DetailSectionTarget;
        install: void;
        toggleTrack: void;
        endorse: void;
        reviewConflict: void;
        refreshInventory: void;
        openPage: void;
    }>();
</script>

<div class="detail-footer" aria-label="Nexus deployment actions" tabindex="-1" bind:this={element}>
    <div class="detail-footer-copy">
        <span class="detail-section-title">Deployment</span>
        <small title={fileLabel}>{fileLabel}</small>
    </div>

    <details class="deployment-readiness">
        <summary>Deployment checks <LucideChevronDown aria-hidden="true" /></summary>
        <NexusDeploymentChecks items={checklist} on:section />
    </details>

    <div class="detail-actions">
        {#if showFileReview}
            <button class="review-btn" title={fileReviewTitle} on:click={() => dispatch("section", "files")}>
                Review File Choice
            </button>
        {/if}
        {#if showDependencyReview}
            <button
                class="review-btn"
                title={dependencyReviewTitle}
                on:click={() => dispatch("section", "dependencies")}
            >
                {dependencyReviewText}
            </button>
        {/if}
        <button class="install" disabled={!canInstall} on:click={() => dispatch("install")}>
            {installLabel}
        </button>
        <button class="track-btn" disabled={savingTrack} on:click={() => dispatch("toggleTrack")}>
            {savingTrack ? "Saving..." : tracked ? "Tracked" : "Track"}
        </button>
        {#if installed}
            {#if endorsed}
                <button class="endorsed-btn" disabled>Endorsed</button>
            {:else}
                <button class="endorse-btn" disabled={endorsing} on:click={() => dispatch("endorse")}>
                    {endorsing ? "Endorsing..." : "Endorse"}
                </button>
            {/if}
        {/if}
        {#if hasConflict}
            <button class="review-btn" on:click={() => dispatch("reviewConflict")}>Review Conflict</button>
        {/if}
        <button
            disabled={refreshingInventory}
            title="Rescan local and Vortex-managed mod inventory"
            on:click={() => dispatch("refreshInventory")}
        >
            {refreshingInventory ? "Scanning..." : "Refresh Inventory"}
        </button>
        <button on:click={() => dispatch("openPage")}>Open Page</button>
    </div>
</div>

<style>
    .detail-footer {
        align-items: center;
        background: #171a21;
        border-top: 1px solid #343a45;
        box-sizing: border-box;
        display: grid;
        flex: 0 0 auto;
        gap: 10px 16px;
        grid-template-columns: minmax(0, 1fr) auto;
        padding: 14px 20px;
        position: relative;
        z-index: 3;
    }

    .detail-footer-copy {
        display: flex;
        flex-direction: column;
        gap: 3px;
        min-width: 0;
    }

    .detail-section-title {
        color: #e1e5ed;
        font-size: 13px;
        font-weight: 600;
        letter-spacing: 0;
        line-height: 1.5;
    }

    .detail-footer-copy small {
        color: #aeb7c5;
        font-size: 12px;
        font-weight: 550;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .deployment-readiness {
        position: relative;
    }

    .deployment-readiness > summary {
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

    .deployment-readiness > summary::-webkit-details-marker {
        display: none;
    }

    .deployment-readiness > summary:focus-visible {
        outline: 2px solid #eeb66b;
        outline-offset: 3px;
    }

    .deployment-readiness[open] > summary {
        border-color: #806441;
        color: #eeb66b;
    }

    .deployment-readiness summary :global(svg) {
        flex: 0 0 auto;
        height: 14px;
        width: 14px;
    }

    .detail-actions {
        align-items: center;
        display: flex;
        flex-wrap: wrap;
        gap: 6px;
        grid-column: 1 / -1;
        justify-content: flex-start;
        min-width: 0;
    }

    .detail-footer .detail-actions button {
        flex: 0 0 auto;
        min-height: 34px;
        min-width: 0;
        padding: 7px 10px;
    }

    .detail-footer .detail-actions .install {
        background: #eeb66b;
        border-color: #eeb66b;
        color: #211b13;
        font-weight: 650;
        min-width: 148px;
    }

    .detail-footer .detail-actions .install:not(:disabled):hover {
        background: #f6c583;
        border-color: #f6c583;
        color: #211b13;
    }

    .detail-actions .review-btn {
        color: #eeb66b;
    }

    .detail-actions .endorsed-btn {
        color: #a3c6b3;
    }

    .detail-footer .detail-actions .track-btn,
    .detail-footer .detail-actions .endorse-btn {
        background: transparent;
        border-color: transparent;
        color: #aeb7c5;
    }

    @media (max-height: 760px) {
        .detail-footer {
            gap: 8px 14px;
            padding: 11px 18px;
        }

        .detail-footer .detail-actions button {
            min-height: 32px;
        }
    }

    @media (max-width: 860px) {
        .detail-footer .detail-actions button {
            flex: 0 1 auto;
        }
    }
</style>
