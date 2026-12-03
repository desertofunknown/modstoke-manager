<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import type { DeploymentChecklistItem, DetailSectionTarget } from "./nexusDetailSections";

    export let items: DeploymentChecklistItem[];

    const dispatch = createEventDispatcher<{ section: DetailSectionTarget }>();
</script>

<div class="deployment-checklist" aria-label="Deployment readiness checklist">
    {#each items as item (item.key)}
        <button
            type="button"
            class="deployment-check-item"
            class:ready={item.tone === "ready"}
            class:review={item.tone === "review"}
            class:blocked={item.tone === "blocked"}
            title={item.detail}
            on:click={() => dispatch("section", item.target)}
        >
            <small>{item.label}</small>
            <b>{item.value}</b>
        </button>
    {/each}
</div>

<style>
    /* Opens upward from the "Deployment checks" summary it sits under. */
    .deployment-checklist {
        background: #20242c;
        border: 1px solid #414956;
        border-radius: 10px;
        bottom: calc(100% + 8px);
        box-shadow: 0 -12px 30px #0005;
        box-sizing: border-box;
        display: grid;
        gap: 8px;
        grid-template-columns: repeat(2, minmax(0, 1fr));
        max-height: min(360px, 50vh);
        min-width: 0;
        overflow-y: auto;
        padding: 12px;
        position: absolute;
        right: 0;
        width: min(420px, calc(100vw - 80px));
    }

    .deployment-check-item {
        display: flex;
        flex-direction: column;
        gap: 6px;
        text-align: left;
    }

    .deployment-check-item small,
    .deployment-check-item b {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .deployment-check-item small {
        color: #9da6b6;
        font-size: 11px;
        font-weight: 600;
        letter-spacing: 0;
        text-transform: none;
    }

    .deployment-check-item b {
        color: #dce4ea;
        font-size: 11px;
        font-weight: 600;
    }

    .ready b {
        color: #9ccbb2;
    }

    .review b {
        color: #eeb66b;
    }

    .blocked b {
        color: #efa6a2;
    }
</style>
