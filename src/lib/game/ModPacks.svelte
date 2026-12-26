<script lang="ts">
    import LucideCheck from "~icons/lucide/check";
    import LucideFileUp from "~icons/lucide/file-up";
    import LucideLayers from "~icons/lucide/layers";
    import LucidePlus from "~icons/lucide/plus";
    import LucideShare from "~icons/lucide/share";
    import LucideTrash from "~icons/lucide/trash-2";
    import { errorMessage } from "../format";
    import type { Game } from "../games";
    import GamePage from "./GamePage.svelte";
    import * as dialog from "../dialog";
    import { addPack, hasSettings, readPacks, removePack, savePack, sharePack, usePack, type SavedPack } from "./packs";
    import { getOffers, views } from "./shop";

    export let game: Game;
    export let running: boolean;
    export let locked: boolean;
    /** What is installed now, so the page follows it. */
    export let mods: { enabled: boolean }[];
    export let onChanged: () => Promise<void>;

    let saved: SavedPack[] | null = null;
    let problem = "";
    let naming = false;
    let name = "";
    let withSettings = true;
    let field: HTMLInputElement;

    $: offered = ($views[game.id]?.shelf?.offers ?? []).filter(offer => offer.isPack);
    $: void load(mods);

    async function load(_mods: typeof mods) {
        try {
            saved = await readPacks(game.id);
            problem = "";
        } catch (error) {
            problem = errorMessage(error);
        }
    }

    async function change(work: () => Promise<unknown>) {
        await work();
        await load(mods);
    }

    async function save() {
        if (!name.trim()) return field.focus();
        if (!(await savePack(game.id, name, withSettings))) return;
        naming = false;
        name = "";
        await load(mods);
    }

    async function overwrite({ file, pack }: SavedPack) {
        const question = `${pack.name} becomes what you have installed now, with the same mods on and off.`;
        if (!(await dialog.confirm(question, { title: "Update pack", okLabel: "Update" }))) return;
        await change(() => savePack(game.id, pack.name, hasSettings(pack), file));
    }

    const day = (date: string) => new Date(date).toLocaleDateString("en", { dateStyle: "medium" });

    function facts({ pack }: SavedPack) {
        const on = pack.mods.filter(mod => mod.enabled).length;
        const count = `${pack.mods.length} ${pack.mods.length === 1 ? "mod" : "mods"}`;
        return [
            on === pack.mods.length ? count : `${count}, ${on} on`,
            hasSettings(pack) ? "with settings" : "",
            Number.isNaN(Date.parse(pack.saved)) ? "" : `saved ${day(pack.saved)}`
        ]
            .filter(Boolean)
            .join(" · ");
    }

    function focus(input: HTMLInputElement) {
        input.focus();
    }
</script>

<GamePage
    title="Packs"
    description={running
        ? `${game.name} is running. Close it to use a pack.`
        : "A pack remembers which mods you play with. Switch between them, or share one as a small file."}
