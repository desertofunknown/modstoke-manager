<script lang="ts">
    import { artwork, games, type Game } from "../games";
    import GameEmblem from "./GameEmblem.svelte";

    export let game: Game;
    export let large = false;

    $: state = $games[game.id];
    $: hero = artwork(state, "hero.jpg");
    $: logo = artwork(state, "logo.png");
</script>

<header class="hero" class:large>
    {#if hero}<img class="art" src={hero} alt="" draggable="false" />{:else}<span class="emblem">
            <GameEmblem id={game.id} />
        </span>{/if}
    <div class="copy">
        <h1>
            {#if logo}<img
                    class="logo"
                    src={logo}
                    alt={game.name}
                    style:object-view-box="inset({game.logoEdges})"
                    draggable="false"
                />{:else}{game.name}{/if}
        </h1>
        <slot />
    </div>
</header>

<style>
    .hero {
        position: relative;
        display: flex;
        flex-shrink: 0;
        align-items: flex-end;
        min-height: 226px;
        overflow: hidden;
        border: 1px solid var(--border-subtle);
        border-radius: 14px;
        background:
            radial-gradient(circle at 85% 20%, color-mix(in srgb, var(--accent) 22%, transparent), transparent 55%),
            #0c0e12;
        isolation: isolate;
    }
    .hero.large {
        min-height: clamp(280px, 42vh, 400px);
    }
    .art {
        position: absolute;
        inset: 0;
        z-index: -2;
        width: 100%;
        height: 100%;
        object-fit: cover;
        object-position: 50% 32%;
        animation: arrive 1.1s cubic-bezier(0.16, 0.84, 0.3, 1);
    }
    .emblem {
        position: absolute;
        top: -14%;
        right: 4%;
        z-index: -2;
        height: 128%;
        aspect-ratio: 1;
        color: color-mix(in srgb, var(--accent) 46%, #0c0e12);
    }
    .hero::after {
        content: "";
        position: absolute;
        inset: 0;
        z-index: -1;
        background:
            linear-gradient(90deg, rgba(8, 10, 13, 0.94), rgba(8, 10, 13, 0.74) 36%, transparent 74%),
            linear-gradient(0deg, rgba(8, 10, 13, 0.88), transparent 66%);
    }
    .copy {
        display: flex;
        flex-direction: column;
        align-items: flex-start;
        gap: 14px;
        min-width: 0;
        padding: 26px 28px;
        text-align: left;
    }
    .copy :global(p) {
        max-width: 560px;
        color: #dfe4ec;
        text-shadow: 0 1px 10px #000;
    }
    h1 {
        margin: 0;
        font-size: clamp(26px, 3vw, 38px);
        line-height: 1.1;
    }
    .logo {
        display: block;
        max-width: min(300px, 40vw);
        max-height: 96px;
        object-fit: contain;
        object-position: left bottom;
        filter: drop-shadow(0 4px 18px rgba(0, 0, 0, 0.7));
    }
    .large .logo {
        max-width: min(380px, 44vw);
        max-height: 132px;
    }
    @keyframes arrive {
        from {
            opacity: 0;
            transform: scale(1.045);
        }
    }
</style>
