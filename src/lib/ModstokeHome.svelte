<script lang="ts">
    import { createEventDispatcher, onDestroy } from "svelte";
    import { invoke } from "@tauri-apps/api/core";
    import * as dialog from "./dialog";
    import LucideFolderOpen from "~icons/lucide/folder-open";
    import LucideCopy from "~icons/lucide/copy";
    import { processing, processName, processProgress } from "./store";
    import { refreshInstallationProfiles, type InspectedInstallation } from "./installationProfiles";

    // What modstoke-run reports, as Manager reads it: a dry run of the move, or the status of a home.
    type Item = { kind: string; label: string; game: string; home: string; place?: string };
    type MoveReport = {
        command: string;
        items?: Item[];
        left?: string[];
        refusals?: string[];
        hostFromRunner?: string | null;
        newConfig?: boolean;
        error?: string | null;
    };
    type StatusReport = {
        command: "status";
        isHome: boolean;
        items?: Item[];
        gameFolder?: { items: Item[]; left: string[]; refusals: string[] };
    };
    type HomeState = {
        home: string | null;
        suggestedHome: string | null;
        inGameFolder: boolean;
        runnerAvailable: boolean;
        report: (MoveReport & StatusReport) | null;
        launchOption: string | null;
    };

    export let installation: InspectedInstallation;
    const dispatch = createEventDispatcher<{ loaders: void }>();

    let state: HomeState | null = null;
    let error = "";
    let loading = false;
    let showItems = false;
    let copied = false;
    let generation = 0;
    let destroyed = false;
    onDestroy(() => {
        destroyed = true;
        generation++;
    });

    $: key = `${installation.target.id}|${installation.root}|${installation.home}`;
    $: void load(key);
    $: dismissKey = `modstoke-home-later:${installation.target.id}`;
    let later = false;
    $: later = localStorage.getItem(dismissKey) === "1";

    async function load(_key: string) {
        const request = ++generation;
        loading = true;
        error = "";
        try {
            const next = await invoke<HomeState>("read_modstoke_home", {
                executable: installation.target.executable,
                installationId: installation.target.id
            });
            if (destroyed || request !== generation) return;
            state = next;
        } catch (reason) {
            if (destroyed || request !== generation) return;
            state = null;
            error = String(reason);
        } finally {
            if (!destroyed && request === generation) loading = false;
        }
    }

    $: report = state?.report ?? null;
    $: moved = !!state?.home;
    $: refusals = report?.refusals ?? [];
    $: planError = !moved && report?.error && refusals.length === 0 ? report.error : "";
    $: items = report?.items ?? [];
    $: oldFiles = items.filter(item => item.kind === "leftover").length;
    $: groups = summarize(items.filter(item => item.kind !== "leftover"));
    // A moved installation whose files aren't all in the home, or whose game folder has Modstoke files again.
    $: outOfPlace = moved ? items.filter(item => item.place && item.place !== "home") : [];
    $: backInGame = moved ? (report?.gameFolder?.items ?? []) : [];

    function summarize(list: Item[]): string[] {
        const names = list.map(item => item.game);
        const shown = names.slice(0, 8);
        return names.length > shown.length ? [...shown, `${names.length - shown.length} more`] : shown;
    }

    function plural(count: number, one: string, many: string) {
        return `${count} ${count === 1 ? one : many}`;
    }

    async function run(title: string, command: string, progress: string, done: string) {
        if ($processing) return;
        processing.set(true);
        processName.set(progress);
        processProgress.set(0);
        let failure = "";
        try {
            await invoke(command, {
                executable: installation.target.executable,
                installationId: installation.target.id
            });
            localStorage.removeItem(dismissKey);
        } catch (reason) {
            failure = String(reason);
        } finally {
            processing.set(false);
            processName.set("");
            processProgress.set(0);
        }
        // A failed move can still have moved some files, so read the installation again either way. The profile
        // refresh waits for no operation, so it runs after this one is released; its own error shows on the page.
        await refreshInstallationProfiles().catch(() => undefined);
        await load(key);
        await dialog.message(failure || done, { title, kind: failure ? "error" : "info" });
    }

    function moveIn() {
        return run(
            "Move Modstoke",
            "move_modstoke_home",
            "Moving Modstoke out of the game folder...",
            "Modstoke now runs from its own folder, and the game folder holds only the game.\n\nLaunch from Manager to play with mods. Steam's Play button starts the game without them."
        );
    }

    async function moveBack() {
        const sure = await dialog.ask(
            "Modstoke, its mods and settings go back into the game folder, where Steam's Play button loads them again.",
            { title: "Move Modstoke back", kind: "warning", okLabel: "Move back", cancelLabel: "Cancel" }
        );
        if (!sure) return;
        await run(
            "Move Modstoke back",
            "move_modstoke_back",
            "Moving Modstoke back into the game folder...",
            "Modstoke is back in the game folder."
        );
    }

    async function openHome() {
        if (!state?.home) return;
        try {
            await invoke("open_folder", { path: state.home });
        } catch (reason) {
            await dialog.message(`${reason}`, { title: "Open folder", kind: "error" });
        }
    }

    async function copyLaunchOption() {
        if (!state?.launchOption) return;
        try {
            await navigator.clipboard.writeText(state.launchOption);
            copied = true;
            setTimeout(() => (copied = false), 1800);
        } catch {
            copied = false;
        }
    }

    function notNow() {
        localStorage.setItem(dismissKey, "1");
        later = true;
    }

    function showAgain() {
        localStorage.removeItem(dismissKey);
        later = false;
    }
