<script lang="ts">
    import * as shell from "@tauri-apps/plugin-shell";
    import LucideChevronLeft from "~icons/lucide/chevron-left";
    import LucideChevronRight from "~icons/lucide/chevron-right";
    import LucideExternalLink from "~icons/lucide/external-link";
    import LucideImages from "~icons/lucide/images";
    import { fallbackPreviewUrl, showFallbackPreview } from "./modPreview";

    export let modName: string;
    export let urls: string[];
    export let index = 0;

    $: current = index >= 0 && index < urls.length ? index : 0;

    function step(by: number) {
        if (urls.length < 2) {
            return;
        }

        index = (current + by + urls.length) % urls.length;
    }

    async function openCurrent() {
        const url = urls[current];
        if (url) {
            await shell.open(url);
        }
    }
</script>

<div class="detail-media-frame">
    <img class="detail-img" src={urls[current] ?? fallbackPreviewUrl} on:error={showFallbackPreview} alt="" />
    {#if urls.length > 0}
        <div
            class="detail-media-nav"
            class:detail-media-nav-single={urls.length === 1}
            aria-label={`${modName} preview images`}
        >
            {#if urls.length > 1}
                <button
                    type="button"
                    aria-label="Previous detail preview image"
                    title="Previous preview image"
                    on:click|stopPropagation={() => step(-1)}
                >
                    <LucideChevronLeft class="detail-media-icon" aria-hidden="true" />
                </button>
            {/if}
            <span>
                <LucideImages class="detail-media-icon" aria-hidden="true" />{current + 1}/{urls.length}
            </span>
            {#if urls.length > 1}
                <button
                    type="button"
                    aria-label="Next detail preview image"
                    title="Next preview image"
                    on:click|stopPropagation={() => step(1)}
                >
                    <LucideChevronRight class="detail-media-icon" aria-hidden="true" />
                </button>
            {/if}
            <button
                type="button"
                aria-label="Open current detail preview image"
                title="Open current preview image"
                on:click|stopPropagation={openCurrent}
            >
                <LucideExternalLink class="detail-media-icon" aria-hidden="true" />
            </button>
        </div>
    {/if}
</div>
{#if urls.length > 1}
    <div class="detail-media-strip" aria-label={`${modName} preview thumbnails`}>
        {#each urls as url, i (url)}
            <button
                type="button"
                class="detail-media-thumb"
                class:detail-media-thumb-active={i === current}
                aria-label={`Show preview image ${i + 1} of ${urls.length}`}
                aria-pressed={i === current}
                on:click={() => (index = i)}
            >
                <img src={url} on:error={showFallbackPreview} alt="" />
                <span>{i + 1}</span>
            </button>
        {/each}
    </div>
{/if}

<style>
    .detail-media-frame {
        background: #171a21;
        border: 1px solid #303641;
        border-radius: 9px;
        box-sizing: border-box;
        flex: 0 0 auto;
        min-height: 180px;
        overflow: hidden;
        position: relative;
        width: 100%;
    }

    .detail-img {
        background: #171a21;
        display: block;
        height: clamp(180px, 24vh, 260px);
        object-fit: contain;
        width: 100%;
    }

    .detail-media-nav {
        align-items: center;
        background: rgba(0, 0, 0, 0.58);
        border: 1px solid rgba(255, 255, 255, 0.14);
        border-radius: 7px;
        bottom: 0.65em;
        box-sizing: border-box;
        display: flex;
        gap: 0.35em;
        left: 0.65em;
        max-width: min(17.5em, calc(100% - 1.3em));
        padding: 0.28em;
        position: absolute;
    }

    /* Named from the frame down so these outweigh the page's base button rule. */
    .detail-media-frame .detail-media-nav button {
        align-items: center;
        background: rgba(255, 255, 255, 0.08);
        border: 1px solid rgba(255, 255, 255, 0.14);
        box-shadow: none;
        color: #eef0f4;
        display: flex;
        flex: 0 0 2.15em;
        font-size: 12px;
        font-weight: 600;
        height: 2.15em;
        justify-content: center;
        margin: 0;
        min-height: 0;
        min-width: 0;
        padding: 0;
        -webkit-mask-image: none;
        mask-image: none;
    }

    .detail-media-nav-single {
        max-width: min(8.25em, calc(100% - 1.3em));
    }

    .detail-media-nav span {
        align-items: center;
        color: #c9d0db;
        display: flex;
        flex: 1 1 auto;
        font-size: 11px;
        font-weight: 600;
        gap: 0.25em;
        justify-content: center;
        min-width: 4em;
        text-align: center;
        white-space: nowrap;
    }

    .detail-media-nav :global(.detail-media-icon) {
        display: block;
        flex: 0 0 auto;
        height: 1em;
        width: 1em;
    }

    .detail-media-strip {
        display: flex;
        flex: 0 0 auto;
        gap: 0.45em;
        min-height: 0;
        overflow-x: auto;
        overflow-y: hidden;
        padding: 0 0 0.15em;
        scrollbar-width: thin;
    }

    .detail-media-strip .detail-media-thumb {
        background: #20242c;
        border: 1px solid rgba(255, 255, 255, 0.13);
        box-shadow: none;
        box-sizing: border-box;
        display: block;
        flex: 0 0 clamp(82px, 8vw, 118px);
        height: clamp(44px, 6vh, 66px);
        margin: 0;
        min-height: 0;
        min-width: 0;
        overflow: hidden;
        padding: 0;
        position: relative;
        -webkit-mask-image: none;
        mask-image: none;
    }

    .detail-media-strip .detail-media-thumb-active {
        border-color: #eeb66b;
    }

    .detail-media-strip img {
        display: block;
        height: 100%;
        object-fit: cover;
        opacity: 0.78;
        width: 100%;
    }

    .detail-media-strip .detail-media-thumb-active img {
        opacity: 1;
    }

    .detail-media-strip span {
        background: rgba(0, 0, 0, 0.62);
        bottom: 0.25em;
        color: #eef0f4;
        font-size: 11px;
        font-weight: 600;
        line-height: 1;
        padding: 0.18em 0.35em;
        position: absolute;
        right: 0.25em;
    }

    @media (max-width: 1080px) {
        .detail-media-frame,
        .detail-media-strip {
            order: 1;
        }

        .detail-media-frame {
            min-height: 190px;
        }

        .detail-img {
            height: 220px;
        }
    }
</style>
