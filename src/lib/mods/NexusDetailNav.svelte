<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import type { DetailNavItem, DetailSectionTarget } from "./nexusDetailSections";

    export let items: DetailNavItem[];

    const dispatch = createEventDispatcher<{ section: DetailSectionTarget }>();
</script>

<div class="detail-section-nav" aria-label="Detail sections">
    {#each items as item (item.target)}
        <button type="button" class="nav-item" on:click={() => dispatch("section", item.target)}>
            <span>{item.label}</span>
            <b>{item.value}</b>
        </button>
    {/each}
</div>

<style>
    .detail-section-nav {
        border-bottom: 1px solid #303641;
        display: grid;
        flex: 0 0 auto;
        gap: 5px;
        grid-template-columns: repeat(6, minmax(0, 1fr));
        min-width: 0;
        padding: 0 18px 12px;
    }

    /* Outweighs the page's base button rule; the base hover rule still applies on top. */
    .detail-section-nav .nav-item {
        align-items: flex-start;
        background: transparent;
        border-color: transparent;
        display: flex;
        flex-direction: column;
        gap: 4px;
        min-height: 44px;
        min-width: 0;
        padding: 6px 8px;
        text-align: left;
    }

    .detail-section-nav span,
    .detail-section-nav b {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .detail-section-nav span {
        color: #88939e;
        font-size: 11px;
        font-weight: 600;
        letter-spacing: 0;
        text-transform: none;
    }

    .detail-section-nav b {
        color: #dce4ea;
        font-size: 12px;
        font-weight: 600;
    }

    @media (max-height: 760px) {
        .detail-section-nav {
            padding: 0 16px 9px;
        }
    }

    @media (max-width: 860px) {
        .detail-section-nav span {
            font-size: 10px;
        }

        .detail-section-nav b {
            font-size: 11px;
        }
    }
</style>