>
    <svelte:fragment slot="actions">
        <button disabled={locked && !running} on:click={() => change(() => addPack(game.id))}>
            <LucideFileUp aria-hidden="true" /> Add from file
        </button>
        <button class="primary" disabled={naming || !mods.length} on:click={() => (naming = true)}>
            <LucidePlus aria-hidden="true" /> Save my mods
        </button>
    </svelte:fragment>

    {#if naming}
        <form class="card naming" on:submit|preventDefault={save}>
            <label class="name">
                <span>Name of the pack</span>
                <input
                    type="text"
                    maxlength="80"
                    autocomplete="off"
                    placeholder="My favorites"
                    bind:value={name}
                    bind:this={field}
                    use:focus
                />
            </label>
            <label class="settings">
                <input type="checkbox" bind:checked={withSettings} />
                <span>Add the settings of the mods</span>
            </label>
            <div class="actions">
                <button class="primary" type="submit" disabled={!name.trim()}>Save pack</button>
                <button type="button" on:click={() => (naming = false)}>Cancel</button>
            </div>
        </form>
    {/if}
    {#if problem}<p class="problem" role="alert">{problem}</p>{/if}

    {#if offered.length}
        <section class="group">
            <h2>From the store</h2>
            <ul>
                {#each offered as offer (offer.id)}
                    <li class="card">
                        <div class="head">
                            <div>
                                <h3>{offer.name}</h3>
                                {#if offer.summary}<p>{offer.summary}</p>{/if}
                            </div>
                            {#if offer.state === "current"}
                                <span class="done"><LucideCheck aria-hidden="true" /> Installed</span>
                            {:else if offer.state !== "blocked"}
                                <button
                                    class="primary"
                                    disabled={locked}
                                    on:click={() => getOffers(game.id, [offer], onChanged)}
                                >
                                    {offer.brings.length ? "Install" : "Turn on"}
                                </button>
                            {/if}
                        </div>
                        <p class="mods">{offer.mods.join(", ")}</p>
                        {#if offer.reason}<p class="problem">{offer.reason}</p>{/if}
                    </li>
                {/each}
            </ul>
        </section>
    {/if}

    <section class="group">
        {#if offered.length && !(naming && !saved?.length)}<h2>Yours</h2>{/if}
        <ul>
            {#each saved ?? [] as found (found.file)}
                <li class="card" class:used={found.inUse}>
                    <div class="head">
                        <div>
                            <h3>{found.pack.name}</h3>
                            <small>{facts(found)}</small>
                        </div>
                        {#if found.inUse}
                            <span class="done"><LucideCheck aria-hidden="true" /> In use</span>
                        {/if}
                        {#if !found.inUse || hasSettings(found.pack)}
                            <button
                                class:primary={!found.inUse}
                                disabled={locked}
                                on:click={() => change(() => usePack(game, found, onChanged))}
                            >
                                {found.inUse ? "Use again" : "Use"}
                            </button>
                        {/if}
                    </div>
                    <ul class="chips" aria-label="Mods in {found.pack.name}">
                        {#each found.pack.mods as mod, at (mod.id)}
                            {@const { installed, isOlder } = found.mods[at]}
                            <li class:off={!mod.enabled} class:missing={mod.enabled && (!installed || isOlder)}>
                                {mod.name}
                                {#if !mod.enabled}<span>off</span>
                                {:else if !installed}<span>not installed</span>
                                {:else if isOlder}<span>yours is older than {mod.version}</span>{/if}
                            </li>
                        {/each}
                    </ul>
                    <div class="tools">
                        <button on:click={() => sharePack(found)}><LucideShare aria-hidden="true" /> Share</button>
                        <button disabled={!mods.length} on:click={() => overwrite(found)}>
                            <LucideLayers aria-hidden="true" /> Update from my mods
                        </button>
                        <button on:click={() => change(() => removePack(game.id, found))}>
                            <LucideTrash aria-hidden="true" /> Delete
                        </button>
                    </div>
                </li>
            {:else}
                {#if saved && !naming}
                    <li class="card empty">
                        <LucideLayers aria-hidden="true" />
                        <h3>No packs yet</h3>
                        <p>
                            {mods.length
                                ? "Save the mods you have on now, or add a pack someone sent you."
                                : "Add a pack someone sent you, or install some mods first and save them as one."}
                        </p>
                    </li>
                {/if}
            {/each}
        </ul>
    </section>
</GamePage>

<style>
    ul {
        display: flex;
        flex-direction: column;
        gap: 12px;
        margin: 0;
        padding: 0;
        list-style: none;
    }
    .group {
        display: flex;
        flex-direction: column;
        gap: 12px;
    }
    h3 {
        font-size: 15px;
        font-weight: 600;
        overflow-wrap: anywhere;
    }
    small {
        display: block;
        margin-top: 3px;
        color: var(--text-secondary);
        font-size: 12px;
    }
    .head {
        display: flex;
        align-items: center;
        gap: 14px;
    }
    .head > div {
        flex: 1 1 auto;
        min-width: 0;
    }
    .head button {
        flex-shrink: 0;
        justify-content: center;
        min-width: 84px;
    }
    .used {
        border-color: color-mix(in srgb, var(--accent) 45%, transparent);
    }
    .done {
        display: inline-flex;
        flex-shrink: 0;
        align-items: center;
        gap: 6px;
        color: var(--accent);
        font-size: 13px;
        font-weight: 600;
    }
    .chips {
        flex-flow: row wrap;
        gap: 6px;
    }
    .chips li {
        padding: 4px 10px;
        border: 1px solid var(--border-subtle);
        border-radius: 999px;
        background: rgba(255, 255, 255, 0.035);
        font-size: 12px;
        overflow-wrap: anywhere;
    }
    .chips span {
        margin-left: 4px;
        color: var(--text-secondary);
    }
    .chips .off {
        color: var(--text-secondary);
    }
    .chips .missing {
        border-color: color-mix(in srgb, #f0a35e 42%, transparent);
    }
    .chips .missing span,
    .problem {
        color: #f0b47c;
    }
    .tools {
        display: flex;
        flex-wrap: wrap;
        gap: 4px;
        margin: 0 0 -8px -10px;
    }
    .tools button {
        display: inline-flex;
        align-items: center;
        gap: 7px;
        min-height: 32px;
        padding: 0 10px;
        border-color: transparent;
        background: transparent;
        box-shadow: none;
        color: var(--text-secondary);
        font-size: 12px;
    }
    .tools button:enabled:hover {
        background: var(--surface-raised);
        color: var(--text-primary);
    }
    .naming {
        gap: 16px;
    }
    .name {
        display: flex;
        flex-direction: column;
        gap: 7px;
        max-width: 420px;
        font-size: 12px;
        color: var(--text-secondary);
    }
    .settings {
        padding-left: 27px;
        font-size: 13px;
    }
    .empty {
        align-items: center;
        padding: 48px 24px;
        text-align: center;
    }
    .empty :global(svg) {
        color: var(--text-secondary);
        font-size: 28px;
    }
    .empty p {
        max-width: 420px;
    }
</style>
