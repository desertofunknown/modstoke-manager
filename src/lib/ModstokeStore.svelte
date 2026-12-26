<script lang="ts">
    import { createEventDispatcher, onDestroy } from "svelte";
    import { get } from "svelte/store";
    import { Channel, invoke } from "@tauri-apps/api/core";
    import * as dialog from "./dialog";
    import LucidePackage from "~icons/lucide/package";
    import { processing, processName, processProgress, storeChannel } from "./store";
    import type { InspectedInstallation } from "./installationProfiles";
    import { checkSons, updates } from "./updates";

    // What check_store and install_store report.
    type PackageCheck = {
        id: string;
        name: string;
        version: string;
        installed: string | null;
        status: Status;
        reason: string | null;
        disabled: boolean;
        requires: string[];
        files: number;
        size: number;
        download: number;
        removes: number;
        replaces: string[];
        backupBytes: number;
    };
    type Status = "new" | "update" | "rebuilt" | "current" | "unmanaged" | "blocked";
    type StoreCheck = {
        channel: string;
        published: string;
        notes: string;
        indexSha256: string;
        loader: PackageCheck;
        mods: PackageCheck[];
        kept: { id: string; name: string; version: string | null }[];
        notices: string[];
        downloadBytes: number;
        totalBytes: number;
    };
    type StoreInstall = {
        loader: string | null;
        mods: string[];
        enabled: string[];
        replaced: string[];
        backup: string | null;
        skipped: string[];
        check: StoreCheck;
    };
    type StoreProgress = { phase: string; done: number; total: number; item: string | null };

    export let installation: InspectedInstallation;
    const dispatch = createEventDispatcher<{ installed: void }>();
    const CHANNELS = ["stable", "test"];

    $: channel = $storeChannel;
    let check: StoreCheck | null = null;
    let replaceUnmanaged = false;
    let error = "";
    let loading = false;
    let generation = 0;
    let destroyed = false;
    onDestroy(() => {
        destroyed = true;
        generation++;
    });

    // A different installation or channel needs a new check.
    $: key = `${installation.target.id}|${installation.root}|${channel}`;
    $: forget(key);

    function forget(_key: string) {
        generation++;
        check = null;
        replaceUnmanaged = false;
        error = "";
        loading = false;
        // The title bar has just sent the player here for them.
        if (get(updates).some(found => found.game.id === "sons")) void runCheck();
    }

    function pick(event: Event) {
        storeChannel.set((event.currentTarget as HTMLSelectElement).value);
    }

    async function runCheck() {
        const request = ++generation;
        loading = true;
        error = "";
        try {
            const next = await invoke<StoreCheck>("check_store", { gameRoot: installation.root, channel });
            if (destroyed || request !== generation) return;
            check = next;
        } catch (reason) {
            if (destroyed || request !== generation) return;
            check = null;
            error = String(reason);
        } finally {
            if (!destroyed && request === generation) loading = false;
        }
    }

    // What an install of everything, or of one mod and what it requires, would touch.
    function involved(only: string | null) {
        if (!check) return [];
        if (only === null) return [check.loader, ...check.mods];
        const byId = new Map(check.mods.map(item => [item.id.toLowerCase(), item]));
        const reached = new Set<string>();
        const next = [only.toLowerCase()];
        while (next.length) {
            const id = next.pop() as string;
            if (reached.has(id)) continue;
            reached.add(id);
            next.push(...(byId.get(id)?.requires ?? []).map(required => required.toLowerCase()));
        }
        return check.mods.filter(item => reached.has(item.id.toLowerCase()));
    }

    // Asks about disabled mods and copies to replace before anything changes. Null when the player cancels.
    async function choose(only: string | null) {
        const touched = involved(only);
        const replacing = replaceUnmanaged ? touched.filter(item => item.status === "unmanaged") : [];
        const disabled = touched.filter(
            item => item.disabled && (item.status !== "unmanaged" || replacing.includes(item))
        );
        let enableDisabled = false;
        if (disabled.length) {
            const names = disabled.map(item => item.name).join(", ");
            enableDisabled = await dialog.ask(
                `${names} ${disabled.length === 1 ? "is" : "are"} disabled. Enable ${disabled.length === 1 ? "it" : "them"} as part of this install?\n\nIf not, ${disabled.length === 1 ? "it stays" : "they stay"} as ${disabled.length === 1 ? "it is" : "they are"}, along with anything that requires ${disabled.length === 1 ? "it" : "them"}.`,
                { title: "Disabled mods", kind: "info", okLabel: "Enable", cancelLabel: "Leave disabled" }
            );
        }
        if (replacing.length) {
            const lines = replacing.flatMap(item => [`${item.name}:`, ...item.replaces.map(path => `  ${path}`)]);
            const bytes = replacing.reduce((sum, item) => sum + item.backupBytes, 0);
            const sure = await dialog.ask(
                `These copies were installed without the Manager. They are backed up (${size(bytes)}) to a dated folder in the Manager's data, then replaced by the store's copies. Settings, saved data, .cfg and .ini files carry over.\n\n${lines.join("\n")}`,
                {
                    title: "Replace copies installed without the Manager",
                    kind: "warning",
                    okLabel: "Back up and replace",
                    cancelLabel: "Cancel"
                }
            );
            if (!sure) return null;
        }
        return { replaceUnmanaged: replacing.length > 0, enableDisabled };
    }

    async function install(only: string | null) {
        if ($processing || !check) return;
        const choices = await choose(only);
        if (!choices || $processing || !check) return;
        const request = generation;
        processing.set(true);
        processName.set("Reading the Modstoke store...");
        processProgress.set(0);
        const onProgress = new Channel<StoreProgress>();
        onProgress.onmessage = ({ phase, done, total, item }) => {
            processName.set(progressText(phase, item));
            processProgress.set(total > 0 ? Math.min(100, (done / total) * 100) : 0);
        };
        let result: StoreInstall | null = null;
        let failure = "";
        try {
            result = await invoke<StoreInstall>("install_store", {
                gameRoot: installation.root,
                channel,
                indexSha256: check.indexSha256,
                only,
                ...choices,
                onProgress
            });
        } catch (reason) {
            failure = String(reason);
        } finally {
            processing.set(false);
            processName.set("");
            processProgress.set(0);
        }
        if (!destroyed && request === generation) {
            if (result) check = result.check;
            else await runCheck();
        }
        dispatch("installed");
        void checkSons();
        await dialog.message(failure || summary(result), {
            title: "Modstoke store",
            kind: failure ? "error" : "info"
        });
    }

    function progressText(phase: string, item: string | null) {
        switch (phase) {
            case "download":
                return item
                    ? `Downloading from the Modstoke store (${item})...`
                    : "Downloading from the Modstoke store...";
            case "backup":
                return "Backing up copies installed without the Manager...";
            case "prepare":
                // Several mods are checked at once.
                return "Checking the downloaded files...";
            case "loader":
                return "Installing Modstoke Loader...";
            default:
                return item ? `Installing ${item}...` : "Installing mods...";
        }
    }

    function summary(result: StoreInstall | null) {
        if (!result) return "";
        const lines = [];
        if (result.loader) lines.push(`Modstoke Loader ${result.loader}`);
        lines.push(...result.mods);
        const parts = [
            lines.length ? `Installed:\n${lines.join("\n")}` : "Everything from the store is already installed."
        ];
        if (result.enabled.length) parts.push(`Enabled:\n${result.enabled.join("\n")}`);
        if (result.backup) parts.push(`The copies it replaced are backed up in:\n${result.backup}`);
        if (result.skipped.length) parts.push(`Left as they are:\n${result.skipped.join("\n")}`);
        return parts.join("\n\n");
    }

    function size(bytes: number) {
        if (bytes < 1024) return `${bytes} B`;
        const units = ["KB", "MB", "GB"];
        let value = bytes / 1024;
        let unit = 0;
        while (value >= 1024 && unit < units.length - 1) {
            value /= 1024;
            unit++;
        }
        return `${value.toFixed(value < 10 ? 1 : 0)} ${units[unit]}`;
    }

    const LABELS: Record<Status, string> = {
        new: "New",
        update: "Update",
        rebuilt: "Rebuilt",
        current: "Up to date",
        unmanaged: "Installed by hand",
        blocked: "Can't install"
    };
    const CHANGES: Status[] = ["new", "update", "rebuilt"];

    $: packages = check ? [check.loader, ...check.mods] : [];
    $: unmanaged = packages.filter(item => item.status === "unmanaged");
    $: pending = packages.filter(
        item =>
            CHANGES.includes(item.status) ||
            (item.status === "unmanaged" && replaceUnmanaged) ||
            (item.disabled && item.status === "current")
    ).length;
    $: published = check ? new Date(check.published) : null;
