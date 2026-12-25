<script lang="ts">
    import { tick } from "svelte";
    import LucideArrowLeft from "~icons/lucide/arrow-left";
    import LucideCheck from "~icons/lucide/check";
    import LucideExternalLink from "~icons/lucide/external-link";
    import LucidePackage from "~icons/lucide/package";
    import LucideRefresh from "~icons/lucide/refresh-cw";
    import LucideTrash from "~icons/lucide/trash-2";
    import * as dialog from "../dialog";
    import { formatSizeKb } from "../format";
    import type { Game } from "../games";
    import { processing, storeChannel } from "../store";
    import { openFolder, openWebLink } from "../utils";
    import GamePage from "./GamePage.svelte";
    import { CHANNELS, install, isUpdate, readShelf, remove, views, type Coming, type Offer } from "./shop";

    export let game: Game;
    export let running: boolean;
    /** Why the store is empty, when it isn't just this channel. */
    export let whyEmpty = "";
    export let onChanged: () => Promise<void>;

    let open: string | null = null;
    let back: HTMLButtonElement;
    const titles: Record<string, HTMLButtonElement> = {};

    $: view = $views[game.id];
    $: shelf = view?.shelf ?? null;
    $: offers = shelf?.offers ?? [];
    $: coming = shelf?.coming ?? [];
    $: loader = offers.find(offer => offer.isLoader);
    $: mods = offers.filter(offer => !offer.isLoader);
    $: updates = offers.filter(isUpdate);
    $: shown = offers.find(offer => offer.id === open);
    $: locked = $processing || running;

    const LABELS: Record<string, string> = {
        new: "Install",
        update: "Update",
        rebuilt: "Update",
        repair: "Repair",
        yours: "Replace",
        older: "Go back"
    };

    function standing(offer: Offer): string {
        const off = offer.enabled ? "" : ", turned off";
        switch (offer.state) {
            case "current":
                return `Installed${off}`;
            case "update":
                return `${offer.installed} → ${offer.version}${off}`;
            case "older":
                return `You have ${offer.installed}, which is newer${off}`;
            case "rebuilt":
                return `New build of ${offer.version}${off}`;
            case "repair":
                return "Files are missing or changed";
            case "yours":
                return `Installed by hand${offer.installed ? `, ${offer.installed}` : ""}`;
            case "blocked":
                return offer.reason ?? "";
            default:
                return `${offer.version} · ${size(offer.download || offer.size)}`;
        }
    }

    const size = (bytes: number) => (bytes < 1024 ? "Under 1 KB" : formatSizeKb(bytes / 1024));
    const day = (date: string) => {
        // A date alone would count as midnight in London, which can be the day before here.
        const value = new Date(date.length === 10 ? `${date}T00:00` : date);
        return Number.isNaN(value.valueOf()) ? date : value.toLocaleDateString("en", { dateStyle: "medium" });
    };

    async function get(chosen: Offer[]) {
        if (locked || !shelf) return;
        const replaces = [...new Set(chosen.flatMap(offer => offer.replaces))];
        if (replaces.length) {
            const names = replaces.join(", ");
            const question =
                `You installed ${names} by hand. The store's copy takes ${replaces.length === 1 ? "its" : "their"} ` +
                "place, and yours is kept in a backup folder. Settings stay as they are.";
            const answers = { title: "Replace your own copy?", okLabel: "Replace", cancelLabel: "Cancel" };
            if (!(await dialog.confirm(question, answers))) return;
        }
        const ids = chosen.map(offer => offer.id);
        const installed = await install(game.id, shelf, ids, replaces.length > 0);
        await onChanged();
        if (installed?.backup) {
            await showBackup(
                `Installed ${installed.names.join(", ")}`,
                "Your own files that were replaced are kept in a backup folder.",
                installed.backup
            );
        }
    }

    async function showBackup(title: string, text: string, folder: string) {
        const answers = { title, okLabel: "Open folder", cancelLabel: "Close" };
        if (await dialog.confirm(text, answers)) await openFolder(folder);
    }

    async function removeMod(offer: Offer) {
        const needed = offer.neededBy.length ? ` ${offer.neededBy.join(", ")} won't work without it.` : "";
        const question = `${offer.name} is removed.${needed} Its settings stay for when you install it again.`;
        if (!(await dialog.confirm(question, { title: "Remove mod", okLabel: "Remove" }))) return;
        const backup = await remove(game.id, offer);
        await onChanged();
        if (backup) {
            const text = "You had changed some of its files. They are kept in a backup folder.";
            await showBackup(`Removed ${offer.name}`, text, backup);
        }
    }

    async function showDetails(offer: Offer) {
        open = offer.id;
        await tick();
        back?.focus();
    }

    async function closeDetails() {
        const id = open;
        open = null;
        await tick();
        if (id) titles[id]?.focus();
    }
