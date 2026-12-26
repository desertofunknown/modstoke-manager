<script lang="ts">
    import { onDestroy, onMount } from "svelte";
    import { invoke } from "@tauri-apps/api/core";
    import * as dialog from "../lib/dialog";
    import LucideFolderOpen from "~icons/lucide/folder-open";
    import LucideLayers from "~icons/lucide/layers";
    import LucideLayoutDashboard from "~icons/lucide/layout-dashboard";
    import LucidePackage from "~icons/lucide/package";
    import LucideStore from "~icons/lucide/store";
    import LucideTerminal from "~icons/lucide/terminal";
    import LucideFileWarning from "~icons/lucide/file-warning";
    import GameHero from "../lib/game/GameHero.svelte";
    import GameLog from "../lib/game/GameLog.svelte";
    import GamePage from "../lib/game/GamePage.svelte";
    import GameStore from "../lib/game/GameStore.svelte";
    import GameSidebar, { type GamePage as Page } from "../lib/game/GameSidebar.svelte";
    import ModPacks from "../lib/game/ModPacks.svelte";
    import NoInstall from "../lib/game/NoInstall.svelte";
    import StatCard from "../lib/game/StatCard.svelte";
    import UpdateCard from "../lib/game/UpdateCard.svelte";
    import { findLoaders, isUpdate, lacksLoader, readShelf, views } from "../lib/game/shop";
    import EditionSwitch from "../lib/gps5/EditionSwitch.svelte";
    import Gps5Mods from "../lib/gps5/Gps5Mods.svelte";
    import type { Gps5 } from "../lib/gps5/gps5";
    import { errorMessage, formatSizeKb } from "../lib/format";
    import { games, pages, playedAgo, refreshGames, type Game } from "../lib/games";
    import { launch } from "../lib/launchGame";
    import { runOperation } from "../lib/operation";
    import { processing, storeChannel } from "../lib/store";
    import { openFolder, openWebLink } from "../lib/utils";

    /** The edition. Each has its own mods, store and settings; the open page stays when the player switches. */
    export let game: Game;

    let list: Page[];
    $: view = $views[game.id];
    $: updates = view?.shelf?.offers.filter(isUpdate).length;
    $: list = [
        { id: "overview", label: "Overview", group: "Game", icon: LucideLayoutDashboard },
        { id: "mods", label: "Mods", group: "Game", icon: LucidePackage },
        { id: "packs", label: "Packs", group: "Game", icon: LucideLayers },
        { id: "store", label: "Store", group: "Game", icon: LucideStore, updates },
        { id: "console", label: "Console", group: "Toolkit", icon: LucideTerminal },
        { id: "crashes", label: "Crash reports", group: "Toolkit", icon: LucideFileWarning }
    ];

    let gps5: Gps5 | null = null;
    let loading = true;
    let problem = "";
    let openSettings: string | null = null;
    let timer: ReturnType<typeof setInterval>;

    $: page = $pages.gps5 ?? "overview";
    $: state = $games[game.id];
    $: lacking = !gps5?.loader && lacksLoader(state, view);
    $: mods = gps5?.mods ?? [];
    $: on = mods.filter(mod => mod.enabled).length;
    $: held = mods.filter(mod => mod.enabled && mod.problem);
    $: locked = $processing || !!gps5?.running;
    $: crashes = gps5?.crashes ?? [];
    $: blocked = !gps5?.loaderMoves
        ? `Loader ${gps5?.loader ?? ""} only runs from the game folder. A newer one can run from its own.`
        : !gps5.runner
          ? "This copy of the Manager came without the part that does it. Install the Manager again to add it."
          : "";

    async function load() {
        try {
            gps5 = await invoke<Gps5 | null>("read_gps5", { game: game.id });
            problem = "";
        } catch (error) {
            problem = errorMessage(error);
        } finally {
            loading = false;
        }
    }

    const contents = () => JSON.stringify([gps5?.loader, gps5?.mods.map(mod => [mod.id, mod.version, mod.enabled])]);

    // The game opens and closes outside the Manager, and mods can come and go there too.
    async function look() {
        const before = contents();
        await load();
        if (contents() !== before && !$processing) void readShelf(game.id);
    }

    // The store counts what's installed too.
    async function reload() {
        await load();
        void refreshGames();
        void readShelf(game.id);
    }

    async function onStoreChanged() {
        await load();
        void refreshGames();
    }

    $: installed = !!gps5;
    $: if (installed && $storeChannel) void readShelf(game.id);
    $: findLoaders($games, $storeChannel);

    onMount(() => {
        void load();
        timer = setInterval(() => !$processing && void look(), 3000);
    });
    onDestroy(() => clearInterval(timer));

    function select(id: string) {
        $pages.gps5 = id;
    }

    async function move(intoGame: boolean) {
        await runOperation("No Install", "Moving mods...", () => invoke("move_gps5_mods", { game: game.id, intoGame }));
        await reload();
    }

    async function installLoader() {
        const archive = await dialog.open({
            title: "Install the loader",
            filters: [{ name: "Loader package", extensions: ["zip"] }]
        });
        if (typeof archive !== "string") return;
        await runOperation("Install the loader", "Installing...", () =>
            invoke("install_gps5_package", { game: game.id, archive })
        );
        await reload();
    }

    function installGame() {
        return runOperation("Install the game", "Opening Steam...", () => invoke("install_game", { id: game.id }));
    }

    const when = (seconds: number) =>
        new Date(seconds * 1000).toLocaleString("en", { dateStyle: "medium", timeStyle: "short" });
