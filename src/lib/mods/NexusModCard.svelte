<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import SvgSpinnersBlocksWave from "~icons/svg-spinners/blocks-wave";
    import LucideChevronLeft from "~icons/lucide/chevron-left";
    import LucideChevronRight from "~icons/lucide/chevron-right";
    import LucideExternalLink from "~icons/lucide/external-link";
    import LucideImages from "~icons/lucide/images";
    import { formatCount, formatTimestamp } from "../format";
    import type { InstalledInventoryEntry } from "./modInventory";
    import { showFallbackPreview } from "./modPreview";
    import type { NexusMod } from "./nexus";
    import NexusCardFrame from "./NexusCardFrame.svelte";
    import { loaderTypeLabel, nexusCategorySourceBadge, nexusCategorySourceTitle, type CardFact } from "./nexusCatalog";
    import type { LocalConflict } from "./nexusConflicts";
    import type { UpdateVerdict } from "./nexusVersions";

    export let mod: NexusMod;
    // The copy of this mod found in the game folder, if any.
    export let match: InstalledInventoryEntry | null;
    export let verdict: UpdateVerdict;
    export let conflict: LocalConflict | null;
    export let previewUrls: string[];
    export let previewIndex: number;
    export let previewImage: string;
    export let previewNotice = "";
    export let loadingPreview = false;
    export let tracked = false;
    export let savingTrack = false;
    export let endorsed = false;
    export let endorsing = false;
    export let installing = false;
    export let installLabel: string;

    const dispatch = createEventDispatcher<{
        details: void;
        loadPreview: void;
        cyclePreview: number;
        openPreview: void;
        toggle: boolean;
        track: void;
        endorse: void;
        install: void;
        reviewConflict: void;
        openPage: void;
    }>();

    let facts: CardFact[];
    $: facts = [
        { label: "Version", value: mod.version ?? "-" },
        { label: "State", value: verdict.label, tone: verdict.tone, title: verdict.reason },
        { label: "Updated", value: formatTimestamp(mod.updated_timestamp, mod.updated_time) },
        { label: "Downloads", value: formatCount(mod.mod_downloads) },
        { label: "Endorsements", value: formatCount(mod.endorsement_count) }
    ];
    $: categoryBadge = nexusCategorySourceBadge(mod.category_source);
    $: status = !match
        ? "Not installed in this game folder."
        : conflict
          ? `Conflict: ${conflict.entries.length} matching installs`
          : `${loaderTypeLabel(match)} in ${match.expectedLocation}`;

    // The picture controls sit on top of the picture, so their clicks must not reach it.
    function loadPreview(event: Event) {
        event.preventDefault();
        event.stopPropagation();
        dispatch("loadPreview");
    }

    function cyclePreview(step: number, event: MouseEvent) {
        event.stopPropagation();
        dispatch("cyclePreview", step);
    }

    function openPreview(event: MouseEvent) {
        event.stopPropagation();
        dispatch("openPreview");
    }
</script>

<NexusCardFrame
    kind="catalog"
    name={mod.name}
    bylineTitle={nexusCategorySourceTitle(mod)}
    description={mod.summary ?? "No summary is available from Nexus for this mod."}
    {facts}
    install={match}
    marked={!!match}
    hasConflict={!!conflict}
    {status}
    on:details
    on:toggle
