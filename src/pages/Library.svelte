<script lang="ts">
    import { invoke } from "@tauri-apps/api/core";
    import * as dialog from "../lib/dialog";
    import LucideArrowRight from "~icons/lucide/arrow-right";
    import LucidePlay from "~icons/lucide/play";
    import LucideRefresh from "~icons/lucide/refresh-cw";
    import LucideSearch from "~icons/lucide/search";
    import GameEmblem from "../lib/game/GameEmblem.svelte";
    import GameHero from "../lib/game/GameHero.svelte";
    import GameTile from "../lib/game/GameTile.svelte";
    import PlayButton from "../lib/game/PlayButton.svelte";
    import { formatSizeKb } from "../lib/format";
    import {
        artwork,
        EDITIONS,
        GAMES,
        games,
        gamesError,
        gamesReady,
        missingText,
        modsText,
        place,
        playedAgo,
        recentGame,
        refreshGames,
        type Game,
        type GameState
    } from "../lib/games";
    import { findLoaders, lacksLoader, views } from "../lib/game/shop";
    import { addInstallationProfile } from "../lib/installationProfiles";
    import { launch, starting } from "../lib/launchGame";
    import { runOperation } from "../lib/operation";
    import { processing, storeChannel } from "../lib/store";
    import { updates } from "../lib/updates";
    import { openWebLink } from "../lib/utils";

    let looking = false;

    $: installed = GAMES.filter(game => $games[game.id]?.executable);
    $: missing = $gamesReady ? GAMES.filter(game => !$games[game.id]?.executable && isWorthShowing(game)) : [];
    $: findLoaders($games, $storeChannel);
    $: featured =
        installed.find(game => $games[game.id]!.running) ??
        installed.find(game => game.id === $recentGame) ??
        [...installed].sort((a, b) => ($games[b.id]!.lastPlayed ?? 0) - ($games[a.id]!.lastPlayed ?? 0))[0];

    /** Of the editions of Geo-Political Simulator 5 only those the player has, or the first when they have none. */
    function isWorthShowing(game: Game): boolean {
        const has = ({ id }: Game) => {
            const state = $games[id];
            return !!state && (!!state.executable || state.inLibrary || state.downloading !== null);
        };
        return !game.edition || has(game) || (game === EDITIONS[0] && !EDITIONS.some(has));
    }

    function updatesText(id: Game["id"], found: typeof $updates): string {
        const count = found.find(({ game }) => game.id === id)?.mods.length ?? 0;
        return count ? `${count} mod ${count === 1 ? "update" : "updates"}` : "";
    }

    async function look() {
        looking = true;
        await refreshGames();
        looking = false;
    }

    async function locate(game: Game) {
        const executable = await dialog.open({
            title: `Find ${game.name}`,
            filters: [{ name: game.executable, extensions: ["exe"] }]
        });
        if (typeof executable !== "string") return;
        const found = await runOperation(`Find ${game.name}`, `Adding ${game.name}...`, () =>
            game.id === "sons"
                ? addInstallationProfile(executable, "player")
                : invoke("set_game_location", { id: game.id, executable })
        );
        await refreshGames();
        if (found) place.set(game.id);
    }

    async function installGame(game: Game) {
        await runOperation(`Install ${game.name}`, "Opening Steam...", () => invoke("install_game", { id: game.id }));
    }

    function facts(state: GameState): string {
        return [
            state.lastPlayed ? playedAgo(state.lastPlayed) : "",
            lacksLoader(state, $views[state.id]) ? "No mod loader for this edition yet" : modsText(state),
            state.home ? "No Install" : "",
            state.size ? formatSizeKb(state.size / 1024) : ""
        ]
            .filter(Boolean)
            .join("  ·  ");
    }
</script>