</script>

<section class="game-workspace" aria-label={game.name}>
    <GameSidebar
        {game}
        {list}
        current={page}
        onSelect={select}
        playNote={!gps5?.loader
            ? "without mods"
            : on === 0
              ? "no mods are on"
              : `with ${on} ${on === 1 ? "mod" : "mods"}`}
    >
        <EditionSwitch {game} />
    </GameSidebar>
    <div class="page-workspace">
        <div
            class="container"
            id="{game.id}-panel-{page}"
            role="tabpanel"
            aria-labelledby="{game.id}-tab-{page}"
            tabindex="0"
        >
            {#if problem || !gps5}
                <GamePage>
                    <GameHero {game} />
                    {#if problem}
                        <section class="card problem" role="alert">
                            <h2>{game.name} couldn't be checked</h2>
                            <p>{problem}</p>
                        </section>
                    {:else if loading}
                        <p role="status">Looking for the game…</p>
                    {:else}
                        <section class="card across">
                            {#if state && state.downloading !== null}
                                <div class="copy" role="status">
                                    <h2>Steam is downloading {game.name}</h2>
                                    <p>{state.downloading} % is there. This page opens up when it's installed.</p>
                                    <progress max="100" value={state.downloading}></progress>
                                </div>
                            {:else if state?.inLibrary}
                                <div class="copy">
                                    <h2>{game.name} isn't installed</h2>
                                    <p>It's in your Steam library.</p>
                                </div>
                                <button class="primary" on:click={installGame}>Install in Steam</button>
                            {:else}
                                <div class="copy">
                                    <h2>{game.name} isn't on this PC</h2>
                                    <p>
                                        It's a game of its own on Steam. Your other editions and their mods stay as they
                                        are.
                                    </p>
                                </div>
                                <button
                                    on:click={() => openWebLink(`https://store.steampowered.com/app/${game.appId}`)}
                                >
                                    Steam page
                                </button>
                            {/if}
                        </section>
                    {/if}
                </GamePage>
            {:else if page === "overview"}
                <GamePage {game}>
                    <GameHero {game}>
                        {#if state?.lastPlayed}<p>{playedAgo(state.lastPlayed)}.</p>{/if}
                        <div class="actions glass">
                            {#if gps5.home}
                                <button disabled={locked} on:click={() => launch(game.id, false)}>
                                    Play without mods
                                </button>
                            {/if}
                            <button on:click={() => openFolder(gps5!.folder)}>
                                <LucideFolderOpen aria-hidden="true" /> Open game folder
                            </button>
                        </div>
                    </GameHero>
                    {#if gps5.loader}
                        <UpdateCard {game} {locked} onChanged={onStoreChanged} />
                        {#if gps5.loaderDiffers}
                            <section class="card across problem">
                                <div class="copy">
                                    <h2>{game.loader} {gps5.loader} doesn't know this version of the game</h2>
                                    <p>
                                        The game was updated after this loader was made, so mods may not work or can
                                        make it crash. Look for a newer loader in the store.
                                    </p>
                                </div>
                                <button on:click={() => select("store")}>Open the store</button>
                            </section>
                        {/if}
                        <div class="stats">
                            <StatCard
                                label="Mods"
                                value={mods.length ? `${on} of ${mods.length} on` : "None yet"}
                                note={mods.length ? "Order and settings" : "Install your first one"}
                                onOpen={() => select("mods")}
                            />
                            <StatCard
                                label={game.loader}
                                value="Version {gps5.loader}"
                                note={gps5.running ? "Running, see its console" : "See its last log"}
                                onOpen={() => select("console")}
                            />
                            <StatCard
                                label="Crash reports"
                                value={crashes.length ? `${crashes.length}` : "None"}
                                note={crashes.length ? `Last one ${when(crashes[0].time)}` : "Nothing to look at"}
                                warn={!!crashes.length && Date.now() / 1000 - crashes[0].time < 86_400}
                                onOpen={() => select("crashes")}
                            />
                        </div>
                        {#if held.length}
                            <section class="card problem">
                                <h2>{held.length === 1 ? "One mod" : `${held.length} mods`} won't load</h2>
                                {#each held as mod (mod.folder)}<p><strong>{mod.name}.</strong> {mod.problem}</p>{/each}
                                <div class="actions"><button on:click={() => select("mods")}>Open mods</button></div>
                            </section>
                        {/if}
                        <NoInstall
                            {game}
                            home={gps5.home}
                            suggestedHome={gps5.suggestedHome}
                            moves="{game.loader} and your mods"
                            {blocked}
                            {locked}
                            onMove={move}
                        />
                    {:else if lacking}
                        <section class="card across">
                            <div class="copy">
                                <h2>There's no mod loader for this edition yet</h2>
                                <p>
                                    You can play it without mods. Once {game.loader} supports it, you can install it here.
                                    Mods for the other editions don't fit this one, so the Manager keeps them apart.
                                </p>
                            </div>
                            <div class="actions">
                                <button disabled={view?.loading} on:click={() => readShelf(game.id)}>Look again</button>
                                <button disabled={locked} on:click={installLoader}>Install from file</button>
                            </div>
                        </section>
                    {:else if !state?.version && !view?.answered}
                        <section class="card across">
                            <div class="copy" role="status">
                                <h2>Mods need {game.loader}</h2>
                                <p>
                                    {view?.problem
                                        ? "The store can't be reached, so the Manager can't tell whether there's one for this edition yet."
                                        : "Looking in the store for one that fits this edition…"}
                                </p>
                            </div>
                            {#if view?.problem}
                                <div class="actions">
                                    <button disabled={view.loading} on:click={() => readShelf(game.id)}>
                                        Try again
                                    </button>
                                    <button disabled={locked} on:click={installLoader}>Install from file</button>
                                </div>
                            {/if}
                        </section>
                    {:else}
                        <section class="card across">
                            <div class="copy">
                                <h2>Mods need {game.loader}</h2>
                                <p>
                                    It comes along with your first mod from the store. It adds one file and a mods
                                    folder, and changes nothing of the game itself.
                                </p>
                            </div>
                            <div class="actions">
                                <button class="primary" on:click={() => select("store")}>Open the store</button>
                                <button disabled={locked} on:click={installLoader}>Install from file</button>
                            </div>
                        </section>
                    {/if}
                </GamePage>
            {:else if page === "mods"}
                <Gps5Mods {game} {gps5} {lacking} {locked} bind:open={openSettings} onChanged={reload} />
            {:else if page === "packs"}
                <ModPacks {game} {mods} {locked} running={gps5.running} onChanged={reload} />
            {:else if page === "store"}
                <GameStore
                    {game}
                    running={gps5.running}
                    whyEmpty={lacking
                        ? `There's no ${game.loader} for this edition yet. When there is, it shows up here with its mods.`
                        : ""}
                    onChanged={onStoreChanged}
                />
            {:else if page === "console"}
                <GamePage
                    title="Console"
                    description="What {game.loader} and the mods write, and commands for the running game."
                >
                    <GameLog id={game.id} hasCommands />
                </GamePage>
            {:else}
                <GamePage
                    title="Crash reports"
                    description="When the game crashes, the loader notes where. Send the newest report along when you ask for help."
                >
                    <svelte:fragment slot="actions">
                        <button disabled={!crashes.length} on:click={() => openFolder(`${gps5!.modsFolder}\\_crashes`)}>
                            <LucideFolderOpen aria-hidden="true" /> Open folder
                        </button>
                    </svelte:fragment>
                    <section class="card">
                        {#each crashes as crash (crash.file)}
                            <div class="crash">
                                <strong>{when(crash.time)}</strong>
                                <code>{crash.file}</code>
                                <span>{formatSizeKb(crash.size / 1024)}</span>
                            </div>
                        {:else}
                            <p>No crash so far.</p>
                        {/each}
                    </section>
                </GamePage>
            {/if}
        </div>
    </div>
</section>

<style>
    .stats {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(190px, 1fr));
        gap: 14px;
    }
    .glass button {
        border-color: rgba(255, 255, 255, 0.2);
        background: rgba(14, 17, 22, 0.62);
        backdrop-filter: blur(14px);
    }
    progress {
        width: 100%;
        height: 6px;
        margin-top: 12px;
        border: 0;
        border-radius: 3px;
        appearance: none;
    }
    progress::-webkit-progress-bar {
        border-radius: 3px;
        background: rgba(255, 255, 255, 0.1);
    }
    progress::-webkit-progress-value {
        border-radius: 3px;
        background: var(--accent);
    }
    .crash {
        display: grid;
        grid-template-columns: minmax(150px, auto) 1fr auto;
        align-items: baseline;
        gap: 18px;
        font-size: 13px;
    }
    .crash span {
        color: var(--text-secondary);
        font-size: 12px;
    }
</style>