>
    {#snippet media()}
        <div class="thumbnail-frame">
            <button
                class="thumbnail-button"
                aria-label={previewUrls.length === 0
                    ? `Load preview image for ${mod.name}`
                    : `Open ${mod.name} details`}
                title={previewUrls.length === 0 ? "Load real preview from Nexus details" : `Open ${mod.name} details`}
                on:click={event => (previewUrls.length === 0 ? loadPreview(event) : dispatch("details"))}
            >
                <img class="nexus-img" src={previewImage} on:error={showFallbackPreview} alt="" />
            </button>
            {#if previewUrls.length > 1}
                <div class="thumbnail-nav" aria-label={`${mod.name} preview images`}>
                    <button
                        type="button"
                        aria-label="Previous preview image"
                        title="Previous preview image"
                        on:click={event => cyclePreview(-1, event)}
                    >
                        <LucideChevronLeft class="thumbnail-icon" aria-hidden="true" />
                    </button>
                    <span>
                        <LucideImages class="thumbnail-icon" aria-hidden="true" />{previewIndex +
                            1}/{previewUrls.length}
                    </span>
                    <button
                        type="button"
                        aria-label="Next preview image"
                        title="Next preview image"
                        on:click={event => cyclePreview(1, event)}
                    >
                        <LucideChevronRight class="thumbnail-icon" aria-hidden="true" />
                    </button>
                    <button
                        type="button"
                        aria-label={`Open current preview image for ${mod.name}`}
                        title="Open current preview image"
                        on:click={openPreview}
                    >
                        <LucideExternalLink class="thumbnail-icon" aria-hidden="true" />
                    </button>
                </div>
            {:else if previewUrls.length === 1}
                <div
                    class="thumbnail-count thumbnail-count-action"
                    aria-label={`${mod.name} has one preview image`}
                    title="1 preview image"
                >
                    <span class="thumbnail-count-label">
                        <LucideImages class="thumbnail-icon" aria-hidden="true" />
                        <span>1</span>
                    </span>
                    <button
                        type="button"
                        aria-label={`Open current preview image for ${mod.name}`}
                        title="Open current preview image"
                        on:click={openPreview}
                    >
                        <LucideExternalLink class="thumbnail-icon" aria-hidden="true" />
                    </button>
                </div>
            {:else}
                <div
                    class="thumbnail-count thumbnail-preview-fetch thumbnail-count-fallback"
                    aria-label={`${mod.name} uses the local fallback preview image. Load a real preview from cached Nexus details if available.`}
                    title="Load real preview from Nexus details"
                >
                    <button type="button" disabled={loadingPreview} on:pointerdown={loadPreview} on:click={loadPreview}>
                        {#if loadingPreview}
                            <SvgSpinnersBlocksWave class="thumbnail-icon" aria-hidden="true" />
                        {:else}
                            <LucideImages class="thumbnail-icon" aria-hidden="true" />
                        {/if}
                        <span>{previewNotice || "Load preview"}</span>
                    </button>
                </div>
            {/if}
        </div>
    {/snippet}

    {#snippet byline()}
        {mod.category_name ?? "Nexus"}
        {#if categoryBadge}
            <span class="category-source-badge" class:category-source-inferred={mod.category_source === "inferred"}>
                {categoryBadge}
            </span>
        {/if}
        <span class="byline-divider">·</span>
        {mod.loader_type ?? "Unknown type"}
        <span class="byline-divider">·</span>
        {mod.author ?? mod.uploaded_by ?? "Unknown author"}
    {/snippet}

    {#snippet actions()}
        <button class="track-btn" disabled={savingTrack} on:click={() => dispatch("track")}>
            {savingTrack ? "Saving..." : tracked ? "Tracked" : "Track"}
        </button>
        {#if match}
            {#if endorsed}
                <button class="endorsed-btn" disabled>Endorsed</button>
            {:else}
                <button class="endorse-btn" disabled={endorsing} on:click={() => dispatch("endorse")}>
                    {endorsing ? "Endorsing..." : "Endorse"}
                </button>
            {/if}
        {/if}
        <button class="vortex-install-btn" disabled={installing} on:click={() => dispatch("install")}>
            {installing ? "Preparing..." : installLabel}
        </button>
        {#if previewUrls.length === 0}
            <button
                class="preview-load-btn"
                disabled={loadingPreview}
                title="Load real preview from cached Nexus details"
                on:pointerdown={loadPreview}
                on:click={loadPreview}
            >
                {loadingPreview ? "Loading..." : previewNotice || "Preview"}
            </button>
        {/if}
        {#if conflict}
            <button class="conflict-review-btn" on:click={() => dispatch("reviewConflict")}>Review Conflict</button>
        {/if}
        <button class="row-detail-btn" on:click={() => dispatch("details")}>Details</button>
        <button on:click={() => dispatch("openPage")}>Open Page</button>
    {/snippet}
</NexusCardFrame>

<style>
    .thumbnail-frame {
        align-self: start;
        background: #101217;
        border-radius: 7px;
        height: 118px;
        min-width: 0;
        overflow: hidden;
        position: relative;
    }

    /* Named through the frame so these win over the page's button look. */
    .thumbnail-frame .thumbnail-button {
        background: transparent;
        border: 0;
        border-radius: 0;
        display: block;
        height: 100%;
        min-height: 0;
        padding: 0;
        width: 100%;
    }

    .nexus-img {
        background: #20242c;
        display: block;
        height: 100%;
        object-fit: cover;
        width: 100%;
    }

    .thumbnail-nav {
        align-items: center;
        background: rgba(0, 0, 0, 0.54);
        border: 1px solid rgba(255, 255, 255, 0.12);
        bottom: 0.45em;
        box-sizing: border-box;
        display: flex;
        gap: 0.25em;
        left: 0.45em;
        max-width: calc(100% - 0.9em);
        padding: 0.2em;
        position: absolute;
        right: 0.45em;
    }

    .thumbnail-frame .thumbnail-nav button,
    .thumbnail-frame .thumbnail-count button {
        align-items: center;
        background: rgba(255, 255, 255, 0.08);
        border: 1px solid rgba(255, 255, 255, 0.12);
        box-shadow: none;
        color: #eef0f4;
        display: flex;
        flex: 0 0 1.9em;
        font-size: 11px;
        font-weight: 600;
        height: 1.9em;
        justify-content: center;
        margin: 0;
        min-height: 0;
        min-width: 0;
        padding: 0;
        -webkit-mask-image: none;
        mask-image: none;
    }

    .thumbnail-frame .thumbnail-count button {
        background: rgba(128, 219, 180, 0.12);
        border-color: rgba(128, 219, 180, 0.28);
    }

    .thumbnail-count button:hover,
    .thumbnail-count button:focus-visible {
        background: rgba(128, 219, 180, 0.2);
        border-color: rgba(128, 219, 180, 0.5);
    }

    .thumbnail-nav span {
        align-items: center;
        color: #c9d0db;
        display: flex;
        flex: 1 1 auto;
        font-size: 11px;
        font-weight: 600;
        gap: 0.25em;
        justify-content: center;
        min-width: 0;
        text-align: center;
        white-space: nowrap;
    }

    .thumbnail-nav :global(.thumbnail-icon),
    .thumbnail-count :global(.thumbnail-icon) {
        display: block;
        flex: 0 0 auto;
        height: 1em;
        width: 1em;
    }

    .thumbnail-count {
        align-items: center;
        background: rgba(0, 0, 0, 0.56);
        border: 1px solid rgba(255, 255, 255, 0.12);
        box-sizing: border-box;
        color: #c9d0db;
        display: inline-flex;
        font-size: 11px;
        font-weight: 600;
        gap: 0.28em;
        left: 0.45em;
        max-width: calc(100% - 0.9em);
        min-height: 1.85em;
        overflow: hidden;
        padding: 0.2em 0.45em;
        position: absolute;
        pointer-events: auto;
        text-overflow: ellipsis;
        top: 0.45em;
        white-space: nowrap;
    }

    .thumbnail-count-action {
        gap: 0.32em;
        padding: 0.2em;
    }

    .thumbnail-preview-fetch {
        padding: 0.18em;
    }

    .thumbnail-frame .thumbnail-preview-fetch button {
        flex: 1 1 auto;
        gap: 0.28em;
        height: auto;
        justify-content: flex-start;
        min-height: 2.15em;
        padding: 0.24em 0.48em;
        width: 100%;
    }

    .thumbnail-preview-fetch button span {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .thumbnail-frame .thumbnail-preview-fetch button:disabled {
        cursor: progress;
        opacity: 0.82;
    }

    .thumbnail-count-label {
        align-items: center;
        display: inline-flex;
        gap: 0.28em;
        min-width: 0;
        padding: 0 0.16em;
    }

    .thumbnail-count-fallback {
        color: #aab3bd;
    }

    .category-source-badge {
        border: 1px solid rgba(128, 219, 180, 0.45);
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

    .thumbnail-nav,
    .thumbnail-count,
    .category-source-badge {
        border-radius: 7px;
    }

    :global(.nexus-embedded-store-preview) .thumbnail-frame {
        height: 94px;
    }
</style>