</script>

<section class="store" aria-labelledby="store-heading">
    <div class="heading">
        <span class="icon"><LucidePackage aria-hidden="true" /></span>
        <div class="copy">
            <h2 id="store-heading">Modstoke store</h2>
            <p>Install and update Modstoke Loader and the Modstoke mods from modstoke.com.</p>
        </div>
        <label class="channel">
            <span>Channel</span>
            <select value={channel} on:change={pick} disabled={$processing || loading}>
                {#each CHANNELS as name (name)}<option value={name}>{name}</option>{/each}
            </select>
        </label>
        <button class="secondary" disabled={$processing || loading || !installation.root} on:click={runCheck}>
            {loading ? "Checking..." : "Check"}
        </button>
    </div>

    {#if error}
        <p class="problem" role="alert">{error}</p>
    {:else if check}
        <p class="published">
            Published {published && !Number.isNaN(published.valueOf())
                ? published.toLocaleString()
                : check.published}{check.notes ? ` - ${check.notes}` : ""}
        </p>
        <ul class="packages">
            {#each packages as item (item.id)}
                <li class={item.status}>
                    <div class="name">
                        <strong>{item.name}</strong>
                        <span>
                            {#if item.installed && item.installed !== item.version}{item.installed} →
                            {/if}{item.version}
                        </span>
                    </div>
                    <span class="badge">
                        {LABELS[item.status]}{item.disabled && item.status !== "blocked" ? ", disabled" : ""}
                    </span>
                    <span class="size">
                        {#if item.status === "unmanaged"}
                            {size(item.backupBytes)} to back up
                        {:else if CHANGES.includes(item.status)}
                            {item.download ? `${size(item.download)} to download` : "Downloaded"}{item.removes
                                ? `, removes ${item.removes} old ${item.removes === 1 ? "file" : "files"}`
                                : ""}
                        {:else}
                            {size(item.size)}
                        {/if}
                    </span>
                    {#if item !== check.loader && (CHANGES.includes(item.status) || (item.status === "unmanaged" && replaceUnmanaged))}
                        <button class="link" disabled={$processing} on:click={() => install(item.id)}>
                            {item.status === "unmanaged" ? "Replace" : "Install"}
                        </button>
                    {:else if item !== check.loader && item.disabled && item.status === "current"}
                        <button class="link" disabled={$processing} on:click={() => install(item.id)}>Enable</button>
                    {/if}
                    {#if item.reason}<p class="reason">{item.reason}</p>{/if}
                </li>
            {/each}
        </ul>
        {#if check.kept.length}
            <p class="kept">
                Not in this channel, left as they are: {check.kept
                    .map(item => (item.version ? `${item.name} ${item.version}` : item.name))
                    .join(", ")}.
            </p>
        {/if}
        {#each check.notices as notice (notice)}<p class="problem">{notice}</p>{/each}
        {#if unmanaged.length}
            <label class="replace">
                <input type="checkbox" bind:checked={replaceUnmanaged} disabled={$processing} />
                <span>
                    Replace copies installed without the Manager. They are backed up first, and their settings carry
                    over.
                </span>
            </label>
        {/if}
        <div class="footer">
            <span>
                {pending
                    ? `${size(check.downloadBytes)} to download, ${size(check.totalBytes)} in this channel.`
                    : "Everything from this channel is installed."}
            </span>
            <button class="primary" disabled={$processing || loading || pending === 0} on:click={() => install(null)}>
                Install / update all
            </button>
        </div>
    {/if}
</section>

<style>
    .store {
        display: flex;
        flex-direction: column;
        gap: 12px;
        padding: 20px;
        background: var(--surface-panel, #171a21);
        border: 1px solid var(--border-subtle, #30353f);
        border-radius: 10px;
        min-width: 0;
    }
    .heading {
        display: flex;
        align-items: center;
        gap: 12px;
        min-width: 0;
    }
    .icon {
        display: grid;
        place-items: center;
        width: 34px;
        height: 34px;
        flex-shrink: 0;
        border-radius: 8px;
        background: var(--surface-raised, #20242c);
        color: var(--accent, #eeb66b);
    }
    .icon :global(svg) {
        width: 17px;
        height: 17px;
    }
    .copy {
        flex: 1 1 auto;
        min-width: 0;
    }
    h2 {
        margin: 0;
        color: var(--text-primary, #eef0f4);
        font-size: 15px;
        font-weight: 650;
    }
    p {
        margin: 0;
        color: var(--text-secondary, #9da6b6);
        font-size: 12px;
        line-height: 1.6;
        overflow-wrap: anywhere;
    }
    .channel {
        display: flex;
        align-items: center;
        gap: 6px;
        color: var(--text-secondary, #9da6b6);
        font-size: 12px;
    }
    select {
        min-height: 32px;
        padding: 4px 8px;
        border: 1px solid var(--border-subtle, #30353f);
        border-radius: 7px;
        background: var(--surface-raised, #20242c);
        color: var(--text-primary, #eef0f4);
        font-size: 12px;
    }
    .problem {
        color: var(--accent, #eeb66b);
    }
    .packages {
        margin: 0;
        padding: 0;
        list-style: none;
        display: flex;
        flex-direction: column;
        border: 1px solid var(--border-subtle, #30353f);
        border-radius: 8px;
    }
    .packages li {
        display: grid;
        grid-template-columns: minmax(0, 1fr) auto minmax(120px, auto) 56px;
        align-items: center;
        gap: 4px 12px;
        padding: 9px 12px;
        font-size: 12px;
    }
    .packages li + li {
        border-top: 1px solid var(--border-subtle, #30353f);
    }
    .name {
        display: flex;
        gap: 8px;
        align-items: baseline;
        min-width: 0;
    }
    .name strong {
        color: var(--text-primary, #eef0f4);
        font-weight: 600;
    }
    .name span,
    .size {
        color: var(--text-secondary, #9da6b6);
        font-size: 11px;
    }
    .size {
        text-align: right;
    }
    .badge {
        padding: 2px 8px;
        border-radius: 999px;
        background: var(--surface-raised, #20242c);
        color: var(--text-secondary, #9da6b6);
        font-size: 11px;
        font-weight: 600;
    }
    .new .badge,
    .update .badge,
    .rebuilt .badge {
        background: #3b2f1d;
        color: var(--accent, #eeb66b);
    }
    .current .badge {
        background: #1f3027;
        color: #9ac7ae;
    }
    .blocked .badge {
        background: #3a2424;
        color: #e09a9a;
    }
    .unmanaged .badge {
        background: #2c2a3a;
        color: #b9b2e0;
    }
    .replace {
        display: flex;
        align-items: flex-start;
        gap: 8px;
        color: var(--text-secondary, #9da6b6);
        font-size: 12px;
        line-height: 1.6;
    }
    .replace input {
        margin-top: 3px;
        accent-color: var(--accent, #eeb66b);
    }
    .reason {
        grid-column: 1 / -1;
    }
    .kept {
        color: #bac3d2;
    }
    .footer {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
        color: var(--text-secondary, #9da6b6);
        font-size: 12px;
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
    .link {
        min-height: 0;
        padding: 0;
        border: none;
        background: none;
        color: var(--accent, #eeb66b);
        justify-self: end;
    }
    button:disabled,
    select:disabled {
        opacity: 0.45;
    }
    button:focus-visible,
    select:focus-visible {
        outline: 2px solid var(--accent, #eeb66b);
        outline-offset: 3px;
    }
    @media (max-width: 820px) {
        .heading {
            flex-wrap: wrap;
        }
        .packages li {
            grid-template-columns: minmax(0, 1fr) auto;
        }
        .size {
            text-align: left;
        }
    }
</style>
