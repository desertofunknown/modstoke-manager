<script context="module" lang="ts">
    import type { Component } from "svelte";

    export type GamePage = { id: string; label: string; group: string; icon: Component; updates?: number };
</script>

<script lang="ts">
    import { artwork, games, type Game } from "../games";
    import PlayButton from "./PlayButton.svelte";

    export let game: Game;
    export let list: GamePage[];
    export let current: string;
    export let onSelect: (id: string) => void;
    export let playNote = "";
    export let playDisabled = false;

    const buttons: Record<string, HTMLButtonElement> = {};

    $: state = $games[game.id];
    $: hero = artwork(state, "hero.jpg");
    $: logo = artwork(state, "logo.png");

    function onKeyDown(event: KeyboardEvent) {
        const index = list.findIndex(page => page.id === current);
        const steps: Record<string, number> = {
            ArrowLeft: index - 1,
            ArrowUp: index - 1,
            ArrowRight: index + 1,
            ArrowDown: index + 1,
            Home: 0,
            End: -1
        };
        if (!(event.key in steps)) return;
        event.preventDefault();
        const next = list.at(steps[event.key] % list.length)!.id;
        onSelect(next);
        buttons[next]?.focus();
    }
</script>

<aside class="sidebar" aria-label={game.name}>
    <div class="banner" class:plain={!hero}>
        {#if hero}<img class="hero" src={hero} alt="" style:object-position={game.focus} draggable="false" />{/if}
        {#if logo}<img
                class="logo"
                src={logo}
                alt={game.name}
                style:object-view-box="inset({game.logoEdges})"
                draggable="false"
            />{:else}<strong>
                {game.name}
            </strong>{/if}
    </div>
    <slot />
    <div class="tabs" role="tablist" aria-label="{game.name} pages" aria-orientation="vertical">
        {#each list as page, index (page.id)}
            {#if index === 0 || list[index - 1].group !== page.group}
                <span class="group" role="presentation">{page.group}</span>
            {/if}
            <button
                type="button"
                id="{game.id}-tab-{page.id}"
                class="tab"
                class:current={page.id === current}
                tabindex={page.id === current ? 0 : -1}
                role="tab"
                aria-selected={page.id === current}
                aria-controls="{game.id}-panel-{page.id}"
                bind:this={buttons[page.id]}
                on:click={() => onSelect(page.id)}
                on:keydown={onKeyDown}
            >
                <page.icon aria-hidden="true" />
                <span>{page.label}</span>
                {#if page.updates}
                    <span class="updates" title="{page.updates} to update">{page.updates}</span>
                {/if}
            </button>
        {/each}
    </div>
    <div class="foot">
        <PlayButton {game} note={playNote} disabled={playDisabled} />
    </div>
</aside>

<style>
    .sidebar {
        display: flex;
        flex: 0 0 216px;
        flex-direction: column;
        box-sizing: border-box;
        min-height: 0;
        overflow-y: auto;
        border-right: 1px solid var(--border-subtle);
        background: var(--sidebar-surface);
    }
    .banner {
        position: relative;
        display: flex;
        flex: 0 0 132px;
        align-items: flex-end;
        padding: 0 18px 14px;
        overflow: hidden;
    }
    .banner strong {
        position: relative;
        font-size: 18px;
        line-height: 1.2;
    }
    .hero {
        position: absolute;
        inset: 0;
        width: 100%;
        height: 100%;
        object-fit: cover;
        mask-image: linear-gradient(180deg, #000 35%, transparent 98%);
        opacity: 0.8;
    }
    .logo {
        position: relative;
        max-width: 148px;
        max-height: 66px;
        object-fit: contain;
        object-position: left bottom;
        filter: drop-shadow(0 3px 10px rgba(0, 0, 0, 0.75));
    }
    .tabs {
        display: flex;
        flex-direction: column;
        gap: 3px;
        padding: 0 12px 16px;
    }
    .group {
        padding: 15px 12px 5px;
        color: #7d8797;
        font-size: 10px;
        font-weight: 600;
        letter-spacing: 1.3px;
        text-transform: uppercase;
    }
    .tab {
        display: flex;
        align-items: center;
        gap: 10px;
        width: 100%;
        min-height: 40px;
        padding: 9px 12px;
        border: 1px solid transparent;
        border-radius: 8px;
        background: transparent;
        box-shadow: none;
        color: var(--text-secondary);
        font-size: 13px;
        font-weight: 500;
        text-align: left;
    }
    .tab :global(svg) {
        flex-shrink: 0;
        width: 18px;
        height: 18px;
    }
    .tab:enabled:hover {
        border-color: transparent;
        background: var(--surface-raised);
        color: var(--text-primary);
    }
    .tab.current {
        border-color: color-mix(in srgb, var(--accent) 16%, transparent);
        background: var(--accent-soft);
        color: var(--accent);
    }
    .updates {
        min-width: 20px;
        box-sizing: border-box;
        margin-left: auto;
        padding: 1px 6px;
        border-radius: 10px;
        background: var(--accent);
        color: var(--on-accent);
        font-size: 11px;
        font-weight: 700;
        line-height: 18px;
        text-align: center;
    }
    .foot {
        position: sticky;
        bottom: 0;
        display: grid;
        margin-top: auto;
        padding: 14px 12px;
        background: linear-gradient(180deg, transparent, var(--sidebar-foot) 26%);
    }
    @media (max-width: 1080px) {
        .sidebar {
            flex-basis: 188px;
        }
    }
</style>
