<script lang="ts">
    import { onDestroy, onMount } from "svelte";
    import { invoke } from "@tauri-apps/api/core";
    import * as dialog from "../lib/dialog";
    import LucideFolderOpen from "~icons/lucide/folder-open";
    import LucideLayers from "~icons/lucide/layers";
    import LucideLayoutDashboard from "~icons/lucide/layout-dashboard";
    import LucidePackage from "~icons/lucide/package";
    import LucidePlus from "~icons/lucide/plus";
    import LucideStore from "~icons/lucide/store";
    import LucideTerminal from "~icons/lucide/terminal";
    import LucideTrash from "~icons/lucide/trash-2";
    import GameHero from "../lib/game/GameHero.svelte";
    import GameLog from "../lib/game/GameLog.svelte";
    import GamePage from "../lib/game/GamePage.svelte";
    import GameStore from "../lib/game/GameStore.svelte";
    import GameSidebar, { type GamePage as Page } from "../lib/game/GameSidebar.svelte";
    import ModPacks from "../lib/game/ModPacks.svelte";
    import ModSwitch from "../lib/game/ModSwitch.svelte";
    import NoInstall from "../lib/game/NoInstall.svelte";
    import StatCard from "../lib/game/StatCard.svelte";
    import UpdateCard from "../lib/game/UpdateCard.svelte";
    import {
        findOffer,
        getOffers,
        isLacking,
        isUpdate,
        lackText,
        listed,
        readShelf,
        turnOn,
        views
    } from "../lib/game/shop";
    import { errorMessage } from "../lib/format";
    import { findGame, games, pages, playedAgo, refreshGames } from "../lib/games";
    import { launch } from "../lib/launchGame";
    import { runOperation } from "../lib/operation";
    import { processing, storeChannel } from "../lib/store";
    import { openFolder, openWebLink } from "../lib/utils";

    type Plugin = { file: string; id: string | null; name: string | null; version: string | null; enabled: boolean };
    type Rounds = {
        game: string;
        home: string | null;
        suggestedHome: string | null;
        plugins: string;
        bepinex: boolean;
        mods: Plugin[];
        canMove: boolean;
        running: boolean;
    };

    const BEPINEX = "https://github.com/BepInEx/BepInEx/releases/tag/v5.4.23.6";
    const game = findGame("rounds")!;
    let list: Page[];
    $: updates = $views.rounds?.shelf?.offers.filter(isUpdate).length;
    $: list = [
        { id: "overview", label: "Overview", group: "Game", icon: LucideLayoutDashboard },
        { id: "mods", label: "Mods", group: "Game", icon: LucidePackage },
        { id: "packs", label: "Packs", group: "Game", icon: LucideLayers },
        { id: "store", label: "Store", group: "Game", icon: LucideStore, updates },
        { id: "console", label: "Console", group: "Toolkit", icon: LucideTerminal }
    ];

    let rounds: Rounds | null = null;
    let loading = true;
    let problem = "";
    let timer: ReturnType<typeof setInterval>;

    $: page = $pages.rounds ?? "overview";
    $: state = $games.rounds;
    $: on = rounds?.mods.filter(mod => mod.enabled).length ?? 0;
    $: locked = $processing || !!rounds?.running;

    async function load() {
        try {
            rounds = await invoke<Rounds | null>("read_rounds");
            problem = "";
        } catch (error) {
            problem = errorMessage(error);
        } finally {
            loading = false;
        }
    }

    const contents = () => JSON.stringify([rounds?.bepinex, rounds?.mods]);

    // ROUNDS opens and closes outside the Manager, and mods can come and go there too.
    async function look() {
        const before = contents();
        await load();
        if (contents() !== before && !$processing) void readShelf("rounds");
    }

    onMount(() => {
        void load();
        timer = setInterval(() => !$processing && void look(), 3000);
    });
    onDestroy(() => clearInterval(timer));

    function select(id: string) {
        $pages.rounds = id;
    }

    async function run(title: string, progress: string, command: string, args: Record<string, unknown>) {
        await runOperation(title, progress, () => invoke(command, args));
        await reload();
    }

    // The store counts what's installed too.
    async function reload() {
        await onStoreChanged();
        void readShelf("rounds");
    }

    async function onStoreChanged() {
        await load();
        void refreshGames();
    }

    $: installed = !!rounds;
    $: if (installed && $storeChannel) void readShelf("rounds");

    const modName = (mod: Plugin) =>
        mod.name ??
        mod.file
            .split(/[\\/]/)
            .pop()!
            .replace(/\.dll$/i, "");

    /** The mods that are on and need this one. Only the store knows what a ROUNDS mod needs. */
    const dependents = (mod: Plugin) =>
        findOffer($views.rounds, mod.id)?.neededBy.filter(name =>
            rounds?.mods.some(other => other.enabled && other.id !== mod.id && modName(other) === name)
        ) ?? [];

    async function toggle(mod: Plugin, enabled: boolean) {
        const title = enabled ? "Turn on mod" : "Turn off mod";
        const needing = enabled ? [] : dependents(mod);
        if (needing.length) {
            const question = `${listed(needing)} ${needing.length === 1 ? "needs" : "need"} it and won't work without it.`;
            const answers = { title: `Turn off ${modName(mod)}?`, okLabel: "Turn off", cancelLabel: "Keep it on" };
            if (!(await dialog.confirm(question, answers))) return;
        }
        const wakes = (enabled && findOffer($views.rounds, mod.id)?.wakes) || [];
        if (wakes.length) {
            const question = `${modName(mod)} needs ${listed(wakes.map(other => other.name))}, which ${wakes.length === 1 ? "is" : "are"} off.`;
            const answers = {
                title: "Turn on what it needs?",
                okLabel: wakes.length === 1 ? "Turn on both" : "Turn on all",
                cancelLabel: `Only ${modName(mod)}`
            };
            if (await dialog.confirm(question, answers)) {
                await turnOn("rounds", [mod.id!, ...wakes.map(other => other.id)]);
                return reload();
            }
        }
        return run(title, "Changing mods...", "set_rounds_mod", { file: mod.file, enabled });
    }

    async function addMod() {
        const source = await dialog.open({
            title: "Add a ROUNDS mod",
            filters: [{ name: "BepInEx mod", extensions: ["dll"] }]
        });
        if (typeof source !== "string") return;
        const name = source.split(/[\\/]/).pop()!;
        const old = rounds?.mods.find(mod => mod.file.toLowerCase() === name.toLowerCase());
        if (old && !(await dialog.ask(`Replace the installed ${name}?`, { title: "Add a ROUNDS mod" }))) return;
        await run("Add a ROUNDS mod", `Adding ${name}...`, "add_rounds_mod", { source });
    }

    async function remove(mod: Plugin) {
        const needing = dependents(mod);
        const question = `${modName(mod)} goes to the Recycle Bin.${needing.length ? ` ${listed(needing)} won't work without it.` : ""}`;
        if (!(await dialog.ask(question, { title: "Remove mod", okLabel: "Remove", cancelLabel: "Cancel" }))) return;
        await run("Remove mod", `Removing ${modName(mod)}...`, "remove_rounds_mod", { file: mod.file });
    }
