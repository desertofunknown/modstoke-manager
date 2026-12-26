<script lang="ts">
    import { isDotnetInstalled, processName, processProgress, processing } from "./lib/store";
    import Gps5Workspace from "./pages/Gps5Workspace.svelte";
    import Library from "./pages/Library.svelte";
    import RoundsWorkspace from "./pages/RoundsWorkspace.svelte";
    import SettingsPage from "./pages/Settings.svelte";
    import SonsWorkspace from "./pages/SonsWorkspace.svelte";
    import GameRail from "./lib/game/GameRail.svelte";
    import AskDialog from "./lib/AskDialog.svelte";
    import ManagerUpdate from "./lib/ManagerUpdate.svelte";
    import ModUpdates from "./lib/ModUpdates.svelte";
    import OperationStatus from "./lib/OperationStatus.svelte";
    import { questions } from "./lib/dialog";
    import { artwork, findGame, games, place, watchGames } from "./lib/games";
    import { receiveCommunityLinks } from "./lib/server/serverDirectory";
    import LucideMinus from "~icons/lucide/minus";
    import LucideSquare from "~icons/lucide/square";
    import LucideCopy from "~icons/lucide/copy";
    import LucideX from "~icons/lucide/x";
    import { initializeInstallationProfiles } from "./lib/installationProfiles";
    import { gameSkin, resolveSkin, skinChoice } from "./lib/skins";
    import { onMount } from "svelte";
    import { invoke } from "@tauri-apps/api/core";
    import { getCurrentWindow } from "@tauri-apps/api/window";
    import { watchUpdates } from "./lib/updates";
    import { openWebLink } from "./lib/utils";

    let requestedServerId: string | null = null;
    let requestRevision = 0;
    let isWindowMaximized = false;
    let sonsOpened = false;

    $: if ($place === "sons") sonsOpened = true;
    $: game = findGame($place);
    $: skin = resolveSkin($skinChoice, $gameSkin.status, game?.id);
    $: backdrop = game && skin === "art" ? artwork($games[game.id], "hero.jpg") : null;

    function skipToContent() {
        const pages = [...document.querySelectorAll<HTMLElement>(".workspace .container")];
        pages.find(page => page.checkVisibility())?.focus();
    }

    async function minimizeWindow() {
        try {
            await getCurrentWindow().minimize();
        } catch (error) {
            console.error("Failed to minimize window", error);
        }
    }

    async function toggleMaximizeWindow() {
        try {
            await getCurrentWindow().toggleMaximize();
            await refreshMaximizedState();
        } catch (error) {
            console.error("Failed to toggle maximize", error);
        }
    }

    async function closeWindow() {
        try {
            await getCurrentWindow().close();
        } catch (error) {
            console.error("Failed to close window", error);
        }
    }

    async function refreshMaximizedState() {
        try {
            isWindowMaximized = await getCurrentWindow().isMaximized();
        } catch {
            isWindowMaximized = false;
        }
    }

    async function startWindowDrag(event: MouseEvent) {
        if (event.button !== 0) {
            return;
        }

        if ((event.target as HTMLElement | null)?.closest("button")) {
            return;
        }

        try {
            await getCurrentWindow().startDragging();
        } catch (error) {
            console.error("Failed to start window drag", error);
        }
    }

    onMount(() => {
        let destroyed = false;
        let stopCommunityLinks: (() => void) | undefined;
        void receiveCommunityLinks(id => {
            if (destroyed) return;
            requestedServerId = id;
            requestRevision++;
            place.set("sons");
        })
            .then(stop => {
                if (destroyed) stop();
                else stopCommunityLinks = stop;
            })
            .catch(error => console.error("Could not receive community join links", error));
        const onResize = () => {
            void refreshMaximizedState();
        };
        const onContextMenu = (event: MouseEvent) => {
            const target = event.target;
            if (!(target instanceof HTMLElement) || !target.closest('input, textarea, [contenteditable="true"]')) {
                event.preventDefault();
            }
        };
        // The shell plugin already opens target=_blank links in the browser and marks the click handled.
        // Any other web link would navigate the Manager's own window, so it goes to the browser too.
        const onLinkClick = (event: MouseEvent) => {
            if (event.defaultPrevented) return;
            const link = event.target instanceof Element ? event.target.closest("a[href]") : null;
            if (!(link instanceof HTMLAnchorElement) || !/^https?:$/.test(link.protocol)) return;
            event.preventDefault();
            openWebLink(link.href);
        };
        window.addEventListener("resize", onResize);
        document.addEventListener("contextmenu", onContextMenu);
        document.addEventListener("click", onLinkClick);

        // The window is sized in Rust before it appears. Nothing here blocks the workspace: the
        // installation selector shows its own loading state.
        async function initialize() {
            void refreshMaximizedState();
            await Promise.all([
                initializeInstallationProfiles(),
                invoke<boolean>("is_dotnet11_installed").then(
                    installed => isDotnetInstalled.set(installed),
                    error => console.error("Failed to check for .NET 11", error)
                )
            ]);
        }

        void initialize();
        const stopWatching = watchGames();
        const stopUpdates = watchUpdates();
        return () => {
            destroyed = true;
            stopWatching();
            stopUpdates();
            stopCommunityLinks?.();
            window.removeEventListener("resize", onResize);
            document.removeEventListener("contextmenu", onContextMenu);
            document.removeEventListener("click", onLinkClick);
        };
    });
