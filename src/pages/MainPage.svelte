<script lang="ts">
    import InstallFeature from "../lib/installers/InstallationComponent.svelte";
    import PathSelector from "../lib/PathSelector.svelte";
    import PackRecovery from "../lib/mods/PackRecovery.svelte";
    import ServerRequirements from "../lib/server/ServerRequirements.svelte";
    import ClientAdmission from "../lib/server/ClientAdmission.svelte";
    import AdminPermissions from "../lib/server/AdminPermissions.svelte";
    import LoaderConsole from "../lib/server/LoaderConsole.svelte";
    import { createEventDispatcher, onDestroy } from "svelte";
    import {
        installationProfiles,
        selectedInstallation,
        type InspectedInstallation
    } from "../lib/installationProfiles";
    import { invoke } from "@tauri-apps/api/core";
    import { openAcaiLoaderFeature, melonFeature } from "../lib/installers/featureInstaller";
    import {
        gameExePath,
        isPathValid,
        isDotnetInstalled,
        getDirectoryPath,
        processName,
        processProgress,
        processing
    } from "../lib/store";
    import {
        ensureLatestOpenAcaiLoader,
        getInstalledLoaderVersion,
        verifyInstalledLoader,
        type LoaderIntegrityReport
    } from "../lib/installers/openAcaiLoaderUpdater";
    import LucidePlay from "~icons/lucide/play";
    import LucideFolderOpen from "~icons/lucide/folder-open";
    import LucideShieldCheck from "~icons/lucide/shield-check";
    import LucideArrowUpRight from "~icons/lucide/arrow-up-right";
    import * as dialog from "@tauri-apps/plugin-dialog";

    export let view: "overview" | "loaders" | "multiplayer" = "overview";
    const dispatch = createEventDispatcher<{
        navigate: { id: "installed" | "mods" | "loaders" | "servers" | "multiplayer" | "modding" };
    }>();
    const workspaces = [
        {
            id: "installed" as const,
            title: "Installed mods",
            description: "Search your loadout, inspect packages and enable or disable mods.",
            action: "Manage mods",
            number: "01"
        },
        {
            id: "mods" as const,
            title: "Browse mods",
            description: "Find your next addition across SOTF Mod Hub and Nexus Mods.",
            action: "Explore the catalog",
            number: "02"
        },
        {
            id: "servers" as const,
            title: "Dedicated servers",
            description: "Manage installations, launch settings, native packages and world backups.",
            action: "Manage servers",
            number: "03"
        },
        {
            id: "loaders" as const,
            title: "Loaders",
            description: "Install, verify and repair the tools that run your mods.",
            action: "Manage loaders",
            number: "04"
        },
        {
            id: "multiplayer" as const,
            title: "Multiplayer",
            description: "Check server requirements, client participation and package recovery.",
            action: "Open multiplayer tools",
            number: "05"
        },
        {
            id: "modding" as const,
            title: "Creator tools",
            description: "Set up runtime inspection tools for your modding workflow.",
            action: "Open creator tools",
            number: "06"
        }
    ];
    $: title = view === "loaders" ? "Loaders" : view === "multiplayer" ? "Multiplayer" : "Sons of the Forest";
    $: description =
        view === "loaders"
            ? "Install, verify and repair your mod loaders."
            : view === "multiplayer"
              ? "Requirements, client participation and package recovery."
              : "Your game, mods and dedicated servers in one place.";
    $: playerCount = $installationProfiles?.registry.targets.filter(target => target.kind === "player").length ?? 0;
    $: serverCount = $installationProfiles?.registry.targets.filter(target => target.kind === "server").length ?? 0;
    let destroyed = false;
    onDestroy(() => {
        destroyed = true;
        loaderStatusRequestId++;
    });
    let features = [melonFeature, openAcaiLoaderFeature];
    let staffOpen = false;
    // Once opened, the editor stays mounted so collapsing it keeps unsaved changes.
    let staffMounted = false;
    $: if (staffOpen) staffMounted = true;
    let loaderReport: LoaderIntegrityReport | null = null;
    let loaderStatus = "Not checked";
    let loaderStatusClass = "manual";
    let lastCheckedLoaderExePath = "";
    let loaderStatusRequestId = 0;
    let loaderProgressRequestId = 0;

    $: if (view === "loaders" && $isPathValid && $gameExePath && $gameExePath !== lastCheckedLoaderExePath) {
        loaderReport = null;
        loaderStatus = "Checking loader files...";
        loaderStatusClass = "manual";
        void refreshLoaderStatus(false);
    }

    $: if (!$isPathValid) {
        lastCheckedLoaderExePath = "";
        loaderReport = null;
        loaderStatus = "Not checked";
        loaderStatusClass = "manual";
    }

    async function openFolder() {
        try {
            await invoke("open_folder", { path: await getDirectoryPath() });
        } catch (error) {
            await dialog.message(`${error}`, { title: "Open folder", kind: "error" });
        }
    }

    async function startGame() {
        if ($processing || !$isPathValid || $selectedInstallation?.target.kind !== "player") return;
        const selectedExecutable = $gameExePath;
        const selectedId = $selectedInstallation.target.id;
        const selectedRoot = $selectedInstallation.root;
        if (!$selectedInstallation.available || !selectedRoot) return;
        processing.set(true);
        processName.set("Preparing Sons of the Forest...");
        processProgress.set(0);
        try {
            const steamExecutable = await invoke<string | null>("get_steam_path");
            const steamInstallation = steamExecutable
                ? await invoke<InspectedInstallation>("inspect_installation_target", { executable: steamExecutable })
                : null;
            if (!steamInstallation?.available || steamInstallation.target.id !== selectedId) {
                await dialog.message(
                    "Steam does not point to this installation. Open its folder to launch this copy through your usual launcher.",
                    {
                        title: "Selected installation",
                        kind: "info"
                    }
                );
                return;
            }
            await invoke("check_player_launch_ready", { gameRoot: selectedRoot });
            const installedVersion = await getInstalledLoaderVersion();
            if (installedVersion) {
                loaderReport = await ensureLatestOpenAcaiLoader(true);
                updateLoaderStatus(loaderReport);
            }
            if (
                $isPathValid &&
                $gameExePath === selectedExecutable &&
                $selectedInstallation?.target.id === selectedId &&
                $selectedInstallation.root === selectedRoot
            ) {
                await invoke("check_player_launch_ready", { gameRoot: selectedRoot });
                if (
                    $isPathValid &&
                    $gameExePath === selectedExecutable &&
                    $selectedInstallation?.target.id === selectedId &&
                    $selectedInstallation.root === selectedRoot
                )
                    await launchGame();
            }
        } catch (error) {
            await dialog.message(`The game could not be prepared or started:\n${error}`, {
                title: "Start failed",
                kind: "error"
            });
        } finally {
            processing.set(false);
            processName.set("");
            processProgress.set(0);
        }
    }

    async function launchGame() {
        await invoke("launch_game_through_steam");
    }

    async function refreshLoaderStatus(showProgress = true) {
        if (showProgress && ($processing || !$isPathValid)) return;
        const requestId = ++loaderStatusRequestId;
        const expectedExePath = $gameExePath;
        lastCheckedLoaderExePath = expectedExePath;

        if (showProgress) {
            loaderProgressRequestId = requestId;
            processing.set(true);
            processName.set("Checking Modstoke Loader files...");
            processProgress.set(0);
        }

        try {
            const report = await verifyInstalledLoader();
            if (!isCurrentLoaderStatusRequest(requestId, expectedExePath)) {
                return;
            }

            loaderReport = report;
            updateLoaderStatus(report);
        } catch (error) {
            if (!isCurrentLoaderStatusRequest(requestId, expectedExePath)) {
                return;
            }

            loaderStatus = `Loader update manifest unavailable: ${error}`;
            loaderStatusClass = "manual";
        } finally {
            if (showProgress && loaderProgressRequestId === requestId) {
                processing.set(false);
                processName.set("");
                processProgress.set(0);
            }
        }
    }

    function isCurrentLoaderStatusRequest(requestId: number, expectedExePath: string) {
        return !destroyed && requestId === loaderStatusRequestId && expectedExePath === $gameExePath;
    }

    async function repairLoader() {
        if ($processing || !$isPathValid || $selectedInstallation?.target.kind !== "player") return;
        processing.set(true);
        processName.set("Preparing Modstoke Loader repair...");
        processProgress.set(0);

        try {
            loaderReport = await ensureLatestOpenAcaiLoader();
            updateLoaderStatus(loaderReport);
            await dialog.message("Modstoke Loader files are verified and current.", {
                title: "Loader verified",
                kind: "info"
            });
        } catch (error) {
            await dialog.message(`${error}`, {
                title: "Loader repair failed",
                kind: "error"
            });
        } finally {
            processing.set(false);
            processName.set("");
            processProgress.set(0);
        }
    }

    function updateLoaderStatus(report: LoaderIntegrityReport) {
        if (!report.installedVersion) {
            loaderStatus = `Latest available: ${report.manifest.version} (${report.manifest.runtime.targetFramework}, .NET ${report.manifest.runtime.dotnetRuntimeVersion})`;
            loaderStatusClass = "manual";
            return;
        }

        if (report.needsUpdate) {
            loaderStatus = `${report.verifiedFiles}/${report.totalFiles} files verified. ${report.issues.length} loader file issue${report.issues.length === 1 ? "" : "s"} detected. Latest: ${report.manifest.version}. Installed: ${report.installedVersion}.`;
            loaderStatusClass = "update";
            return;
        }

        loaderStatus = `Verified ${report.verifiedFiles}/${report.totalFiles} loader files for ${report.manifest.version} (${report.manifest.runtime.targetFramework}, .NET ${report.manifest.runtime.dotnetRuntimeVersion})`;
        loaderStatusClass = "install";
    }

    function loaderDetail(report: LoaderIntegrityReport | null): string | null {
        if (!report) {
            return null;
        }

        if (report.issues.length > 0) {
            return `${report.issues[0].path} - ${report.issues[0].reason}`;
        }

        const source =
            report.latestManifestSource === "cache" ? "cached release manifest" : "modstoke.com release manifest";
        const checkedAt = new Date(report.checkedAtUtc).toLocaleTimeString();
        return `Checked ${checkedAt} using ${source}. ${report.versionOutdated ? "Installed metadata is older, but files match the current manifest." : "No loader file drift detected."}`;
    }