</script>

<section class="game-workspace" aria-label="ROUNDS">
    <GameSidebar
        {game}
        {list}
        current={page}
        onSelect={select}
        playNote={!rounds?.bepinex
            ? "without mods"
            : on === 0
              ? "no mods are on"
              : `with ${on} ${on === 1 ? "mod" : "mods"}`}
    />
    <div class="page-workspace">
        <div
            class="container"
            id="rounds-panel-{page}"
            role="tabpanel"
            aria-labelledby="rounds-tab-{page}"
            tabindex="0"
        >
            {#if problem || !rounds}
                <GamePage>
                    <GameHero {game} />
                    {#if problem}
                        <section class="card problem" role="alert">
                            <h2>ROUNDS couldn't be checked</h2>
                            <p>{problem}</p>
                        </section>
                    {:else if loading}
                        <p role="status">Looking for ROUNDS…</p>
                    {:else}
                        <section class="card">
                            <h2>ROUNDS isn't installed</h2>
                            <p>Install it in Steam and it shows up here.</p>
                        </section>
                    {/if}
                </GamePage>
            {:else if page === "overview"}
                <GamePage {game}>
                    <GameHero {game}>
                        <p>
                            {state?.lastPlayed ? `${playedAgo(state.lastPlayed)}. ` : ""}Online rooms work the same with
                            and without mods.
                        </p>
                        <div class="actions glass">
                            <button disabled={locked || !rounds.bepinex} on:click={() => launch("rounds", false)}>
                                Play without mods
                            </button>
                            <button on:click={() => openFolder(rounds!.game)}>
                                <LucideFolderOpen aria-hidden="true" /> Open game folder
                            </button>
                        </div>
                    </GameHero>
                    {#if rounds.bepinex}
                        <UpdateCard {game} {locked} onChanged={onStoreChanged} />
                        <div class="stats">
                            <StatCard
                                label="Mods"
                                value={rounds.mods.length ? `${on} of ${rounds.mods.length} on` : "None yet"}
                                note={rounds.mods.length ? "Turn them on and off" : "Add your first one"}
                                onOpen={() => select("mods")}
                            />
                            <StatCard
                                label="Loader"
                                value={state?.loader ? `BepInEx ${state.loader}` : "BepInEx"}
                                note={rounds.running ? "Running, see its console" : "See its last log"}
                                onOpen={() => select("console")}
                            />
                        </div>
                        <NoInstall
                            {game}
                            home={rounds.home}
                            suggestedHome={rounds.suggestedHome}
                            moves="{game.loader} and your mods"
                            blocked={rounds.canMove
                                ? ""
                                : "This copy of the Manager came without the part that does it. Install the Manager again to add it."}
                            {locked}
                            onMove={intoGame => run("No Install", "Moving mods...", "move_rounds_mods", { intoGame })}
                        />
                    {:else}
                        <section class="card across">
                            <div class="copy">
                                <h2>Mods need BepInEx</h2>
                                <p>
                                    It comes along with your first mod from the store. You can also download BepInEx 5
                                    for Windows x64 and unpack it into the ROUNDS folder.
                                </p>
                            </div>
                            <div class="actions">
                                <button class="primary" on:click={() => select("store")}>Open the store</button>
                                <button on:click={() => openWebLink(BEPINEX)}>Get BepInEx</button>
                                <button on:click={() => openFolder(rounds!.game)}>
                                    <LucideFolderOpen aria-hidden="true" /> Open ROUNDS folder
                                </button>
                            </div>
                        </section>
                    {/if}
                </GamePage>
            {:else if page === "mods"}
                <GamePage
                    title="Mods"
                    description={rounds.running
                        ? "ROUNDS is running. Close it to change mods."
                        : "Changes count from the next start of the game."}
                >
                    <svelte:fragment slot="actions">
                        <button on:click={() => openFolder(rounds!.plugins)} disabled={!rounds.bepinex}>
                            <LucideFolderOpen aria-hidden="true" /> Open folder
                        </button>
                        <button class="primary" disabled={locked || !rounds.bepinex} on:click={addMod}>
                            <LucidePlus aria-hidden="true" /> Add mod
                        </button>
                    </svelte:fragment>
                    <ul class="mods">
                        {#each rounds.mods as mod (mod.file)}
                            {@const offer = findOffer($views.rounds, mod.id)}
                            <li class:off={!mod.enabled}>
                                <ModSwitch
                                    on={mod.enabled}
                                    label={modName(mod)}
                                    disabled={locked}
                                    onChange={enabled => toggle(mod, enabled)}
                                />
                                <div>
                                    <strong>{modName(mod)}</strong>
                                    <small>{mod.version ? `${mod.version} · ` : ""}{mod.file}</small>
                                    {#if offer && mod.enabled && isLacking(offer)}
                                        <p class="problem">{lackText(offer)}.</p>
                                    {/if}
                                </div>
                                {#if offer && (isUpdate(offer) || (mod.enabled && isLacking(offer)))}
                                    <button
                                        class="fix"
                                        disabled={locked}
                                        on:click={() => getOffers("rounds", [offer], onStoreChanged)}
                                    >
                                        {isUpdate(offer)
                                            ? `Update to ${offer.version}`
                                            : offer.brings.length
                                              ? "Get what it needs"
                                              : "Turn on what it needs"}
                                    </button>
                                {/if}
                                <button
                                    class="icon"
                                    aria-label="Remove {modName(mod)}"
                                    title="Remove"
                                    disabled={locked}
                                    on:click={() => remove(mod)}
                                >
                                    <LucideTrash aria-hidden="true" />
                                </button>
                            </li>
                        {:else}
                            <li class="none">
                                <p>
                                    {rounds.bepinex
                                        ? "No mods yet. Get one from the store, or add a mod's DLL."
                                        : "Mods need BepInEx first. It comes along with your first mod from the store."}
                                </p>
                                <button on:click={() => select("store")}>Open the store</button>
                            </li>
                        {/each}
                    </ul>
                </GamePage>
            {:else if page === "packs"}
                <ModPacks {game} mods={rounds.mods} {locked} running={rounds.running} onChanged={reload} />
            {:else if page === "store"}
                <GameStore {game} running={rounds.running} onChanged={onStoreChanged} />
            {:else}
                <GamePage title="Console" description="What BepInEx and the mods write while ROUNDS runs.">
                    <GameLog id="rounds" />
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
    .mods {
        display: flex;
        flex-direction: column;
        gap: 8px;
        margin: 0;
        padding: 0;
        list-style: none;
    }
    .mods li {
        display: flex;
        align-items: center;
        gap: 16px;
        padding: 13px 16px;
        border: 1px solid var(--border-subtle);
        border-radius: 11px;
        background: var(--surface-panel);
    }
    .mods .none {
        justify-content: space-between;
    }
    .mods div {
        flex: 1 1 auto;
        min-width: 0;
    }
    .mods strong,
    .mods small {
        display: block;
        overflow-wrap: anywhere;
    }
    .mods strong {
        font-size: 14px;
        font-weight: 600;
    }
    .mods small {
        margin-top: 3px;
        color: var(--text-secondary);
        font-size: 12px;
    }
    .mods .off strong {
        color: var(--text-secondary);
    }
    .mods .problem {
        margin-top: 5px;
        color: #f0b47c;
    }
    .fix {
        flex-shrink: 0;
        border-color: color-mix(in srgb, var(--accent) 40%, transparent);
        background: var(--accent-soft);
        color: var(--accent);
        font-size: 12px;
        font-weight: 600;
    }
    .icon {
        display: grid;
        place-items: center;
        width: 36px;
        padding: 0;
        border-color: transparent;
        background: transparent;
        box-shadow: none;
        color: var(--text-secondary);
        font-size: 16px;
    }
</style>