</script>

{#snippet picture(offer: Offer | Coming)}
    <span class="picture">
        {#if offer.picture}
            <img src={offer.picture.address} alt={offer.picture.alt} loading="lazy" draggable="false" />
        {:else}
            <LucidePackage aria-hidden="true" />
        {/if}
    </span>
{/snippet}

{#snippet action(offer: Offer)}
    {#if offer.state === "current"}
        <span class="done"><LucideCheck aria-hidden="true" /> {offer.enabled ? "Installed" : "Turned off"}</span>
    {:else if offer.state !== "blocked"}
        <button
            class="get"
            class:primary={offer.state !== "yours" && offer.state !== "older"}
            aria-label="{LABELS[offer.state]} {offer.name}"
            disabled={locked}
            on:click={() => get([offer])}
        >
            {LABELS[offer.state]}
        </button>
    {/if}
{/snippet}

{#if shown}
    <GamePage>
        <div class="crumb">
            <button bind:this={back} on:click={closeDetails}><LucideArrowLeft aria-hidden="true" /> Store</button>
        </div>
        <article class="details">
            {#if shown.picture}{@render picture(shown)}{/if}
            <header>
                <div>
                    <h1>{shown.name}</h1>
                    <p>{shown.summary || (shown.isLoader ? `Loads the mods of ${game.name}.` : "")}</p>
                </div>
                <div class="actions">
                    {@render action(shown)}
                    {#if !shown.isLoader && ["current", "update", "rebuilt", "older", "repair"].includes(shown.state)}
                        <button disabled={locked} on:click={() => removeMod(shown!)}>
                            <LucideTrash aria-hidden="true" /> Remove
                        </button>
                    {/if}
                    {#if shown.page}
                        <button on:click={() => openWebLink(shown!.page!)}>
                            <LucideExternalLink aria-hidden="true" /> On modstoke.com
                        </button>
                    {/if}
                </div>
            </header>
            {#if shown.reason}<p class="problem" role="status">{shown.reason}</p>{/if}
            {#if shown.warning}<p class="problem" role="status">{shown.warning}</p>{/if}
            <dl>
                <div>
                    <dt>Version</dt>
                    <dd>{shown.version}</dd>
                </div>
                {#if shown.installed}<div>
                        <dt>You have</dt>
                        <dd>{shown.installed}</dd>
                    </div>{/if}
                <div>
                    <dt>Size</dt>
                    <dd>{size(shown.size)}</dd>
                </div>
                {#if shown.state !== "current" && shown.state !== "blocked"}
                    <div>
                        <dt>To download</dt>
                        <dd>{shown.download ? size(shown.download) : "Nothing"}</dd>
                    </div>
                {/if}
                {#if shown.brings.length}<div>
                        <dt>Comes with</dt>
                        <dd>{shown.brings.join(", ")}</dd>
                    </div>{/if}
            </dl>
            {#if shown.description}
                {#each shown.description.split(/\n{2,}/) as paragraph, index (index)}<p>{paragraph}</p>{/each}
            {/if}
            {#if shown.changes.length}
                <section class="changes">
                    <h2>What's new</h2>
                    {#each shown.changes as change (change.version)}
                        <div>
                            <strong>{change.version}</strong>
                            <span>{day(change.date)}</span>
                            <p>{change.text}</p>
                        </div>
                    {/each}
                </section>
            {/if}
        </article>
    </GamePage>
{:else}
    <GamePage
        title="Store"
        description={running
            ? `${game.name} is running. Close it to install.`
            : "Installs and updates from modstoke.com. Only files you don't have yet are downloaded."}
    >
        <svelte:fragment slot="actions">
            <label class="channel">
                <span>Channel</span>
                <select bind:value={$storeChannel} disabled={$processing}>
                    {#each CHANNELS as channel (channel.id)}
                        <option value={channel.id}>{channel.label}</option>
                    {/each}
                </select>
            </label>
            <button
                class="icon"
                class:turning={view?.loading}
                aria-label="Look again"
                title="Look again"
                disabled={$processing || view?.loading}
                on:click={() => readShelf(game.id)}
            >
                <LucideRefresh aria-hidden="true" />
            </button>
            {#if updates.length && !view?.problem}
                <button class="primary" disabled={locked} on:click={() => get(updates)}>
                    {updates.length === 1 ? "Update 1" : `Update all ${updates.length}`}
                </button>
            {/if}
        </svelte:fragment>

        {#if view?.problem}
            <section class="card problem" role="alert">
                <h2>The store can't be reached</h2>
                <p>{view.problem}</p>
                <div class="actions">
                    <button disabled={view.loading} on:click={() => readShelf(game.id)}>Try again</button>
                </div>
            </section>
        {:else if shelf?.needsManager !== null && shelf?.needsManager !== undefined}
            <section class="card">
                <h2>This store needs a newer Modstoke Manager</h2>
                <p>
                    {shelf.needsManager ? `Version ${shelf.needsManager} or later can read it.` : ""} The Manager updates
                    itself from the button at the top.
                </p>
            </section>
        {:else if !shelf && (!view || view.loading)}
            <div class="shelf" role="status" aria-label="Looking at the store">
                {#each [0, 1, 2] as place (place)}<div class="offer waiting"></div>{/each}
            </div>
        {:else if !offers.length && !coming.length}
            <section class="card empty">
                <LucidePackage aria-hidden="true" />
                <h2>Nothing here yet</h2>
                <p>
                    {#if whyEmpty}{whyEmpty}{:else}
                        The {CHANNELS.find(channel => channel.id === $storeChannel)?.label.toLowerCase()} channel has no mods
                        for {game.name}. Mods you already have can be installed from the Mods page.
                    {/if}
                </p>
            </section>
        {/if}

        {#if shelf?.recovered}
            <p class="problem" role="status">
                The last install was cut short, so its changes were undone. You can start it again.
            </p>
        {/if}
        {#if loader && !view?.problem}
            <section class="card across loader">
                <div class="copy">
                    <h2>
                        <button class="title" bind:this={titles[loader.id]} on:click={() => showDetails(loader!)}>
                            {loader.name}
                        </button>
                    </h2>
                    <p>{standing(loader)}</p>
                </div>
                {@render action(loader)}
            </section>
        {/if}
        {#if mods.length && !view?.problem}
            <ul class="shelf">
                {#each mods as offer (offer.id)}
                    <li class="offer" class:off={offer.state === "blocked"}>
                        {@render picture(offer)}
                        <div class="about">
                            <h2>
                                <button class="title" bind:this={titles[offer.id]} on:click={() => showDetails(offer)}>
                                    {offer.name}
                                </button>
                            </h2>
                            {#if offer.summary}<p>{offer.summary}</p>{/if}
                        </div>
                        <footer>
                            <small class:problem={offer.state === "blocked" || !!offer.warning}>
                                {offer.warning && offer.state !== "blocked" ? offer.warning : standing(offer)}
                            </small>
                            {@render action(offer)}
                        </footer>
                    </li>
                {/each}
            </ul>
        {/if}
        {#if coming.length && !view?.problem}
            <section class="coming">
                <h2>In development</h2>
                <ul class="shelf">
                    {#each coming as mod (mod.id)}
                        <li class="offer">
                            {@render picture(mod)}
                            <div class="about">
                                <h3>
                                    <button
                                        class="title"
                                        disabled={!mod.page}
                                        on:click={() => mod.page && openWebLink(mod.page)}
                                    >
                                        {mod.name}
                                    </button>
                                </h3>
                                {#if mod.summary}<p>{mod.summary}</p>{/if}
                            </div>
                            <footer>
                                <small>Not out yet</small>
                                {#if mod.page}<LucideExternalLink aria-label="On modstoke.com" />{/if}
                            </footer>
                        </li>
                    {/each}
                </ul>
            </section>
        {/if}
        {#if shelf?.published && !view?.problem}
            <p class="published">
                Last changed {day(shelf.published)}{shelf.notes ? `. ${shelf.notes}` : ""}
            </p>
        {/if}
    </GamePage>
{/if}

<style>
    .shelf {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(258px, 1fr));
        gap: 16px;
        margin: 0;
        padding: 0;
        list-style: none;
    }
    .offer {
        position: relative;
        display: flex;
        flex-direction: column;
        min-width: 0;
        overflow: hidden;
        border: 1px solid var(--border-subtle);
        border-radius: 14px;
        background: var(--surface-panel);
        transition:
            border-color 0.16s ease,
            background-color 0.16s ease;
    }
    .offer:not(.waiting):hover {
        border-color: color-mix(in srgb, var(--accent) 45%, transparent);
        background: var(--surface-raised);
    }
    .offer.off :is(.picture, h2, .about p) {
        opacity: 0.55;
    }
    .waiting {
        height: 262px;
        animation: wait 1.4s ease-in-out infinite alternate;
    }
    .picture {
        display: grid;
        place-items: center;
        aspect-ratio: 16 / 9;
        overflow: hidden;
        background: linear-gradient(140deg, color-mix(in srgb, var(--accent) 24%, #171c1e), #12161a 72%);
        color: color-mix(in srgb, var(--accent) 70%, #fff);
        font-size: 34px;
    }
    .picture img {
        width: 100%;
        height: 100%;
        object-fit: cover;
    }
    .about {
        display: flex;
        flex: 1 1 auto;
        flex-direction: column;
        gap: 6px;
        padding: 15px 16px 0;
    }
    .title {
        min-height: 0;
        padding: 0;
        border: 0;
        background: none;
        box-shadow: none;
        color: inherit;
        font: inherit;
        text-align: left;
        overflow-wrap: anywhere;
    }
    .title:enabled:hover {
        background: none;
    }
    /* The whole card opens the details; its button lies above. */
    .title::after {
        position: absolute;
        inset: 0;
        content: "";
    }
    .title:focus-visible {
        outline: none;
    }
    .title:focus-visible::after {
        border-radius: 13px;
        outline: 2px solid var(--accent);
        outline-offset: -2px;
    }
    .loader {
        position: relative;
    }
    .offer footer {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
        min-height: 36px;
        padding: 14px 16px 16px;
    }
    small {
        min-width: 0;
        color: var(--text-secondary);
        font-size: 12px;
        line-height: 1.4;
        overflow-wrap: anywhere;
    }
    .get {
        position: relative;
        z-index: 1;
        flex-shrink: 0;
        justify-content: center;
        min-width: 84px;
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
    .offer .done {
        font-size: 0;
    }
    .offer .done :global(svg) {
        font-size: 18px;
    }
    .problem:is(p, small) {
        color: #f0b47c;
    }
    .coming {
        display: flex;
        flex-direction: column;
        gap: 14px;
    }
    .coming footer :global(svg) {
        flex-shrink: 0;
        color: var(--text-secondary);
        font-size: 15px;
    }
    .published {
        font-size: 12px !important;
    }
    .channel {
        display: inline-flex;
        align-items: center;
        gap: 9px;
        color: var(--text-secondary);
        font-size: 12px;
    }
    .icon {
        display: grid !important;
        place-items: center;
        width: 38px;
        padding: 0;
        font-size: 16px;
    }
    .turning :global(svg) {
        animation: turn 0.9s linear infinite;
    }
    .empty {
        align-items: center;
        padding: 54px 24px !important;
        text-align: center;
    }
    .empty :global(svg) {
        color: var(--text-secondary);
        font-size: 30px;
    }
    .empty p {
        max-width: 440px;
    }
    .crumb button {
        display: inline-flex;
        align-items: center;
        gap: 8px;
    }
    .details {
        display: flex;
        flex-direction: column;
        gap: 18px;
    }
    .details > .picture {
        aspect-ratio: auto;
        height: clamp(170px, 34vh, 340px);
        border-radius: 14px;
        font-size: 54px;
    }
    .details header {
        display: flex;
        flex-wrap: wrap;
        align-items: flex-start;
        justify-content: space-between;
        gap: 14px 24px;
    }
    .details header > div:first-child {
        flex: 1 1 320px;
    }
    .details h1 {
        margin: 0 0 6px;
    }
    .details header .actions {
        align-items: center;
    }
    .details > p {
        max-width: 720px;
        white-space: pre-line;
        user-select: text;
    }
    dl {
        display: flex;
        flex-wrap: wrap;
        gap: 14px 34px;
        margin: 0;
        padding: 16px 0;
        border-block: 1px solid var(--border-subtle);
    }
    dt {
        color: var(--text-secondary);
        font-size: 12px;
    }
    dd {
        margin: 4px 0 0;
        font-size: 14px;
        font-weight: 600;
    }
    .changes {
        display: flex;
        flex-direction: column;
        gap: 12px;
    }
    .changes div {
        display: grid;
        grid-template-columns: 74px 110px 1fr;
        gap: 12px;
        align-items: baseline;
        font-size: 13px;
    }
    .changes span {
        color: var(--text-secondary);
        font-size: 12px;
    }
    @keyframes wait {
        to {
            opacity: 0.45;
        }
    }
    @keyframes turn {
        to {
            transform: rotate(1turn);
        }
    }
    @media (prefers-reduced-motion: reduce) {
        .waiting,
        .turning :global(svg) {
            animation: none;
        }
    }
</style>