<div class="library">
    {#if featured}
        {@const state = $games[featured.id]!}
        <div class="featured" style:--accent={featured.accent}>
            <GameHero game={featured} large>
                <p class="facts">{facts(state)}</p>
                <div class="actions">
                    <PlayButton game={featured} note={state.home ? "with mods" : ""} />
                    <button class="open" on:click={() => place.set(featured.id)}>
                        Open workspace <LucideArrowRight aria-hidden="true" />
                    </button>
                </div>
            </GameHero>
        </div>
    {/if}

    <header class="heading">
        <h2>Your games</h2>
        <button class="look" class:looking disabled={looking} on:click={look}>
            <LucideRefresh aria-hidden="true" /> Look again
        </button>
    </header>
    {#if $gamesError}<p class="problem" role="alert">The games couldn't be checked: {$gamesError}</p>{/if}

    {#if !$gamesReady}
        <p role="status">Looking for your games…</p>
    {:else if !installed.length}
        <p>None of the supported games was found. Install one in Steam, or show the Manager where it is.</p>
    {/if}

    <div class="shelf">
        {#each installed as game (game.id)}
            {@const state = $games[game.id]!}
            {@const cover = artwork(state, "cover.jpg")}
            <article class="game" style:--accent={game.accent}>
                <button class="cover" aria-label="Open the {game.name} workspace" on:click={() => place.set(game.id)}>
                    {#if cover}<img src={cover} alt="" draggable="false" />{:else}<span class="emblem">
                            <GameEmblem id={game.id} />
                        </span><strong>{game.name}</strong>{/if}
                    {#if state.running}<span class="badge running">Running</span>
                    {:else if state.updateWaiting}<span class="badge">Update waiting in Steam</span>
                    {:else if updatesText(game.id, $updates)}<span class="badge">
                            {updatesText(game.id, $updates)}
                        </span>{/if}
                </button>
                <button
                    class="quick"
                    aria-label="Play {game.name}"
                    title="Play"
                    disabled={$processing || state.running || $starting === game.id}
                    on:click={() => launch(game.id)}
                >
                    <LucidePlay aria-hidden="true" />
                </button>
                <h3>{game.name}</h3>
                <p class:problem={state.problem}>
                    {state.problem
                        ? "Needs a look"
                        : lacksLoader(state, $views[game.id])
                          ? "No loader for it yet"
                          : modsText(state)}
                </p>
                <small>{state.lastPlayed ? playedAgo(state.lastPlayed) : "Not played yet"}</small>
            </article>
        {/each}
    </div>

    {#if missing.length}
        <header class="heading"><h2>Not installed</h2></header>
        <div class="missing">
            {#each missing as game (game.id)}
                {@const state = $games[game.id]}
                <article style:--tile-accent={game.accent}>
                    <span class="mini"><GameTile {game} {state} /></span>
                    <div>
                        <h3>{game.name}</h3>
                        <p>{missingText(state)}</p>
                    </div>
                    {#if state?.downloading == null}
                        {#if state?.inLibrary}
                            <button disabled={$processing} on:click={() => installGame(game)}>Install in Steam</button>
                        {:else}
                            <button on:click={() => openWebLink(`https://store.steampowered.com/app/${game.appId}`)}>
                                Steam page
                            </button>
                        {/if}
                        <button disabled={$processing} on:click={() => locate(game)}>
                            <LucideSearch aria-hidden="true" /> Find it
                        </button>
                    {/if}
                </article>
            {/each}
        </div>
    {/if}

    <footer>
        <span>Modstoke by OpenACAI. Independent, and not affiliated with the games' makers.</span>
        <a href="https://modstoke.com" target="_blank" rel="noreferrer">modstoke.com</a>
    </footer>
</div>

<style>
    .library {
        display: flex;
        flex: 1 0 auto;
        flex-direction: column;
        gap: 18px;
        width: 100%;
        max-width: 1320px;
        margin: 0 auto;
        text-align: left;
    }
    h2,
    h3,
    p {
        margin: 0;
    }
    p {
        color: var(--text-secondary);
        font-size: 13px;
    }
    .featured {
        --accent-strong: color-mix(in srgb, var(--accent) 82%, white);
        display: contents;
    }
    .facts {
        white-space: pre-wrap;
    }
    .actions {
        display: flex;
        flex-wrap: wrap;
        align-items: stretch;
        gap: 10px;
    }
    .open {
        display: inline-flex;
        align-items: center;
        gap: 10px;
        padding: 0 20px;
        border-color: rgba(255, 255, 255, 0.2);
        border-radius: 10px;
        background: rgba(14, 17, 22, 0.62);
        backdrop-filter: blur(14px);
        font-size: 14px;
        font-weight: 600;
    }
    .open:enabled:hover {
        background: rgba(40, 46, 57, 0.78);
    }
    .heading {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 16px;
        margin-top: 8px;
    }
    .look {
        display: inline-flex;
        align-items: center;
        gap: 8px;
        border-color: transparent;
        background: transparent;
        box-shadow: none;
        color: var(--text-secondary);
        font-size: 12px;
    }
    .looking :global(svg) {
        animation: turn 0.9s linear infinite;
    }
    .problem {
        color: #f0b47c;
    }
    .shelf {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(180px, 220px));
        gap: 24px 22px;
    }
    .game {
        position: relative;
        min-width: 0;
    }
    .cover {
        position: relative;
        display: grid;
        place-items: center;
        width: 100%;
        aspect-ratio: 2 / 3;
        margin-bottom: 12px;
        padding: 0;
        overflow: hidden;
        border: 0;
        border-radius: 12px;
        background: var(--surface-panel);
        box-shadow: 0 14px 34px -18px #000;
        transition:
            transform 0.22s cubic-bezier(0.2, 0.8, 0.3, 1),
            box-shadow 0.22s ease;
    }
    .cover img {
        width: 100%;
        height: 100%;
        object-fit: cover;
    }
    .cover .emblem {
        position: absolute;
        inset: 16% 19% auto;
        color: color-mix(in srgb, var(--accent) 62%, #171b23);
    }
    .cover strong {
        align-self: end;
        padding: 16px 16px 46px;
        font-size: 19px;
        text-align: center;
    }
    .cover::after {
        content: "";
        position: absolute;
        inset: 0;
        border-radius: inherit;
        box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.1);
    }
    .game:hover .cover,
    .cover:focus-visible {
        transform: translateY(-5px);
        box-shadow:
            0 0 0 2px var(--accent),
            0 26px 44px -20px var(--accent);
    }
    .quick {
        position: absolute;
        top: calc(min(100%, 220px) * 1.5 - 62px);
        right: 12px;
        display: grid;
        place-items: center;
        width: 46px;
        height: 46px;
        padding: 0;
        border: 0;
        border-radius: 50%;
        background: var(--accent);
        box-shadow: 0 8px 22px rgba(0, 0, 0, 0.55);
        color: #14171c;
        opacity: 0;
        transition: opacity 0.16s ease;
    }
    .quick:enabled:hover {
        background: color-mix(in srgb, var(--accent) 82%, white);
        color: #14171c;
    }
    .quick :global(svg) {
        width: 18px;
        height: 18px;
        margin-left: 3px;
    }
    .quick :global(svg path) {
        fill: currentColor;
    }
    .game:hover .quick:enabled,
    .quick:focus-visible {
        opacity: 1;
    }
    .badge {
        position: absolute;
        bottom: 12px;
        left: 12px;
        z-index: 1;
        padding: 4px 10px;
        border-radius: 20px;
        background: rgba(10, 12, 16, 0.82);
        color: #f0c890;
        font-size: 11px;
        font-weight: 600;
    }
    .badge.running {
        color: #a9e8c0;
    }
    .game h3 {
        font-size: 14px;
    }
    .game p {
        margin-top: 4px;
    }
    .game small {
        color: #7d8797;
        font-size: 12px;
    }
    .missing {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(400px, 1fr));
        gap: 12px;
    }
    .missing article {
        display: flex;
        align-items: center;
        gap: 10px;
        padding: 12px 14px;
        border: 1px dashed rgba(255, 255, 255, 0.13);
        border-radius: 12px;
    }
    .missing div {
        flex: 1 1 auto;
        min-width: 0;
    }
    .missing button {
        display: inline-flex;
        align-items: center;
        gap: 7px;
        font-size: 12px;
    }
    .mini {
        flex-shrink: 0;
        width: 42px;
        height: 42px;
        border-radius: 11px;
        filter: saturate(0.4);
    }
    footer {
        display: flex;
        flex-wrap: wrap;
        justify-content: space-between;
        gap: 6px 20px;
        margin-top: auto;
        padding-top: 22px;
        color: #7d8797;
        font-size: 11px;
    }
    @keyframes turn {
        to {
            transform: rotate(1turn);
        }
    }
</style>
