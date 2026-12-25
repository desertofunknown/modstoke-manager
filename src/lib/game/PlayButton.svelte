<script lang="ts">
    import LucidePlay from "~icons/lucide/play";
    import { games, type Game } from "../games";
    import { launch, starting } from "../launchGame";
    import { processing } from "../store";

    export let game: Game;
    /** What the second line says while the game is closed. */
    export let note = "";
    export let disabled = false;

    $: state = $games[game.id];
    $: opening = $starting === game.id;
</script>

<button
    class="play"
    class:running={state?.running}
    disabled={disabled || $processing || !state?.executable || state.running || opening}
    on:click={() => launch(game.id)}
>
    {#if state?.running}
        <span class="dot" aria-hidden="true"></span>
        <span>Running<small>Close it to change mods</small></span>
    {:else}
        <LucidePlay aria-hidden="true" />
        <span>
            {opening ? "Starting…" : "Play"}{#if note && state?.executable}<small>{note}</small>{/if}
        </span>
    {/if}
</button>

<style>
    .play {
        display: flex;
        align-items: center;
        gap: 13px;
        min-height: 50px;
        padding: 8px 18px;
        border: 0;
        border-radius: 10px;
        background: var(--accent);
        box-shadow: 0 10px 28px -14px var(--accent);
        color: var(--on-accent);
        font-size: 15px;
        font-weight: 700;
        line-height: 1.15;
        text-align: left;
    }
    .play:enabled:hover {
        background: var(--accent-strong);
        color: var(--on-accent);
    }
    .play:enabled:active {
        background: var(--accent);
    }
    .play :global(svg) {
        flex-shrink: 0;
        width: 17px;
        height: 17px;
    }
    .play :global(svg path) {
        fill: currentColor;
    }
    small {
        display: block;
        margin-top: 4px;
        font-size: 11px;
        font-weight: 500;
        opacity: 0.78;
    }
    .play.running {
        border: 1px solid rgba(99, 214, 139, 0.35);
        background: rgba(99, 214, 139, 0.1);
        box-shadow: none;
        color: #a9e8c0;
        opacity: 1;
    }
    .dot {
        flex-shrink: 0;
        width: 9px;
        height: 9px;
        border-radius: 50%;
        background: #63d68b;
        box-shadow: 0 0 0 4px rgba(99, 214, 139, 0.18);
    }
</style>
