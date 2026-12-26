<script lang="ts">
    import { getVersion } from "@tauri-apps/api/app";
    import { invoke } from "@tauri-apps/api/core";
    import * as dialog from "../lib/dialog";
    import LucideSettings from "~icons/lucide/settings";
    import { GAMES, games, place, refreshGames, type Game } from "../lib/games";
    import { runOperation } from "../lib/operation";
    import { gameSkin, SKIN_CHOICES, skinChoice } from "../lib/skins";
    import { processing } from "../lib/store";
    import { updateNotices } from "../lib/updates";
    import ModSwitch from "../lib/game/ModSwitch.svelte";

    async function setLocation(game: Game, executable: string | null) {
        await runOperation(game.name, `Looking at ${game.name}...`, () =>
            invoke("set_game_location", { id: game.id, executable })
        );
        await refreshGames();
    }

    async function choose(game: Game) {
        const executable = await dialog.open({
            title: `Find ${game.name}`,
            filters: [{ name: game.executable, extensions: ["exe"] }]
        });
        if (typeof executable === "string") await setLocation(game, executable);
    }
</script>

<div class="settings-page">
    <header class="page-heading">
        <div>
            <p class="eyebrow">Manager</p>
            <h1>Settings</h1>
            <p class="page-description">For the Manager itself. Each game has its own settings in its workspace.</p>
        </div>
        <span class="workspace-mark" aria-hidden="true"><LucideSettings /></span>
    </header>

    <fieldset class="settings-group">
        <legend>Skin</legend>
        {#each SKIN_CHOICES as choice}
            <label class="skin-option" class:selected={$skinChoice === choice.id}>
                <input type="radio" name="skin" value={choice.id} bind:group={$skinChoice} />
                <span><strong>{choice.label}</strong><small>{choice.description}</small></span>
            </label>
        {/each}
        {#if $skinChoice !== "modstoke" && $gameSkin.status === "reading"}
            <p class="skin-note">Reading the Sons of the Forest skin from your game files.</p>
        {:else if $skinChoice !== "modstoke" && $gameSkin.status === "unavailable"}
            <p class="skin-note">
                {$gameSkin.problem} Until the Manager can read your game files, it uses the Modstoke skin.
            </p>
        {/if}
    </fieldset>

    <section class="settings-group" aria-labelledby="settings-games">
        <h2 id="settings-games">Games</h2>
        {#each GAMES as game (game.id)}
            {@const state = $games[game.id]}
            <div class="game">
                <span class="where">
                    <strong>{game.name}</strong><small>{state?.folder ?? "Not found on this PC"}</small>
                </span>
                {#if game.id === "sons"}
                    <button on:click={() => place.set("sons")}>Choose in its workspace</button>
                {:else}
                    {#if state?.executable && !state.fromSteam}
                        <button disabled={$processing} on:click={() => setLocation(game, null)}>
                            Use Steam's copy
                        </button>
                    {/if}
                    <button disabled={$processing} on:click={() => choose(game)}>
                        {state?.executable ? "Change" : "Find it"}
                    </button>
                {/if}
            </div>
        {/each}
    </section>

    <section class="settings-group" aria-labelledby="settings-updates">
        <h2 id="settings-updates">Mod updates</h2>
        <div class="game">
            <span class="where">
                <strong>Windows notifications</strong>
                <small>
                    The Manager looks for mod updates every half hour while it's open. This tells you about new ones
                    when it's behind other windows.
                </small>
            </span>
            <ModSwitch
                on={$updateNotices}
                label="Windows notifications for mod updates"
                onChange={on => ($updateNotices = on)}
            />
        </div>
    </section>

    <section class="settings-group" aria-labelledby="settings-about">
        <h2 id="settings-about">About</h2>
        {#await getVersion() then version}<p class="about">Modstoke Manager {version} by OpenACAI.</p>{/await}
        <p class="about">
            An independent mod manager under the GPL, version 3 or later. Not affiliated with the games' makers. Covers
            and logos come from Steam's own files on this PC.
        </p>
    </section>
</div>

<style>
    .settings-page {
        display: flex;
        flex-direction: column;
        gap: 22px;
        width: 100%;
        max-width: 760px;
        min-width: 0;
        text-align: left;
    }
    .page-heading {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 20px;
        padding: 3px 0 1px;
    }
    .eyebrow {
        margin: 0 0 7px;
        color: var(--text-secondary);
        font-size: 11px;
        font-weight: 600;
        letter-spacing: 1.1px;
        text-transform: uppercase;
    }
    h1 {
        margin: 0;
    }
    .page-description {
        margin: 9px 0 0;
        color: var(--text-secondary);
        font-size: 13px;
    }
    .workspace-mark {
        display: grid;
        place-items: center;
        width: 46px;
        height: 46px;
        border: 1px solid var(--border-subtle);
        border-radius: 10px;
        background: var(--surface-panel);
        color: var(--accent);
        flex-shrink: 0;
    }
    .workspace-mark :global(svg) {
        width: 22px;
        height: 22px;
    }
    .settings-group {
        min-width: 0;
        margin: 0;
        padding: 20px 22px 16px;
        background: var(--surface-panel);
        border: 1px solid var(--border-subtle);
        border-radius: 10px;
    }
    h2 {
        margin: 0 0 10px;
        font-size: 15px;
    }
    .game {
        display: flex;
        align-items: center;
        gap: 9px;
        padding: 9px 13px;
    }
    .where {
        flex: 1 1 auto;
        min-width: 0;
        overflow-wrap: anywhere;
    }
    .where strong,
    .where small {
        display: block;
        font-size: 13px;
        font-weight: 600;
    }
    .where small {
        margin-top: 3px;
        color: var(--text-secondary);
        font-size: 12px;
        font-weight: 400;
    }
    .game button {
        flex: none;
        font-size: 12px;
        white-space: nowrap;
    }
    .about {
        margin: 0 13px 6px;
        color: var(--text-secondary);
        font-size: 12px;
    }
    legend {
        float: left;
        width: 100%;
        margin-bottom: 10px;
        padding: 0;
        font-size: 15px;
        font-weight: 600;
    }
    .skin-option {
        display: flex;
        align-items: flex-start;
        gap: 12px;
        padding: 11px 13px;
        margin-bottom: 4px;
        border: 1px solid transparent;
        border-radius: 8px;
        cursor: pointer;
    }
    .skin-option:hover {
        background: var(--surface-raised);
    }
    .skin-option.selected {
        background: var(--accent-soft);
        border-color: rgba(238, 182, 107, 0.2);
    }
    .skin-option input {
        flex-shrink: 0;
        width: 16px;
        height: 16px;
        margin: 2px 0 0;
        padding: 0;
        accent-color: var(--accent);
        cursor: pointer;
    }
    .skin-option strong {
        display: block;
        font-size: 13px;
        font-weight: 600;
    }
    .skin-option small {
        display: block;
        margin-top: 3px;
        color: var(--text-secondary);
        font-size: 12px;
    }
    .skin-note {
        margin: 8px 13px 2px;
        color: var(--text-secondary);
        font-size: 12px;
    }
    @media (max-width: 760px) {
        .workspace-mark {
            display: none;
        }
        .settings-group {
            padding: 16px 16px 12px;
        }
    }
</style>
