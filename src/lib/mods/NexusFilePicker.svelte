<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import { formatSizeKb } from "../format";
    import { type NexusModFile, pickRecommendedNexusFile } from "./nexus";
    import {
        describeFileChoiceReadiness,
        describeFileListFilter,
        describeFileReviewReadiness,
        describeSelectedFileReadiness,
        fileChoiceBadge,
        fileChoiceCategoryLabel,
        fileVersionLabel,
        filterDisplayedNexusFiles,
        isMainNexusFileChoice,
        isReviewNexusFile,
        type NexusFileListFilter
    } from "./nexusFiles";
    import { type ReadinessChip, readinessTone } from "./nexusReadiness";
    import NexusReadinessChips from "./NexusReadinessChips.svelte";
    import NexusRequestError from "./NexusRequestError.svelte";

    export let files: NexusModFile[];
    export let selectedFileId: number | null;
    // Why the file list could not be loaded; empty when it loaded.
    export let error = "";
    export let loading = false;
    export let filter: NexusFileListFilter = "all";
    // The section's root, so the page can scroll to it.
    export let element: HTMLDivElement | null = null;

    const dispatch = createEventDispatcher<{ select: number; useRecommended: void; retry: void }>();

    $: selected = files.find(file => file.file_id === selectedFileId) ?? null;
    $: recommended = pickRecommendedNexusFile(files);
    $: recommendedId = recommended?.file_id ?? null;
    $: mainCount = files.filter(file => isMainNexusFileChoice(file, recommendedId)).length;
    $: reviewCount = files.filter(isReviewNexusFile).length;
    $: displayed = filterDisplayedNexusFiles(files, recommendedId, selectedFileId, filter);

    $: choiceText = error
        ? "Files unavailable"
        : describeFileChoiceReadiness(files.length, mainCount, reviewCount, loading);
    $: selectedText = describeSelectedFileReadiness(selected, recommendedId, files.length);
    $: reviewText = error
        ? "Files need a retry"
        : loading
          ? "Loading files"
          : describeFileReviewReadiness(files.length, reviewCount);

    let chips: ReadinessChip[];
    $: chips = [
        {
            label: "Files",
            value: files.length === 0 && (error || loading) ? "—" : files.length,
            text: choiceText,
            tone: readinessTone(files.length > 0 && reviewCount === 0, !!error, reviewCount > 0)
        },
        {
            label: "Selected",
            value: selected ? "1" : "0",
            text: selectedText,
            tone: readinessTone(
                !!selected && !isReviewNexusFile(selected),
                !selected && files.length > 0,
                !!selected && isReviewNexusFile(selected)
            )
        },
        {
            label: "Review",
            value: reviewCount,
            text: reviewText,
            tone: readinessTone(files.length > 0 && reviewCount === 0, false, reviewCount > 0)
        }
    ];

    let filters: { value: NexusFileListFilter; label: string; count: number }[];
    $: filters = [
        { value: "all", label: "All", count: files.length },
        { value: "main", label: "Main", count: mainCount },
        { value: "review", label: "Review", count: reviewCount },
        { value: "selected", label: "Selected", count: selected ? 1 : 0 }
    ];
</script>

