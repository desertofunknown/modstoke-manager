<script lang="ts">
    import type { Game } from "../games";

    export let title = "";
    export let description = "";
    /** Given on a game's front page, which names its makers. */
    export let game: Game | null = null;
</script>

<div class="game-page">
    {#if title}
        <header class="page-heading">
            <div>
                <h1>{title}</h1>
                {#if description}<p>{description}</p>{/if}
            </div>
            <div class="actions"><slot name="actions" /></div>
        </header>
    {/if}
    <slot />
    {#if game}
        <footer>
            <span>Independent tools by OpenACAI. Not affiliated with {game.publisher}.</span>
            <a href="https://modstoke.com" target="_blank" rel="noreferrer">modstoke.com</a>
        </footer>
    {/if}
</div>

<!-- The parts every game's pages are made of. -->
<style>
    .game-page {
        display: flex;
        flex: 1 0 auto;
        flex-direction: column;
        gap: 18px;
        width: 100%;
        min-width: 0;
        max-width: 1180px;
        margin: 0 auto;
        text-align: left;
    }
    .page-heading {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        justify-content: space-between;
        gap: 14px 20px;
        padding: 3px 0 5px;
    }
    h1 {
        margin: 0;
    }
    footer {
        display: flex;
        flex-wrap: wrap;
        justify-content: space-between;
        gap: 6px 20px;
        margin-top: auto;
        padding-top: 4px;
        color: #7d8797;
        font-size: 11px;
    }
    .page-heading p {
        margin: 8px 0 0;
        max-width: 640px;
    }
    .game-page :global(:is(h2, h3, p)) {
        margin: 0;
    }
    .game-page :global(h2) {
        font-size: 15px;
        line-height: 1.4;
    }
    .game-page :global(p) {
        color: var(--text-secondary);
        font-size: 13px;
        line-height: 1.55;
    }
    .game-page :global(.eyebrow) {
        color: var(--accent);
        font-size: 11px;
        font-weight: 600;
        letter-spacing: 1.1px;
        text-transform: uppercase;
    }
    .game-page :global(.card) {
        display: flex;
        flex-direction: column;
        gap: 10px;
        min-width: 0;
        padding: 20px 22px;
        border: 1px solid var(--border-subtle);
        border-radius: 12px;
        background: var(--surface-panel);
    }
    .game-page :global(.card.across) {
        flex-flow: row wrap;
        align-items: center;
        justify-content: space-between;
        gap: 14px 24px;
    }
    .game-page :global(.card.across > .copy) {
        display: flex;
        flex: 1 1 340px;
        flex-direction: column;
        gap: 7px;
        min-width: 0;
    }
    .game-page :global(.card.problem) {
        border-color: color-mix(in srgb, #f0a35e 42%, transparent);
    }
    .game-page :global(.actions) {
        display: flex;
        flex-wrap: wrap;
        gap: 9px;
    }
    .game-page :global(.actions button) {
        display: inline-flex;
        align-items: center;
        gap: 8px;
    }
    .game-page :global(.primary) {
        border-color: transparent;
        background: var(--accent);
        color: var(--on-accent);
        font-weight: 650;
    }
    .game-page :global(.primary:enabled:hover) {
        border-color: transparent;
        background: var(--accent-strong);
        color: var(--on-accent);
    }
    .game-page :global(code) {
        color: var(--text-secondary);
        font-family: Consolas, monospace;
        font-size: 12px;
        overflow-wrap: anywhere;
        user-select: text;
    }
</style>
