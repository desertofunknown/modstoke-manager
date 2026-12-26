<script lang="ts">
    import LucideDownload from "~icons/lucide/circle-arrow-down";
    import LucideRefresh from "~icons/lucide/refresh-cw";
    import { questions } from "./dialog";
    import GameTile from "./game/GameTile.svelte";
    import { getOffers } from "./game/shop";
    import { games, place, refreshGames } from "./games";
    import { processing } from "./store";
    import {
        checkedAt,
        checking,
        checkUpdates,
        countUpdates,
        updateOffers,
        updates,
        type GameUpdates
    } from "./updates";

    let panel: HTMLDivElement;
    let isOpen = false;

    $: count = countUpdates($updates);
    $: busy = $processing || $questions.length > 0;

    async function update(found: GameUpdates) {
        panel.hidePopover();
        // Its workspace shows the result, and reads it again when it's open already.
        await getOffers(found.game.id, updateOffers(found), refreshGames);
    }

    function open(found: GameUpdates) {
        panel.hidePopover();
        place.set(found.game.id);
    }

    const time = (at: number) => new Date(at).toLocaleTimeString("en", { timeStyle: "short" });
</script>

{#if count || isOpen}
    <button
        class="pill"
        type="button"
        popovertarget="mod-updates"
        aria-expanded={isOpen}
        aria-label="{count} mod {count === 1 ? 'update' : 'updates'}"
        disabled={busy}
    >
        <LucideDownload aria-hidden="true" />
        {count} mod {count === 1 ? "update" : "updates"}
    </button>
{/if}
<div
    id="mod-updates"
    class="panel"
    popover="auto"
    role="dialog"
    aria-label="Mod updates"
    bind:this={panel}
    on:toggle={event => (isOpen = event.newState === "open")}
>
    <header>
        <h2>Mod updates</h2>
        <button
            class="look"
            class:looking={$checking}
            aria-label="Look again"
            title="Look again"
            disabled={$checking}
            on:click={checkUpdates}
        >
            <LucideRefresh aria-hidden="true" />
        </button>
    </header>
    {#each $updates as found (found.game.id)}
        {@const { game, mods } = found}
        {@const running = !!$games[game.id]?.running}
        <section style:--tile-accent={game.accent}>
            <div class="game">
                <span class="tile"><GameTile {game} state={$games[game.id]} /></span>
                <div>
                    <h3>{game.name}</h3>
                    {#if running}<small>Close the game to update</small>{/if}
                </div>
                {#if game.id === "sons"}
                    <button on:click={() => open(found)}>Open the store</button>
                {:else}
                    <button class="primary" disabled={busy || running} on:click={() => update(found)}>
                        {mods.length === 1 ? "Update" : `Update all ${mods.length}`}
                    </button>
                {/if}
            </div>
            <ul>
                {#each mods as mod (mod.id)}
                    <li>
                        <strong>{mod.name}</strong>
                        <span>
                            {mod.installed === mod.version
                                ? `New build of ${mod.version}`
                                : `${mod.installed} → ${mod.version}`}
                        </span>
                        {#each mod.news as text, index (index)}<p>{text}</p>{/each}
                    </li>
                {/each}
            </ul>
        </section>
    {:else}
        <p class="none">All your mods are up to date.</p>
    {/each}
    {#if $checkedAt}<footer>Last looked at {time($checkedAt)}</footer>{/if}
</div>

<style>
    .pill {
        display: inline-flex;
        align-items: center;
        gap: 7px;
        min-height: 26px;
        margin-right: 8px;
        padding: 0 12px 0 9px;
        border: 1px solid color-mix(in srgb, var(--accent) 34%, transparent);
        border-radius: 999px;
        background: color-mix(in srgb, var(--accent) 12%, transparent);
        box-shadow: none;
        color: var(--accent);
        font-size: 11px;
        font-weight: 600;
        white-space: nowrap;
    }
    .pill:enabled:hover,
    .pill[aria-expanded="true"] {
        border-color: var(--accent);
        background: color-mix(in srgb, var(--accent) 22%, transparent);
    }
    .pill :global(svg) {
        font-size: 14px;
    }
    .panel {
        position: fixed;
        inset: 46px 12px auto auto;
        box-sizing: border-box;
        width: min(430px, calc(100vw - 24px));
        max-height: calc(100vh - 70px);
        margin: 0;
        padding: 18px 20px 14px;
        overflow: auto;
        border: 1px solid rgba(255, 255, 255, 0.12);
        border-radius: 14px;
        /* Some skins have panels that let the page through. */
        background: linear-gradient(var(--surface-panel) 0 0) #14171d;
        box-shadow: 0 28px 80px rgba(0, 0, 0, 0.6);
        color: var(--text-primary);
        text-align: left;
    }
    .panel:popover-open {
        animation: drop 0.16s cubic-bezier(0.16, 0.84, 0.3, 1);
    }
    header,
    .game {
        display: flex;
        align-items: center;
        gap: 12px;
    }
    header {
        justify-content: space-between;
    }
    h2,
    h3,
    p {
        margin: 0;
    }
    h2 {
        font-size: 15px;
    }
    h3 {
        font-size: 13px;
        font-weight: 600;
        line-height: 1.35;
    }
    .look {
        display: grid;
        place-items: center;
        width: 32px;
        min-height: 32px;
        padding: 0;
        border-color: transparent;
        background: transparent;
        box-shadow: none;
        color: var(--text-secondary);
    }
    .looking :global(svg) {
        animation: turn 0.9s linear infinite;
    }
    section {
        margin-top: 14px;
        padding-top: 14px;
        border-top: 1px solid var(--border-subtle);
    }
    .tile {
        flex-shrink: 0;
        width: 34px;
        height: 34px;
        border-radius: 9px;
    }
    .game > div {
        flex: 1 1 auto;
        min-width: 0;
    }
    .game button {
        flex-shrink: 0;
        min-height: 32px;
        font-size: 12px;
    }
    .primary {
        border-color: transparent;
        background: var(--accent);
        color: var(--on-accent);
        font-weight: 650;
    }
    .primary:enabled:hover {
        border-color: transparent;
        background: var(--accent-strong);
        color: var(--on-accent);
    }
    ul {
        display: flex;
        flex-direction: column;
        gap: 12px;
        margin: 12px 0 0;
        padding: 0 0 0 46px;
        list-style: none;
    }
    li {
        display: flex;
        flex-wrap: wrap;
        align-items: baseline;
        justify-content: space-between;
        gap: 2px 12px;
        font-size: 13px;
    }
    li strong {
        font-weight: 600;
        overflow-wrap: anywhere;
    }
    li span,
    small,
    footer {
        color: var(--text-secondary);
        font-size: 12px;
    }
    li span {
        font-variant-numeric: tabular-nums;
    }
    li p {
        flex-basis: 100%;
        color: var(--text-secondary);
        font-size: 12px;
        line-height: 1.5;
    }
    .none {
        padding: 18px 0 8px;
        color: var(--text-secondary);
        font-size: 13px;
    }
    footer {
        margin-top: 16px;
        font-size: 11px;
    }
    @keyframes drop {
        from {
            opacity: 0;
            transform: translateY(-6px);
        }
    }
    @keyframes turn {
        to {
            transform: rotate(1turn);
        }
    }
    @media (prefers-reduced-motion: reduce) {
        .panel:popover-open,
        .looking :global(svg) {
            animation: none;
        }
    }
</style>