</script>

<main
    class:maximized={isWindowMaximized}
    data-skin={skin}
    style:--accent={skin === "modstoke" ? null : game?.accent}
    style:--game-backdrop={backdrop ? `url("${backdrop}")` : null}
>
    <div class="app-frame">
        <div
            class="titlebar"
            class:operation-active={$processing}
            data-tauri-drag-region
            role="presentation"
            on:mousedown={startWindowDrag}
        >
            <div class="window-brand" data-tauri-drag-region>
                <span class="window-wordmark" data-tauri-drag-region>
                    <span class="window-title" data-tauri-drag-region>Modstoke Manager</span>
                    <span class="window-credit" data-tauri-drag-region>by OpenACAI</span>
                </span>
            </div>
            <div class="window-controls">
                <ModUpdates />
                <ManagerUpdate />
                <button
                    class="window-button"
                    aria-label="Minimize"
                    title="Minimize"
                    on:click={event => {
                        event.stopPropagation();
                        minimizeWindow();
                    }}
                >
                    <LucideMinus aria-hidden="true" />
                </button>
                <button
                    class="window-button"
                    aria-label={isWindowMaximized ? "Restore window" : "Maximize"}
                    title={isWindowMaximized ? "Restore window" : "Maximize"}
                    on:click={event => {
                        event.stopPropagation();
                        toggleMaximizeWindow();
                    }}
                >
                    {#if isWindowMaximized}<LucideCopy aria-hidden="true" />{:else}<LucideSquare
                            aria-hidden="true"
                        />{/if}
                </button>
                <button
                    class="window-button close"
                    aria-label="Close"
                    title="Close"
                    on:click={event => {
                        event.stopPropagation();
                        closeWindow();
                    }}
                >
                    <LucideX aria-hidden="true" />
                </button>
            </div>
        </div>

        <div class="workspace" inert={$processing || $questions.length > 0} aria-busy={$processing}>
            <button class="skip-content" on:click={skipToContent}>Skip to content</button>
            <GameRail />
            {#if sonsOpened}
                <SonsWorkspace active={$place === "sons"} {requestedServerId} {requestRevision} />
            {/if}
            {#if $place === "rounds"}
                <RoundsWorkspace />
            {:else if game?.edition}
                {#key game}<Gps5Workspace {game} />{/key}
            {:else if $place === "library"}
                <div class="page-workspace"><div class="container" tabindex="-1"><Library /></div></div>
            {:else if $place === "settings"}
                <div class="page-workspace"><div class="container" tabindex="-1"><SettingsPage /></div></div>
            {/if}
        </div>
        {#if $processing}
            <OperationStatus name={$processName} progress={$processProgress} />
        {/if}
        {#each $questions.slice(0, 1) as question (question)}
            <AskDialog {question} />
        {/each}
    </div>
</main>

<style>
    .app-frame {
        box-sizing: border-box;
        display: flex;
        flex-direction: column;
        height: 100%;
        min-height: 0;
        overflow: hidden;
        padding: var(--frame-padding);
    }

    .titlebar {
        align-items: center;
        background: var(--titlebar-surface);
        border-bottom: 1px solid var(--border-subtle);
        display: flex;
        flex: 0 0 38px;
        justify-content: space-between;
        min-width: 0;
        padding-left: 14px;
        position: relative;
        user-select: none;
        z-index: 0;
    }

    .titlebar.operation-active {
        z-index: 101;
    }
    .window-brand,
    .window-wordmark,
    .window-controls {
        display: flex;
        align-items: center;
    }
    .window-brand {
        gap: 8px;
        pointer-events: none;
    }
    .window-wordmark {
        gap: 12px;
    }
    .window-title {
        color: #b6bdc9;
        font-size: 12px;
        font-weight: 600;
    }
    .window-credit {
        color: #737d8e;
        font-size: 11px;
    }
    .window-button {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        width: 46px;
        height: 38px;
        min-height: 0;
        border: 0;
        border-radius: 0;
        box-shadow: none;
        background: transparent;
        padding: 0;
        margin: 0;
        color: #a9b1bf;
        font-size: 14px;
    }
    .window-button.close:enabled:hover {
        background: #ae353f;
        color: white;
    }

    .workspace {
        display: flex;
        flex: 1 1 auto;
        min-height: 0;
        min-width: 0;
        position: relative;
        isolation: isolate;
    }

    .skip-content {
        position: absolute;
        top: 6px;
        left: 80px;
        z-index: 2;
        transform: translateY(-200vh);
    }
    .skip-content:focus-visible {
        transform: none;
    }
</style>