<div class="file-picker" tabindex="-1" bind:this={element}>
    <div class="file-picker-head">
        <span class="detail-section-title">Files</span>
        {#if selected && recommended && selected.file_id !== recommended.file_id}
            <button
                class="use-recommended-file-btn"
                type="button"
                title={`Switch back to the recommended Nexus file: ${recommended.name}.`}
                on:click={() => dispatch("useRecommended")}
            >
                Use Recommended
            </button>
        {/if}
    </div>
    {#if error}
        <NexusRequestError
            title="Downloadable files unavailable"
            hint="Retry to check which files Nexus offers for this mod."
            detail={error}
            action={loading ? "Retrying..." : "Retry files"}
            disabled={loading}
            on:retry={() => dispatch("retry")}
        />
    {/if}
    <NexusReadinessChips label="File choice summary" {chips} />
    <div class="file-filter-row" aria-label="File choice filters">
        {#each filters as option (option.value)}
            <button
                type="button"
                class="file-filter"
                class:file-filter-selected={filter === option.value}
                aria-pressed={filter === option.value}
                disabled={option.count === 0}
                on:click={() => (filter = option.value)}
            >
                {option.label} <b>{option.count}</b>
            </button>
        {/each}
    </div>
    {#if files.length === 0 && !loading && !error}
        <div class="empty">No downloadable files were returned by Nexus.</div>
    {:else if files.length > 0 && displayed.length === 0 && !loading}
        <div class="empty">No {describeFileListFilter(filter)} match this file set.</div>
    {/if}

    {#if displayed.length > 0}
        <div class="file-row-list">
            {#each displayed as file (file.file_id)}
                <button
                    class="file-row"
                    class:file-row-selected={selectedFileId === file.file_id}
                    class:file-row-recommended={recommendedId === file.file_id}
                    class:file-row-review={isReviewNexusFile(file)}
                    on:click={() => dispatch("select", file.file_id)}
                >
                    <span class="file-row-head">
                        <span class="file-name">{file.name}</span>
                        {#if fileChoiceBadge(file, recommendedId)}
                            <b>{fileChoiceBadge(file, recommendedId)}</b>
                        {/if}
                    </span>
                    <span class="file-meta">
                        {fileChoiceCategoryLabel(file)} · v{fileVersionLabel(file)} · {formatSizeKb(file.size)}
                    </span>
                </button>
            {/each}
        </div>
    {/if}
</div>

<style>
    .file-picker {
        background: #171a21;
        border: 1px solid #303641;
        border-radius: 9px;
        box-sizing: border-box;
        display: flex;
        flex: 1 1 15em;
        flex-direction: column;
        gap: 0.45em;
        max-height: var(--detail-scroll-section-max);
        min-height: clamp(15em, 28vh, 22em);
        order: 2;
        overflow-y: auto;
        padding: 14px;
    }

    .detail-section-title {
        color: #e1e5ed;
        font-size: 13px;
        font-weight: 600;
        letter-spacing: 0;
        line-height: 1.5;
        min-width: 0;
    }

    .file-picker-head {
        align-items: center;
        display: flex;
        gap: 0.65em;
        justify-content: space-between;
        min-width: 0;
    }

    .use-recommended-file-btn {
        flex: 0 0 auto;
    }

    .file-filter-row {
        display: grid;
        gap: 0.35em;
        grid-template-columns: repeat(4, minmax(0, 1fr));
    }

    /* The filter and row rules below are weighted against the page's base button rules: they have to
       beat the plain rule but lose to its hover rule where the page did. */
    .file-filter-row .file-filter {
        -webkit-mask-image: none;
        align-items: center;
        background: rgba(18, 18, 18, 0.78);
        border: 1px solid rgba(255, 255, 255, 0.12);
        box-shadow: none;
        color: #9fb0bf;
        display: inline-flex;
        font-size: 11px;
        font-weight: 600;
        justify-content: center;
        margin: 0;
        mask-image: none;
        min-height: 2.2em;
        min-width: 0;
        padding: 0.28em 0.45em;
        text-transform: none;
        white-space: nowrap;
    }

    .file-filter-row .file-filter-selected {
        background: #2c261d;
        border-color: #806441;
        color: #eeb66b;
    }

    .file-filter-row .file-filter:disabled {
        cursor: default;
        opacity: 0.42;
    }

    .file-filter-row .file-filter:not(:disabled):hover {
        border-color: rgba(98, 240, 155, 0.42);
        color: #9ccbb2;
    }

    .file-filter-row b {
        color: inherit;
        font-size: 0.96em;
        margin-left: 0.35em;
    }

    .empty {
        background: #1b1f27;
        border: 1px solid #323844;
        border-radius: 8px;
        box-sizing: border-box;
        color: #aeb7c5;
        flex: 0 0 auto;
        font-size: 12px;
        line-height: 1.5;
        padding: 10px 12px;
        text-align: left;
    }

    .file-row-list {
        display: grid;
        gap: 0.45em;
        grid-template-columns: repeat(auto-fit, minmax(min(100%, 16.75em), 1fr));
        min-width: 0;
    }

    .file-row {
        display: flex;
        flex-direction: column;
        gap: 0.16em;
        text-align: left;
        width: 100%;
    }

    .file-row-review:not(.file-row-selected) {
        border-color: rgba(253, 198, 109, 0.35);
    }

    .file-picker .file-row-selected {
        background: #2c261d;
        border-color: #b88c51;
    }

    .file-picker .file-row-recommended:not(.file-row-selected) {
        border-color: #668575;
    }

    .file-row-head {
        align-items: center;
        display: flex;
        gap: 0.6em;
        justify-content: space-between;
        min-width: 0;
    }

    .file-row-head b {
        background: rgba(255, 255, 255, 0.06);
        border: 1px solid rgba(255, 255, 255, 0.12);
        color: #aeb7c5;
        flex: 0 0 auto;
        font-size: 11px;
        font-weight: 600;
        padding: 0.2em 0.45em;
        text-transform: none;
    }

    .file-row-recommended .file-row-head b {
        color: #9ccbb2;
    }

    .file-row-review .file-row-head b {
        color: #eeb66b;
    }

    .file-name {
        color: #eef0f4;
        display: -webkit-box;
        font-weight: 600;
        line-height: 1.18;
        min-width: 0;
        overflow: hidden;
        overflow-wrap: anywhere;
        text-overflow: ellipsis;
        white-space: normal;
        line-clamp: 2;
        -webkit-box-orient: vertical;
        -webkit-line-clamp: 2;
    }

    .file-meta {
        color: #9aa5af;
        font-size: 12px;
        font-weight: 500;
    }

    @media (max-width: 1080px) {
        .file-picker {
            max-height: none;
            min-height: 0;
            overflow-y: visible;
        }
    }

    @media (max-width: 860px) {
        .file-filter-row {
            grid-template-columns: repeat(2, minmax(0, 1fr));
        }
    }
</style>
