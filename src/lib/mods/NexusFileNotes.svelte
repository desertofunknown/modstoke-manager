<script lang="ts">
    import NexusRichText from "./NexusRichText.svelte";

    export let versionLabel: string;
    export let fileLabel: string;
    export let descriptionHtml: string;
    export let changelogHtml: string;
</script>

<div class="selected-file-notes">
    <div class="selected-file-notes-head">
        <span class="detail-section-title">Selected File Notes</span>
        <b>{versionLabel}</b>
    </div>
    <span class="selected-file-notes-subtitle" title={fileLabel}>{fileLabel}</span>
    {#if descriptionHtml}
        <NexusRichText html={descriptionHtml} variant="notes" />
    {/if}
    {#if changelogHtml}
        <div class="selected-file-changelog">
            <span>File changelog</span>
            <NexusRichText html={changelogHtml} variant="notes" />
        </div>
    {/if}
</div>

<style>
    .selected-file-notes {
        background: #171a21;
        border: 1px solid #303641;
        border-radius: 7px;
        box-sizing: border-box;
        display: flex;
        flex: 0 0 auto;
        flex-direction: column;
        gap: 0.45em;
        max-height: clamp(170px, 26vh, 320px);
        min-height: 0;
        order: 3;
        overflow-y: auto;
        padding: 14px;
    }

    .detail-section-title {
        color: #e1e5ed;
        font-size: 13px;
        font-weight: 600;
        letter-spacing: 0;
        line-height: 1.5;
    }

    .selected-file-notes-head {
        align-items: center;
        display: flex;
        gap: 0.65em;
        justify-content: space-between;
        min-width: 0;
    }

    .selected-file-notes-head b {
        background: rgba(255, 255, 255, 0.06);
        border: 1px solid rgba(255, 255, 255, 0.1);
        color: #b9d7df;
        flex: 0 0 auto;
        font-size: 11px;
        font-weight: 600;
        max-width: 9em;
        overflow: hidden;
        padding: 0.2em 0.5em;
        text-overflow: ellipsis;
        text-transform: none;
        white-space: nowrap;
    }

    .selected-file-notes-subtitle {
        color: #9aa5af;
        display: block;
        font-size: 12px;
        font-weight: 550;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .selected-file-changelog {
        border-top: 1px solid rgba(255, 255, 255, 0.1);
        margin-top: 0.15em;
        padding-top: 0.45em;
    }

    .selected-file-changelog > span {
        color: #eef0f4;
        display: block;
        font-size: 11px;
        font-weight: 600;
        margin-bottom: 0.35em;
        text-transform: none;
    }

    @media (max-width: 1080px) {
        .selected-file-notes {
            max-height: none;
            min-height: 0;
            overflow-y: visible;
        }
    }
</style>