</script>

<div class="main-page">
    <header class="page-heading">
        <div class="heading-copy">
            <p class="eyebrow">{view === "overview" ? "Your workspace" : "Toolkit"}</p>
            <h1>{title}</h1>
            <p class="page-description">{description}</p>
        </div>
        {#if $isPathValid && view === "overview"}
            <div class="main-actions">
                <button
                    class="folder-button"
                    disabled={$processing}
                    on:click={openFolder}
                    title="Open game folder"
                    aria-label="Open game folder"
                >
                    <LucideFolderOpen aria-hidden="true" />
                </button>
                <button class="launch-button" disabled={$processing} on:click={startGame}>
                    <LucidePlay aria-hidden="true" />
                    <span>Launch game<small>through Steam</small></span>
                </button>
            </div>
        {/if}
    </header>

    <PathSelector kind="player" />
    {#if view === "overview"}
        <div class="workspace-summary" aria-label="Saved installation summary">
            <span><strong>{playerCount}</strong> player {playerCount === 1 ? "installation" : "installations"}</span>
            <span><strong>{serverCount}</strong> dedicated {serverCount === 1 ? "server" : "servers"}</span>
            <span class="runtime-state">
                .NET 11 <strong>{$isDotnetInstalled ? "available" : "not detected"}</strong>
            </span>
        </div>
        <div class="workspace-grid">
            {#each workspaces as workspace}
                <button class="workspace-card" on:click={() => dispatch("navigate", { id: workspace.id })}>
                    <span class="card-number">{workspace.number}</span>
                    <strong>{workspace.title}</strong><span class="card-description">{workspace.description}</span>
                    <span class="card-action">{workspace.action}<LucideArrowUpRight aria-hidden="true" /></span>
                </button>
            {/each}
        </div>
    {/if}

    {#if view === "loaders" && $isPathValid}
        <div class="loader-workspace">
            <section class="loader-setup" aria-labelledby="loader-setup-heading">
                <div class="section-heading">
                    <div>
                        <h2 id="loader-setup-heading">Mod loaders</h2>
                        <p>Install and manage your modding tools.</p>
                    </div>
                </div>
                <div class="feature-list">
                    {#each features as feature}
                        <InstallFeature {feature} />
                    {/each}
                </div>
            </section>

            <section class="loader-health" aria-labelledby="loader-health-heading">
                <div class="health-heading">
                    <span class="health-icon"><LucideShieldCheck aria-hidden="true" /></span>
                    <div>
                        <h2 id="loader-health-heading">Loader verification</h2>
                        <span class="health-subtitle">Modstoke Loader</span>
                    </div>
                </div>
                <div class="health-result {loaderStatusClass}" role="status">
                    <span class="status-indicator" aria-hidden="true"></span>
                    <p>{loaderStatus}</p>
                </div>
                {#if loaderDetail(loaderReport)}
                    <p class="health-detail">{loaderDetail(loaderReport)}</p>
                {/if}
                <div class="health-actions">
                    <button class="tool-button" disabled={$processing} on:click={() => refreshLoaderStatus(true)}>
                        Check files
                    </button>
                    <button class="tool-button repair-button" disabled={$processing} on:click={repairLoader}>
                        {loaderReport?.needsUpdate ? "Update / Repair" : "Verify / Repair"}
                    </button>
                </div>
            </section>
        </div>
        {#if $selectedInstallation?.target.kind === "player" && $selectedInstallation.available && $selectedInstallation.root}
            <section class="game-console" aria-labelledby="game-console-heading">
                <h2 id="game-console-heading">Loader console</h2>
                {#key $selectedInstallation.target.id + $selectedInstallation.root}
                    <LoaderConsole
                        installation={$selectedInstallation}
                        note="Commands go to Modstoke Loader in your running game. Admin passes staff commands on to the host, which checks your permissions."
                    />
                {/key}
            </section>
        {/if}
    {/if}

    {#if view === "multiplayer"}
        <section class="workspace-tools" aria-labelledby="workspace-tools-heading">
            <div class="section-heading tools-heading">
                <div>
                    <h2 id="workspace-tools-heading">Connection & recovery</h2>
                    <p>Requirements, participation, package recovery and Admin staff.</p>
                </div>
                <span class="section-caption">Advanced setup</span>
            </div>
            <div class="tool-sections">
                <ServerRequirements
                    installation={$selectedInstallation?.target.kind === "player" ? $selectedInstallation : null}
                />
                {#if $selectedInstallation?.target.kind === "player" && $selectedInstallation.available && $selectedInstallation.root}
                    <ClientAdmission installation={$selectedInstallation} />
                {/if}
                {#if $selectedInstallation?.target.kind === "player" && $selectedInstallation.available && $selectedInstallation.root}
                    <PackRecovery installation={$selectedInstallation} />
                    <details class="admin-staff" bind:open={staffOpen}>
                        <summary>
                            <strong>Admin staff permissions</strong><span>
                                Roles and staff for games you host with Modstoke Admin
                            </span>
                        </summary>
                        {#if staffMounted}
                            <div class="content">
                                {#key $selectedInstallation.target.id + $selectedInstallation.root}<AdminPermissions
                                        installation={$selectedInstallation}
                                    />{/key}
                            </div>
                        {/if}
                    </details>
                {/if}
            </div>
        </section>
    {/if}

    {#if !$isDotnetInstalled && view === "loaders"}
        <p class="runtime-note">
            <a href="https://dotnet.microsoft.com/en-us/download/dotnet/11.0" target="_blank" rel="noreferrer">
                .NET 11
            </a> is recommended for current Modstoke Loader builds.
        </p>
    {/if}

    <footer class="workspace-footer">
        <span>Independent tools by OpenACAI. Not affiliated with Endnight Games.</span>
        <a href="https://github.com/desertofunknown/modstoke-loader" target="_blank" rel="noreferrer">
            Modstoke Loader <LucideArrowUpRight aria-hidden="true" />
        </a>
    </footer>
</div>

<style>
    .workspace-summary {
        display: flex;
        flex-wrap: wrap;
        gap: 24px;
        align-items: center;
        color: var(--text-secondary);
        font-size: 12px;
        padding: 0 2px;
    }
    .workspace-summary strong {
        color: var(--text-primary);
        font-weight: 600;
    }
    .runtime-state {
        margin-left: auto;
    }
    .workspace-grid {
        display: grid;
        grid-template-columns: repeat(3, minmax(0, 1fr));
        gap: 14px;
    }
    .workspace-card {
        position: relative;
        display: flex;
        flex-direction: column;
        gap: 9px;
        text-align: left;
        align-items: flex-start;
        padding: 20px;
        background: var(--surface-panel);
        border: 1px solid var(--border-subtle);
        min-width: 0;
        min-height: 190px;
        border-radius: 10px;
    }
    .workspace-card:hover:enabled {
        border-color: #716044;
        background: #1d2129;
    }
    .workspace-card > strong {
        font-size: 16px;
        font-weight: 600;
    }
    .card-number {
        font-size: 11px;
        color: var(--accent);
        font-family: Consolas, monospace;
    }
    .card-description {
        font-size: 12px;
        font-weight: 400;
        color: var(--text-secondary);
        line-height: 1.6;
    }
    .card-action {
        display: flex;
        align-items: center;
        gap: 8px;
        color: var(--accent);
        font-size: 11px;
        padding-top: 12px;
        margin-top: auto;
    }
    @media (max-width: 1100px) {
        .workspace-grid {
            grid-template-columns: repeat(2, minmax(0, 1fr));
        }
        .workspace-card {
            min-height: 160px;
            padding: 16px;
        }
    }

    .main-page {
        display: flex;
        flex-direction: column;
        gap: 24px;
        width: 100%;
        min-width: 0;
        color: var(--text-primary, #eef0f4);
        text-align: left;
    }

    .page-heading {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 20px;
        min-width: 0;
        padding: 3px 0 1px;
    }

    .heading-copy {
        min-width: 0;
    }
    .eyebrow {
        margin: 0 0 9px;
        color: var(--accent, #eeb66b);
        font-size: 10px;
        font-weight: 700;
        letter-spacing: 0.14em;
        line-height: 1.4;
        text-transform: uppercase;
    }

    h1 {
        margin: 0;
        color: var(--text-primary, #eef0f4);
        font-size: clamp(26px, 2.5vw, 34px);
        font-weight: 650;
        letter-spacing: -0.035em;
        line-height: 1.15;
    }

    .page-description {
        margin: 10px 0 0;
        color: var(--text-secondary, #9da6b6);
        font-size: 13px;
        line-height: 1.5;
    }

    .main-actions {
        display: flex;
        align-items: center;
        gap: 10px;
        flex-shrink: 0;
    }
    .main-actions button {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        height: 48px;
        margin: 0;
        border: 1px solid var(--border-subtle, #30353f);
        border-radius: 9px;
    }

    .folder-button {
        width: 46px;
        padding: 0;
        background: var(--surface-panel, #171a21);
        color: var(--text-secondary, #9da6b6);
    }
    .folder-button :global(svg) {
        width: 18px;
        height: 18px;
    }
    .launch-button {
        gap: 12px;
        padding: 0 20px;
        background: var(--accent, #eeb66b);
        color: #23190d;
        font-size: 14px;
        font-weight: 700;
    }
    .launch-button :global(svg) {
        width: 17px;
        height: 17px;
        fill: currentColor;
        stroke-width: 1.5;
    }
    .launch-button span {
        text-align: left;
        line-height: 1.1;
    }
    .launch-button small {
        display: block;
        margin-top: 4px;
        font-size: 10px;
        font-weight: 500;
        opacity: 0.72;
    }
    .launch-button:hover:not(:disabled) {
        background: #f5c78a;
        color: #23190d;
    }
    .folder-button:hover:not(:disabled) {
        background: var(--surface-raised, #20242c);
        color: var(--text-primary, #eef0f4);
    }

    .loader-workspace {
        display: grid;
        grid-template-columns: minmax(0, 1.1fr) minmax(0, 1fr);
        align-items: stretch;
        gap: 20px;
    }
    .loader-setup {
        min-width: 0;
    }
    .section-heading {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 16px;
        margin-bottom: 14px;
    }
    h2 {
        margin: 0;
        color: var(--text-primary, #eef0f4);
        font-size: 15px;
        font-weight: 650;
        line-height: 1.4;
        letter-spacing: -0.01em;
    }
    .section-heading p {
        margin: 4px 0 0;
        color: var(--text-secondary, #9da6b6);
        font-size: 12px;
        line-height: 1.5;
    }
    .feature-list {
        display: flex;
        flex-direction: column;
        gap: 10px;
        min-width: 0;
    }
    .game-console {
        display: flex;
        flex-direction: column;
        gap: 12px;
        min-width: 0;
        padding: 20px;
        background: var(--surface-panel, #171a21);
        border: 1px solid var(--border-subtle, #30353f);
        border-radius: 10px;
    }
    .game-console h2 {
        margin: 0;
        font-size: 15px;
    }
    .loader-health {
        display: flex;
        flex-direction: column;
        gap: 14px;
        min-width: 0;
        padding: 20px;
        background: var(--surface-panel, #171a21);
        border: 1px solid var(--border-subtle, #30353f);
        border-radius: 10px;
    }
    .health-heading {
        display: flex;
        align-items: center;
        gap: 11px;
    }
    .health-icon {
        display: grid;
        place-items: center;
        width: 36px;
        height: 36px;
        flex-shrink: 0;
        border: 1px solid var(--border-subtle, #30353f);
        background: var(--surface-raised, #20242c);
        border-radius: 9px;
        color: var(--text-secondary, #9da6b6);
    }
    .health-icon :global(svg) {
        width: 19px;
        height: 19px;
    }
    .health-subtitle {
        display: block;
        margin-top: 3px;
        color: var(--text-secondary, #9da6b6);
        font-size: 11px;
        line-height: 1.4;
    }
    .health-result {
        display: flex;
        align-items: flex-start;
        gap: 9px;
        color: #bac3d2;
    }
    .health-result p {
        margin: 0;
        font-size: 12px;
        line-height: 1.65;
        overflow-wrap: anywhere;
    }
    .status-indicator {
        width: 6px;
        height: 6px;
        flex-shrink: 0;
        margin-top: 7px;
        border-radius: 50%;
        background: currentColor;
    }
    .health-result.install {
        color: #9ac7ae;
    }
    .health-result.update {
        color: var(--accent, #eeb66b);
    }
    .health-detail {
        margin: -3px 0 0 15px;
        color: var(--text-secondary, #9da6b6);
        font-size: 11px;
        line-height: 1.65;
        overflow-wrap: anywhere;
    }
    .health-actions {
        display: flex;
        gap: 8px;
        flex-wrap: wrap;
        margin-top: auto;
        padding-top: 2px;
    }
    .tool-button {
        flex: 1 1 auto;
        min-height: 35px;
        margin: 0;
        padding: 8px 12px;
        border: 1px solid var(--border-subtle, #30353f);
        border-radius: 7px;
        color: var(--text-primary, #eef0f4);
        background: var(--surface-raised, #20242c);
        font-size: 12px;
        font-weight: 600;
    }
    .tool-button:hover:not(:disabled) {
        border-color: #515967;
        background: #282e38;
    }
    .repair-button {
        color: var(--accent, #eeb66b);
    }

    .workspace-tools {
        min-width: 0;
    }
    .tools-heading {
        margin-bottom: 12px;
    }
    .section-caption {
        color: var(--text-secondary, #9da6b6);
        font-size: 10px;
        letter-spacing: 0.06em;
        text-transform: uppercase;
        white-space: nowrap;
    }
    .tool-sections {
        display: flex;
        flex-direction: column;
        gap: 8px;
    }
    .workspace-tools :global(.requirements),
    .workspace-tools :global(.client-admission),
    .workspace-tools :global(.pack-recovery),
    .workspace-tools :global(.admin-staff),
    .workspace-tools :global(.server-installation) {
        width: 100%;
        max-width: none;
        min-width: 0;
        margin: 0;
        border: 1px solid var(--border-subtle, #30353f);
        border-radius: 9px;
        color: var(--text-primary, #eef0f4);
        background: var(--surface-panel, #171a21);
        box-sizing: border-box;
    }
    .workspace-tools :global(.server-installation) {
        padding: 18px;
        margin-bottom: 12px;
    }
    .workspace-tools :global(.requirements > summary),
    .workspace-tools :global(.client-admission > summary),
    .workspace-tools :global(.pack-recovery > summary),
    .workspace-tools :global(.admin-staff > summary) {
        padding: 14px 17px;
        color: var(--text-primary, #eef0f4);
        font-size: 12px;
        line-height: 1.5;
    }
    .workspace-tools :global(summary::marker) {
        color: #778394;
    }
    .workspace-tools :global(summary strong) {
        font-weight: 600;
    }
    .workspace-tools :global(summary span) {
        color: var(--text-secondary, #9da6b6);
        font-size: 11px;
    }
    .workspace-tools :global(summary:hover) {
        background: var(--surface-raised, #20242c);
        border-radius: 8px;
    }
    .workspace-tools :global(.content),
    .workspace-tools :global(.recovery-content) {
        padding: 0 18px 18px;
    }
    .workspace-tools :global(.note),
    .workspace-tools :global(.installation) {
        color: var(--text-secondary, #9da6b6);
    }
    .workspace-tools :global(.heading-row),
    .workspace-tools :global(.installation-row),
    .workspace-tools :global(.profile-state) {
        border-color: var(--border-subtle, #30353f);
    }
    .workspace-tools :global(button) {
        border-radius: 7px;
    }
    .workspace-tools :global(input:not([type="checkbox"])),
    .workspace-tools :global(textarea) {
        border-color: #3c4350;
        border-radius: 7px;
        color: var(--text-primary, #eef0f4);
        background: var(--surface-base, #101217);
    }

    .runtime-note {
        margin: -5px 0 0;
        color: var(--text-secondary, #9da6b6);
        font-size: 12px;
        line-height: 1.5;
    }
    .runtime-note a {
        color: var(--accent, #eeb66b);
    }
    .workspace-footer {
        display: flex;
        align-items: center;
        justify-content: space-between;
        flex-wrap: wrap;
        gap: 12px;
        padding-top: 17px;
        border-top: 1px solid var(--border-subtle, #30353f);
        color: #7d8797;
        font-size: 10px;
        line-height: 1.5;
    }
    .workspace-footer a {
        display: inline-flex;
        align-items: center;
        gap: 4px;
        color: var(--text-secondary, #9da6b6);
        white-space: nowrap;
    }
    .workspace-footer a :global(svg) {
        width: 13px;
        height: 13px;
    }
    .workspace-footer a:hover {
        color: var(--accent, #eeb66b);
    }
    button:disabled {
        opacity: 0.45;
    }
    button:focus-visible,
    a:focus-visible {
        outline: 2px solid var(--accent, #eeb66b);
        outline-offset: 3px;
    }

    @media (max-width: 1100px) {
        .main-page {
            gap: 22px;
        }
        .loader-workspace {
            gap: 16px;
        }
        .loader-health {
            padding: 17px;
        }
        .launch-button {
            padding: 0 16px;
        }
    }

    @media (max-width: 820px) {
        .page-heading {
            align-items: flex-start;
            flex-wrap: wrap;
        }
        .loader-workspace {
            grid-template-columns: minmax(0, 1fr);
        }
        .health-actions {
            justify-content: flex-start;
        }
        .tool-button {
            flex: 0 1 auto;
        }
        .section-caption {
            display: none;
        }
    }
</style>
