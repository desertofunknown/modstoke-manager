<script lang="ts">
    import LucideSettings from "~icons/lucide/settings";
    import { EDITIONS, GAMES, games, openEdition, place, type Game, type Place } from "../games";
    import { questions } from "../dialog";
    import { processing } from "../store";
    import { countUpdates, updates } from "../updates";
    import GameTile from "./GameTile.svelte";

    // The editions of Geo-Political Simulator 5 share one stop.
    $: found = GAMES.filter(game =>
        game.edition ? game.id === $openEdition : $games[game.id]?.executable || $place === game.id
    );
    $: running = new Set(found.filter(game => isRunning(game, $games)));

    /** Whose picture a stop has. The editions keep that of the first one, unless Steam has no picture of it. */
    function face(game: Game, states: typeof $games): Game {
        const [first] = EDITIONS;
        return game.edition && states[first.id]?.art.includes(first.tile.art) ? first : game;
    }

    function isRunning(game: Game, states: typeof $games): boolean {
        return (game.edition ? EDITIONS : [game]).some(({ id }) => states[id]?.running);
    }

    /** The updates behind a stop, for the editions those of all of them. */
    function waiting(game: Game, found: typeof $updates): number {
        return countUpdates(found.filter(other => other.game === game || (game.edition && other.game.edition)));
    }

    function label(game: Game, isOn: boolean, count: number): string {
        const name = game.edition ? EDITIONS[0].name : game.name;
        const updates = count ? `${count} mod ${count === 1 ? "update" : "updates"}` : "";
        return [name, isOn && "running", updates].filter(Boolean).join(", ");
    }

    function onKeyDown(event: KeyboardEvent) {
        if ($processing || $questions.length || !event.ctrlKey || event.altKey || event.shiftKey || event.metaKey)
            return;
        const next: Place | undefined = event.key === "0" ? "library" : found[Number(event.key) - 1]?.id;
        if (!next) return;
        event.preventDefault();
        place.set(next);
    }
</script>

<svelte:window on:keydown={onKeyDown} />

<nav class="rail" aria-label="Games">
    <button
        class="stop home"
        class:here={$place === "library"}
        aria-current={$place === "library" ? "page" : undefined}
        aria-label="Library"
        on:click={() => place.set("library")}
    >
        <img src="/modstoke-mark.svg" alt="" draggable="false" />
        <span class="tip" aria-hidden="true">Library <kbd>Ctrl 0</kbd></span>
    </button>
    <span class="divider" aria-hidden="true"></span>
    {#each found as game, index (game.id)}
        {@const count = waiting(game, $updates)}
        <button
            class="stop"
            class:here={$place === game.id}
            style:--tile-accent={game.accent}
            aria-current={$place === game.id ? "page" : undefined}
            aria-label={label(game, running.has(game), count)}
            on:click={() => place.set(game.id)}
        >
            <GameTile game={face(game, $games)} state={$games[face(game, $games).id]} />
            {#if running.has(game)}<span class="running" aria-hidden="true"></span>{/if}
            {#if count}<span class="count" aria-hidden="true">{count}</span>{/if}
            <span class="tip" aria-hidden="true">{label(game, false, count)} <kbd>Ctrl {index + 1}</kbd></span>
        </button>
    {/each}
    <button
        class="stop settings"
        class:here={$place === "settings"}
        aria-current={$place === "settings" ? "page" : undefined}
        aria-label="Manager settings"
        on:click={() => place.set("settings")}
    >
        <LucideSettings aria-hidden="true" />
        <span class="tip" aria-hidden="true">Settings</span>
    </button>
</nav>

<style>
    .rail {
        position: relative;
        z-index: 3;
        display: flex;
        flex: 0 0 68px;
        flex-direction: column;
        align-items: center;
        gap: 12px;
        padding: 16px 0 14px;
        border-right: 1px solid var(--border-subtle);
        background: var(--rail-surface);
    }
    .stop {
        --tile-accent: var(--accent);
        position: relative;
        display: grid;
        place-items: center;
        width: 44px;
        height: 44px;
        min-height: 0;
        padding: 0;
        border: 0;
        border-radius: 13px;
        background: transparent;
        box-shadow: none;
        opacity: 0.72;
        transition:
            opacity 0.16s ease,
            border-radius 0.16s ease,
            box-shadow 0.16s ease;
    }
    .stop:enabled:hover,
    .stop.here {
        opacity: 1;
        background: transparent;
    }
    .stop.here {
        box-shadow:
            0 0 0 2px var(--rail-base),
            0 0 0 4px var(--tile-accent);
    }
    .stop::before {
        content: "";
        position: absolute;
        left: -12px;
        width: 4px;
        height: 0;
        border-radius: 0 4px 4px 0;
        background: var(--tile-accent);
        transition: height 0.16s ease;
    }
    .stop:hover::before {
        height: 14px;
    }
    .stop.here::before {
        height: 30px;
    }
    .home img {
        width: 44px;
        height: 44px;
        border-radius: inherit;
    }
    .divider {
        width: 26px;
        height: 1px;
        background: var(--border-subtle);
    }
    .settings {
        margin-top: auto;
        color: var(--text-secondary);
    }
    .settings.here {
        color: var(--accent);
    }
    .settings :global(svg) {
        width: 20px;
        height: 20px;
    }
    .running {
        position: absolute;
        right: -3px;
        bottom: -3px;
        width: 11px;
        height: 11px;
        border: 3px solid var(--rail-base);
        border-radius: 50%;
        background: #63d68b;
    }
    .count {
        position: absolute;
        top: -6px;
        right: -6px;
        min-width: 18px;
        padding: 0 4px;
        border: 3px solid var(--rail-base);
        border-radius: 999px;
        box-sizing: content-box;
        background: var(--tile-accent);
        color: #14171d;
        font-size: 11px;
        font-weight: 700;
        line-height: 16px;
        text-align: center;
    }
    .tip {
        position: absolute;
        left: calc(100% + 14px);
        z-index: 5;
        display: flex;
        align-items: center;
        gap: 9px;
        padding: 7px 11px;
        border: 1px solid var(--border-subtle);
        border-radius: 8px;
        background: #0b0d11;
        box-shadow: 0 8px 26px rgba(0, 0, 0, 0.5);
        color: var(--text-primary);
        font-size: 12px;
        font-weight: 600;
        white-space: nowrap;
        pointer-events: none;
        opacity: 0;
        transform: translateX(-4px);
        transition:
            opacity 0.12s ease,
            transform 0.12s ease;
    }
    .stop:hover .tip,
    .stop:focus-visible .tip {
        opacity: 1;
        transform: none;
    }
    kbd {
        padding: 1px 5px;
        border-radius: 4px;
        background: rgba(255, 255, 255, 0.09);
        color: var(--text-secondary);
        font: inherit;
        font-size: 10px;
    }
</style>