</script>

{#if error}
    <section class="home-card problem" aria-live="polite">
        <div class="copy">
            <h2>Modstoke's folder couldn't be checked</h2>
            <p>{error}</p>
        </div>
        <div class="actions">
            <button class="secondary" disabled={$processing || loading} on:click={() => load(key)}>Check again</button>
        </div>
    </section>
{:else if state && moved}
    <section class="home-card moved" aria-labelledby="home-heading">
        <div class="copy">
            <p class="eyebrow">No Install</p>
            <h2 id="home-heading">Modstoke runs from its own folder</h2>
            <p>
                Your game folder holds only the game. Launch from here to play with mods; Steam's Play button starts the
                game without them.
            </p>
            <div class="path-row">
                <code title={state.home}>{state.home}</code>
                <button
                    class="icon"
                    on:click={openHome}
                    title="Open Modstoke's folder"
                    aria-label="Open Modstoke's folder"
                >
                    <LucideFolderOpen aria-hidden="true" />
                </button>
            </div>
            {#if outOfPlace.length > 0 || backInGame.length > 0}
                <p class="warning">
                    {#if outOfPlace.length > 0}
                        {plural(outOfPlace.length, "moved item isn't", "moved items aren't")} in Modstoke's folder:
                        {outOfPlace
                            .slice(0, 4)
                            .map(item => item.game)
                            .join(", ")}.
                    {/if}
                    {#if backInGame.length > 0}
                        The game folder has Modstoke files again: {backInGame
                            .slice(0, 4)
                            .map(item => item.game)
                            .join(", ")}.
                    {/if}
                    Moving back puts everything in one place.
                </p>
            {/if}
            {#if state.launchOption}
                <details class="steam-option">
                    <summary>Use Steam's Play button for mods too</summary>
                    <p>In Steam, open Sons of the Forest's Properties and set its launch options to:</p>
                    <div class="path-row">
                        <code>{state.launchOption}</code>
                        <button
                            class="icon"
                            on:click={copyLaunchOption}
                            title="Copy"
                            aria-label="Copy the launch option"
                        >
                            <LucideCopy aria-hidden="true" />
                        </button>
                        {#if copied}<span class="copied" role="status">Copied</span>{/if}
                    </div>
                </details>
            {/if}
        </div>
        <div class="actions">
            <button class="secondary" disabled={$processing || loading} on:click={moveBack}>
                Move back into the game folder
            </button>
        </div>
    </section>
{:else if state && state.inGameFolder && later}
    <section class="home-card slim">
        <p>Modstoke is installed in the game folder.</p>
        <button class="link" on:click={showAgain}>Move it out</button>
    </section>
{:else if state && state.inGameFolder && !state.runnerAvailable}
    <section class="home-card" aria-labelledby="home-heading">
        <div class="copy">
            <p class="eyebrow">No Install</p>
            <h2 id="home-heading">Keep your game folder as Steam installed it</h2>
            <p>
                Newer Modstoke Loader versions run from their own folder, outside the game. Update Modstoke Loader to
                move it there.
            </p>
        </div>
        <div class="actions">
            <button class="primary" disabled={$processing} on:click={() => dispatch("loaders")}>Open Loaders</button>
            <button class="secondary" on:click={notNow}>Not now</button>
        </div>
    </section>
{:else if state && state.inGameFolder && report}
    <section class="home-card" aria-labelledby="home-heading">
        <div class="copy">
            <p class="eyebrow">No Install</p>
            <h2 id="home-heading">Keep your game folder as Steam installed it</h2>
            {#if refusals.length > 0}
                <p>Modstoke can't move out of the game folder yet:</p>
                <ul class="refusals">
                    {#each refusals as refusal (refusal)}<li>{refusal}</li>{/each}
                </ul>
            {:else if planError}
                <p>Modstoke can't move out of the game folder yet: {planError}</p>
            {:else}
                <p>
                    Modstoke can run from its own folder instead of the game's. Steam's updates and file checks then
                    never touch your mods, and Steam's Play button starts the game without them.
                </p>
                <p class="detail">
                    Moves {groups.slice(0, 4).join(", ")}{groups.length > 4 ? " and more" : ""}{oldFiles > 0
                        ? `, and ${plural(oldFiles, "old log", "old logs")}`
                        : ""} to <code>{state.suggestedHome}</code>. You can move it back at any time.
                </p>
                {#if showItems}
                    <ul class="items">
                        {#each items.filter(item => item.kind !== "leftover") as item (item.game)}
                            <li><span>{item.label}</span>{item.game}</li>
                        {/each}
                        {#if oldFiles > 0}<li><span>Old logs</span>{plural(oldFiles, "file", "files")}</li>{/if}
                        {#each report.left ?? [] as left (left)}<li class="stays"><span>Stays</span>{left}</li>{/each}
                    </ul>
                {/if}
            {/if}
        </div>
        <div class="actions">
            {#if refusals.length > 0 || planError}
                <button class="secondary" disabled={$processing || loading} on:click={() => load(key)}>
                    Check again
                </button>
            {:else}
                <button class="primary" disabled={$processing || loading} on:click={moveIn}>
                    Move out of the game folder
                </button>
                <button class="secondary" on:click={() => (showItems = !showItems)} aria-expanded={showItems}>
                    {showItems ? "Hide the list" : "What moves"}
                </button>
            {/if}
            <button class="secondary" on:click={notNow}>Not now</button>
        </div>
    </section>
{/if}

<style>
    .home-card {
        display: flex;
        gap: 20px;
        align-items: flex-start;
        justify-content: space-between;
        padding: 20px;
        background: var(--surface-panel, #171a21);
        border: 1px solid var(--border-subtle, #30353f);
        border-radius: 10px;
        min-width: 0;
    }
    .home-card.moved {
        border-color: #3a4a40;
    }
    .home-card.problem {
        border-color: #5a4630;
    }
    .home-card.slim {
        align-items: center;
        padding: 11px 16px;
        color: var(--text-secondary, #9da6b6);
        font-size: 12px;
    }
    .slim p {
        margin: 0;
    }
    .copy {
        display: flex;
        flex-direction: column;
        gap: 8px;
        min-width: 0;
        flex: 1 1 auto;
    }
    .eyebrow {
        margin: 0;
        color: var(--accent, #eeb66b);
        font-size: 10px;
        font-weight: 700;
        letter-spacing: 0.14em;
        text-transform: uppercase;
    }
    h2 {
        margin: 0;
        color: var(--text-primary, #eef0f4);
        font-size: 15px;
        font-weight: 650;
        line-height: 1.4;
    }
    p {
        margin: 0;
        color: var(--text-secondary, #9da6b6);
        font-size: 12px;
        line-height: 1.6;
    }
    .detail {
        color: #bac3d2;
    }
    code {
        font-family: Consolas, monospace;
        font-size: 11px;
        color: var(--text-primary, #eef0f4);
        overflow-wrap: anywhere;
    }
    .path-row {
        display: flex;
        align-items: center;
        gap: 8px;
        min-width: 0;
    }
    .path-row code {
        min-width: 0;
        padding: 6px 9px;
        border: 1px solid var(--border-subtle, #30353f);
        border-radius: 6px;
        background: var(--surface-base, #101217);
    }
    .warning {
        color: var(--accent, #eeb66b);
    }
    .refusals,
    .items {
        margin: 2px 0 0;
        padding: 0;
        list-style: none;
        display: flex;
        flex-direction: column;
        gap: 4px;
        font-size: 12px;
        color: #bac3d2;
        overflow-wrap: anywhere;
    }
    .refusals li::before {
        content: "• ";
        color: var(--accent, #eeb66b);
    }
    .items li span {
        display: inline-block;
        min-width: 96px;
        margin-right: 8px;
        color: var(--text-secondary, #9da6b6);
        font-size: 11px;
    }
    .items .stays {
        color: var(--text-secondary, #9da6b6);
    }
    .steam-option summary {
        cursor: pointer;
        color: var(--text-secondary, #9da6b6);
        font-size: 12px;
    }
    .steam-option[open] {
        display: flex;
        flex-direction: column;
        gap: 6px;
    }
    .steam-option p {
        margin-top: 6px;
    }
    .copied {
        color: #9ac7ae;
        font-size: 11px;
    }
    .actions {
        display: flex;
        flex-direction: column;
        align-items: stretch;
        gap: 8px;
        flex-shrink: 0;
    }
    button {
        margin: 0;
        min-height: 35px;
        padding: 8px 14px;
        border: 1px solid var(--border-subtle, #30353f);
        border-radius: 7px;
        font-size: 12px;
        font-weight: 600;
        white-space: nowrap;
    }
    .primary {
        background: var(--accent, #eeb66b);
        border-color: transparent;
        color: #23190d;
    }
    .primary:hover:not(:disabled) {
        background: #f5c78a;
    }
    .secondary {
        background: var(--surface-raised, #20242c);
        color: var(--text-primary, #eef0f4);
    }
    .secondary:hover:not(:disabled) {
        border-color: #515967;
        background: #282e38;
    }
    .icon {
        display: grid;
        place-items: center;
        width: 32px;
        min-height: 30px;
        padding: 0;
        flex-shrink: 0;
        background: var(--surface-raised, #20242c);
        color: var(--text-secondary, #9da6b6);
    }
    .icon :global(svg) {
        width: 15px;
        height: 15px;
    }
    .link {
        min-height: 0;
        padding: 0;
        border: none;
        background: none;
        color: var(--accent, #eeb66b);
    }
    button:disabled {
        opacity: 0.45;
    }
    button:focus-visible,
    summary:focus-visible {
        outline: 2px solid var(--accent, #eeb66b);
        outline-offset: 3px;
    }
    @media (max-width: 820px) {
        .home-card {
            flex-direction: column;
        }
        .actions {
            flex-direction: row;
            flex-wrap: wrap;
        }
    }
</style>
