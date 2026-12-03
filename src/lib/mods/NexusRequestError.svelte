<script lang="ts">
    import { createEventDispatcher } from "svelte";

    export let title: string;
    export let hint = "";
    export let detail: string;
    export let action: string;
    export let actionTitle: string | undefined = undefined;
    export let disabled = false;
    // Drops the outer margin where the parent already spaces its children.
    export let flush = false;

    const dispatch = createEventDispatcher<{ retry: void }>();
</script>

<div class="request-error" class:flush role="status">
    <div class="request-error-copy">
        <strong>{title}</strong>
        {#if hint}
            <span>{hint}</span>
        {/if}
        <small>{detail}</small>
    </div>
    <button class="retry" type="button" {disabled} title={actionTitle} on:click={() => dispatch("retry")}>
        {action}
    </button>
</div>

<style>
    .request-error {
        align-items: center;
        background: #1b1f27;
        border: 1px solid #745d3f;
        border-radius: 8px;
        box-sizing: border-box;
        color: #aeb7c5;
        display: flex;
        flex: 0 0 auto;
        flex-wrap: wrap;
        font-size: 12px;
        gap: 12px;
        line-height: 1.5;
        margin: 8px 0;
        min-width: 0;
        padding: 10px 12px;
        text-align: left;
    }

    .flush {
        margin: 0;
    }

    .request-error-copy {
        display: grid;
        flex: 1 1 220px;
        gap: 3px;
        min-width: 0;
        overflow-wrap: anywhere;
    }

    .request-error-copy strong {
        color: #eeb66b;
        font-size: 13px;
        font-weight: 600;
    }

    .request-error-copy span,
    .request-error-copy small {
        font-size: 12px;
        line-height: 1.5;
    }

    .request-error-copy small {
        color: #9da6b6;
        max-height: 54px;
        overflow-y: auto;
    }

    .request-error .retry {
        flex: 0 0 auto;
        max-width: 100%;
        white-space: normal;
    }
</style>
