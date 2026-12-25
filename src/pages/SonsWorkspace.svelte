<script lang="ts">
    import LucideCode from "~icons/lucide/code-2";
    import LucideLayers from "~icons/lucide/layers";
    import LucideLayoutDashboard from "~icons/lucide/layout-dashboard";
    import LucideLibrary from "~icons/lucide/library";
    import LucidePackage from "~icons/lucide/package";
    import LucideGlobe from "~icons/lucide/globe";
    import LucideServer from "~icons/lucide/server";
    import LucideUsers from "~icons/lucide/users";
    import { errorMessage } from "../lib/format";
    import { findGame, games } from "../lib/games";
    import GameSidebar, { type GamePage } from "../lib/game/GameSidebar.svelte";
    import { selectedInstallation } from "../lib/installationProfiles";
    import ServerDirectory from "../lib/server/ServerDirectory.svelte";
    import { isPathValid } from "../lib/store";
    import MainPage from "./MainPage.svelte";

    /** The workspace stays open behind another game's, so its pages keep their state. */
    export let active: boolean;
    export let requestedServerId: string | null;
    export let requestRevision: number;

    const game = findGame("sons")!;
    const list: GamePage[] = [
        { id: "main", label: "Overview", group: "Game", icon: LucideLayoutDashboard },
        { id: "installed", label: "Installed mods", group: "Game", icon: LucidePackage },
        { id: "mods", label: "Browse mods", group: "Game", icon: LucideLibrary },
        { id: "directory", label: "Server browser", group: "Game", icon: LucideGlobe },
        { id: "loaders", label: "Loader & console", group: "Toolkit", icon: LucideLayers },
        { id: "servers", label: "Dedicated servers", group: "Toolkit", icon: LucideServer },
        { id: "multiplayer", label: "Multiplayer", group: "Toolkit", icon: LucideUsers },
        { id: "modding", label: "Creator tools", group: "Toolkit", icon: LucideCode }
    ];

    let page = "main";
    let catalogRevision = 0;
    let displayedCatalogRevision = 0;
    let modsPage: Promise<typeof import("./ModHub.svelte")> | null = null;
    let moddingPage: Promise<typeof import("./Modding.svelte")> | null = null;
    let installedPage: Promise<typeof import("./InstalledMods.svelte")> | null = null;
    let serversPage: Promise<typeof import("./Servers.svelte")> | null = null;

    $: if (requestRevision) select("directory");
    $: serverSelected = $selectedInstallation?.target.kind === "server";

    function select(id: string) {
        if (id === "mods") {
            modsPage ??= import("./ModHub.svelte");
            displayedCatalogRevision = catalogRevision;
        }
        if (id === "modding") moddingPage ??= import("./Modding.svelte");
        if (id === "installed") installedPage ??= import("./InstalledMods.svelte");
        if (id === "servers") serversPage ??= import("./Servers.svelte");
        page = id;
    }
</script>

<section class="game-workspace" hidden={!active} aria-label="Sons of the Forest">
    <GameSidebar
        {game}
        {list}
        current={page}
        onSelect={select}
        playNote={serverSelected ? "A server is selected" : $games.sons?.home ? "with Modstoke" : "through Steam"}
        playDisabled={!$isPathValid || serverSelected}
    />
    <div class="page-workspace">
        <div
            class="container"
            id="sons-panel-main"
            role="tabpanel"
            aria-labelledby="sons-tab-main"
            hidden={page !== "main"}
            tabindex="0"
        >
            {#if active && page === "main"}
                <MainPage on:navigate={event => select(event.detail.id)} />
            {/if}
        </div>
        {#each ["loaders", "multiplayer"] as section}
            <div
                class="container"
                id="sons-panel-{section}"
                role="tabpanel"
                aria-labelledby="sons-tab-{section}"
                hidden={page !== section}
                tabindex="0"
            >
                {#if active && page === section}<MainPage
                        view={section === "loaders" ? "loaders" : "multiplayer"}
                        on:navigate={event => select(event.detail.id)}
                    />{/if}
            </div>
        {/each}
        <div
            class="container"
            id="sons-panel-installed"
            role="tabpanel"
            aria-labelledby="sons-tab-installed"
            hidden={page !== "installed"}
            tabindex="0"
        >
            {#if active && page === "installed" && installedPage}
                {#await installedPage}<div class="page-status" role="status">Loading installed mods…</div>
                {:then module}<module.default
                        on:navigate={event => select(event.detail.id)}
                        on:changed={() => catalogRevision++}
                    />
                {:catch error}<div class="page-status" role="alert">
                        <p>{errorMessage(error)}</p>
                        <button on:click={() => (installedPage = import("./InstalledMods.svelte"))}> Retry </button>
                    </div>{/await}
            {/if}
        </div>
        <div
            class="container"
            id="sons-panel-servers"
            role="tabpanel"
            aria-labelledby="sons-tab-servers"
            hidden={page !== "servers"}
            tabindex="0"
        >
            {#if active && page === "servers" && serversPage}
                {#await serversPage}<div class="page-status" role="status">Loading dedicated servers…</div>
                {:then module}<module.default />
                {:catch error}<div class="page-status" role="alert">
                        <p>{errorMessage(error)}</p>
                        <button on:click={() => (serversPage = import("./Servers.svelte"))}>Retry</button>
                    </div>{/await}
            {/if}
        </div>
        <div
            class="container"
            id="sons-panel-directory"
            role="tabpanel"
            aria-labelledby="sons-tab-directory"
            hidden={page !== "directory"}
            tabindex="0"
        >
            {#if active && page === "directory"}<ServerDirectory {requestedServerId} {requestRevision} />{/if}
        </div>
        <div
            class="container"
            id="sons-panel-mods"
            role="tabpanel"
            aria-labelledby="sons-tab-mods"
            hidden={page !== "mods"}
            tabindex="0"
        >
            {#if modsPage}
                {#await modsPage}
                    <div class="page-status" role="status">Loading mod library…</div>
                {:then module}
                    {#key displayedCatalogRevision}<module.default isActive={active && page === "mods"} />{/key}
                {:catch error}
                    <div class="page-status" role="alert">
                        <strong>The mod library could not be loaded.</strong>
                        <p>{errorMessage(error)}</p>
                        <button
                            type="button"
                            on:click={() => {
                                modsPage = import("./ModHub.svelte");
                            }}
                        >
                            Retry loading library
                        </button>
                    </div>
                {/await}
            {/if}
        </div>
        <div
            class="container"
            id="sons-panel-modding"
            role="tabpanel"
            aria-labelledby="sons-tab-modding"
            hidden={page !== "modding"}
            tabindex="0"
        >
            {#if active && moddingPage && page === "modding"}
                {#await moddingPage}
                    <div class="page-status" role="status">Loading creator tools…</div>
                {:then module}
                    <module.default />
                {:catch error}
                    <div class="page-status" role="alert">
                        <strong>Creator tools could not be loaded.</strong>
                        <p>{errorMessage(error)}</p>
                        <button
                            type="button"
                            on:click={() => {
                                moddingPage = import("./Modding.svelte");
                            }}
                        >
                            Retry loading creator tools
                        </button>
                    </div>
                {/await}
            {/if}
        </div>
    </div>
</section>

<style>
    .page-status {
        margin: auto;
        padding: 32px;
        max-width: 480px;
        text-align: center;
        background: var(--surface-panel);
        border: 1px solid var(--border-subtle);
        border-radius: 12px;
    }
    .page-status p {
        color: var(--text-secondary);
        overflow-wrap: anywhere;
    }
</style>
