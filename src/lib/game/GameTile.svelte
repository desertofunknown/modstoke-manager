<script lang="ts">
    import { artwork, type Game, type GameState } from "../games";
    import GameEmblem from "./GameEmblem.svelte";

    export let game: Game;
    export let state: GameState | undefined;

    $: source = artwork(state, game.tile.art);
    $: ({ x, y, width, ratio } = game.tile);
    // In shares of the tile: how large the whole picture is, and how far its corner sits outside the tile.
    $: placed = `width: ${100 / width}%; left: ${(0.5 - x / width) * 100}%; top: ${(0.5 - (y * ratio) / width) * 100}%`;
</script>

<span class="tile" aria-hidden="true">
    {#if source}
        <img src={source} alt="" style={placed} draggable="false" />
    {:else}
        <span class="emblem"><GameEmblem id={game.id} /></span>
    {/if}
</span>

<style>
    .tile {
        position: relative;
        display: grid;
        place-items: center;
        width: 100%;
        height: 100%;
        overflow: hidden;
        border-radius: inherit;
        background: #1b2029;
    }
    img {
        position: absolute;
        height: auto;
        max-width: none;
    }
    .emblem {
        width: 62%;
        color: var(--tile-accent);
    }
</style>
