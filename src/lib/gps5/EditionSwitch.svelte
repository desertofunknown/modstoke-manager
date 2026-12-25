<script context="module" lang="ts">
    // Another edition brings its own workspace, where the switch keeps the focus.
    let switched = false;
</script>

<script lang="ts">
    import { onMount } from "svelte";
    import { EDITIONS, games, missingText, modsText, place, type Game, type GameId, type GameState } from "../games";
    import { lacksLoader, views } from "../game/shop";
    import { processing } from "../store";

    export let game: Game;

    const buttons: Partial<Record<GameId, HTMLButtonElement>> = {};

    onMount(() => {
        if (switched) buttons[game.id]?.focus();
        switched = false;
    });

    function open(id: GameId) {
        if (id === game.id) return;
        switched = true;
        place.set(id);
    }

    function standing(state: GameState | undefined, lacking: boolean): string {
        if (!state?.executable) return missingText(state);
        if (state.running) return "Running";
        return lacking ? "No loader yet" : modsText(state);
    }
</script>

<nav aria-label="Editions">
    {#each EDITIONS as { id, name, edition } (id)}
        {@const state = $games[id]}
        {@const text = standing(state, lacksLoader(state, $views[id]))}
        <button
            bind:this={buttons[id]}
            class:here={id === game.id}
            class:missing={!state?.executable}
            aria-current={id === game.id ? "page" : undefined}
            aria-label="{name}: {text}"
            title="{name}&#10;{text}"
            disabled={$processing}
            on:click={() => open(id)}
        >
            {edition}
            {#if state?.running}<span class="running"></span>{/if}
            {#if state && state.downloading !== null}
                <span class="download" style:--done="{state.downloading}%"></span>
            {/if}
        </button>
    {/each}
</nav>

<style>
    nav {
        display: grid;
        grid-auto-columns: 1fr;
        grid-auto-flow: column;
        flex-shrink: 0;
        gap: 3px;
        margin: 12px 12px 0;
        padding: 3px;
        border: 1px solid var(--border-subtle);
        border-radius: 10px;
        background: rgba(0, 0, 0, 0.24);
    }
    button {
        position: relative;
        min-height: 30px;
        padding: 0;
        overflow: hidden;
        border: 1px solid transparent;
        border-radius: 7px;
        background: transparent;
        box-shadow: none;
        color: var(--text-primary);
        font-size: 12px;
        font-weight: 600;
        font-variant-numeric: tabular-nums;
    }
    button:enabled:hover {
        border-color: transparent;
        background: var(--surface-raised);
        color: var(--text-primary);
    }
    .missing,
    .missing:enabled:hover {
        color: #8b95a5;
        font-weight: 500;
    }
    .here,
    .here:enabled:hover {
        border-color: color-mix(in srgb, var(--accent) 22%, transparent);
        background: var(--accent-soft);
        color: var(--accent);
    }
    .running {
        position: absolute;
        top: 5px;
        right: 5px;
        width: 6px;
        height: 6px;
        border-radius: 50%;
        background: #63d68b;
    }
    .download {
        position: absolute;
        inset: auto 6px 3px;
        height: 2px;
        border-radius: 1px;
        background: linear-gradient(90deg, var(--accent) var(--done), rgba(255, 255, 255, 0.16) var(--done));
    }
</style>
