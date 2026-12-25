<script lang="ts">
    import { flip } from "svelte/animate";
    import { invoke } from "@tauri-apps/api/core";
    import * as dialog from "../dialog";
    import LucideFolderOpen from "~icons/lucide/folder-open";
    import LucideGrip from "~icons/lucide/grip-vertical";
    import LucidePlus from "~icons/lucide/plus";
    import LucideSliders from "~icons/lucide/sliders-horizontal";
    import LucideTrash from "~icons/lucide/trash-2";
    import GamePage from "../game/GamePage.svelte";
    import ModSwitch from "../game/ModSwitch.svelte";
    import { runOperation } from "../operation";
    import { openFolder } from "../utils";
    import { pages, type Game } from "../games";
    import type { Gps5, Gps5Mod } from "./gps5";
    import Gps5Settings from "./Gps5Settings.svelte";

    export let game: Game;
    export let gps5: Gps5;
    /** There is no loader for this edition yet. */
    export let lacking: boolean;
    export let locked: boolean;
    /** The mod whose settings are open. */
    export let open: string | null;
    export let onChanged: () => Promise<void>;

    let mods: Gps5Mod[] = [];
    let moving: string | null = null;
    let rows: HTMLUListElement;

    $: if (!moving) mods = gps5.mods;

    async function change(title: string, progress: string, command: string, args: Record<string, unknown>) {
        const worked = await runOperation(title, progress, () => invoke(command, { game: game.id, ...args }));
        await onChanged();
        return worked;
    }

    function saveOrder(next: Gps5Mod[]) {
        const order = next.map(({ folder, enabled }) => ({ folder, enabled }));
        return change("Change mods", "Changing mods...", "set_gps5_mods", { order });
    }

    const toggle = (mod: Gps5Mod, enabled: boolean) =>
        saveOrder(mods.map(other => (other === mod ? { ...mod, enabled } : other)));

    function moveTo(folder: string, target: number) {
        const from = mods.findIndex(mod => mod.folder === folder);
        const to = Math.max(0, Math.min(mods.length - 1, target));
        if (from === to) return false;
        const next = [...mods];
        next.splice(to, 0, ...next.splice(from, 1));
        mods = next;
        return true;
    }

    // The list follows the pointer while a mod is held by its grip, and the order is saved when it's let go.
    function grab(event: PointerEvent, folder: string) {
        if (locked || event.button !== 0) return;
        const grip = event.currentTarget as HTMLElement;
        const before = mods;
        grip.setPointerCapture(event.pointerId);
        moving = folder;
        const drag = (move: PointerEvent) => {
            const boxes = [...rows.children].map(row => row.getBoundingClientRect());
            const over = boxes.findIndex(box => move.clientY >= box.top && move.clientY <= box.bottom);
            if (over < 0) return;
            // Past the middle of the other row, so rows of different heights don't swap back and forth.
            const from = mods.findIndex(mod => mod.folder === folder);
            const middle = (boxes[over].top + boxes[over].bottom) / 2;
            if ((over > from && move.clientY > middle) || (over < from && move.clientY < middle)) moveTo(folder, over);
        };
        const drop = async () => {
            grip.removeEventListener("pointermove", drag);
            grip.removeEventListener("pointerup", drop);
            grip.removeEventListener("pointercancel", drop);
            if (mods !== before) await saveOrder(mods);
            moving = null;
        };
        grip.addEventListener("pointermove", drag);
        grip.addEventListener("pointerup", drop);
        grip.addEventListener("pointercancel", drop);
    }

    async function onGripKey(event: KeyboardEvent, folder: string) {
        const step = event.key === "ArrowUp" ? -1 : event.key === "ArrowDown" ? 1 : 0;
        if (!step || locked) return;
        event.preventDefault();
        const grip = event.currentTarget as HTMLElement;
        moving = folder;
        if (moveTo(folder, mods.findIndex(mod => mod.folder === folder) + step)) await saveOrder(mods);
        moving = null;
        grip.focus();
    }

    async function install() {
        const archive = await dialog.open({
            title: "Install a mod",
            filters: [{ name: "Mod or loader package", extensions: ["zip"] }]
        });
        if (typeof archive !== "string") return;
        let installed: string[] = [];
        const worked = await runOperation("Install a mod", "Installing...", async () => {
            installed = await invoke<string[]>("install_gps5_package", { game: game.id, archive });
        });
        await onChanged();
        if (worked) await dialog.message(`Installed: ${installed.join(", ")}.`, { title: "Install a mod" });
    }

    async function remove(mod: Gps5Mod) {
        const question = `${mod.name} goes to the Recycle Bin. Its settings stay for when you install it again.`;
        if (!(await dialog.ask(question, { title: "Remove mod", okLabel: "Remove", cancelLabel: "Cancel" }))) return;
        await change("Remove mod", `Removing ${mod.name}...`, "remove_gps5_mod", { folder: mod.folder });
    }

    const details = (mod: Gps5Mod) =>
        [
            mod.version,
            mod.author && `by ${mod.author}`,
            mod.parts.join(", "),
            mod.needs.length && `needs ${mod.needs.join(", ")}`
        ]
            .filter(Boolean)
            .join(" · ");
</script>

<GamePage
    title="Mods"
    description={gps5.running
        ? "The game is running. Close it to change mods."
        : "Mods load from top to bottom. Where two change the same thing, the lower one wins."}
>
    <svelte:fragment slot="actions">
        <button on:click={() => openFolder(gps5.modsFolder)} disabled={!gps5.loader}>
            <LucideFolderOpen aria-hidden="true" /> Open folder
        </button>
        <button class="primary" disabled={locked} on:click={install}>
            <LucidePlus aria-hidden="true" /> Install from file
        </button>
    </svelte:fragment>

    <ul class="mods" bind:this={rows}>
        {#each mods as mod, index (mod.folder)}
            <li class:off={!mod.enabled} class:held={moving === mod.folder} animate:flip={{ duration: 180 }}>
                <div class="row">
                    <button
                        class="grip"
                        aria-label="Move {mod.name}, now {index + 1} of {mods.length}. Use the arrow keys."
                        title="Drag to change the order"
                        disabled={locked}
                        on:pointerdown={event => grab(event, mod.folder)}
                        on:keydown={event => onGripKey(event, mod.folder)}
                    >
                        <LucideGrip aria-hidden="true" />
                    </button>
                    <ModSwitch
                        on={mod.enabled}
                        label={mod.name}
                        disabled={locked}
                        onChange={enabled => toggle(mod, enabled)}
                    />
                    <div class="about">
                        <strong>{mod.name}</strong>
                        <small>{details(mod)}</small>
                        {#if mod.description}<p>{mod.description}</p>{/if}
                        {#if mod.problem}<p class="problem">{mod.problem}</p>{/if}
                        {#if mod.enabled && mod.replaces.length}
                            <p
                                class="note"
                                title={mod.replaces.map(([file, other]) => `${file} (${other})`).join("\n")}
                            >
                                Replaces {mod.replaces.length}
                                {mod.replaces.length === 1 ? "file" : "files"} of {[
                                    ...new Set(mod.replaces.map(([, other]) => other))
                                ].join(", ")}
                            </p>
                        {/if}
                    </div>
                    {#if mod.hasSettings}
                        <button
                            class="icon"
                            class:open={open === mod.id}
                            aria-expanded={open === mod.id}
                            aria-label="Settings of {mod.name}"
                            title="Settings"
                            on:click={() => (open = open === mod.id ? null : mod.id)}
                        >
                            <LucideSliders aria-hidden="true" />
                        </button>
                    {/if}
                    <button
                        class="icon"
                        aria-label="Remove {mod.name}"
                        title="Remove"
                        disabled={locked}
                        on:click={() => remove(mod)}
                    >
                        <LucideTrash aria-hidden="true" />
                    </button>
                </div>
                {#if open === mod.id}<Gps5Settings game={game.id} id={mod.id} {locked} />{/if}
            </li>
        {:else}
            <li class="none">
                {#if lacking}
                    <p>Mods need {game.loader}, and there's none for this edition yet.</p>
                {:else}
                    <p>No mods yet. Get one from the store, or install one from its zip file.</p>
                    <button on:click={() => ($pages.gps5 = "store")}>Open the store</button>
                {/if}
            </li>
        {/each}
    </ul>
</GamePage>

<style>
    .mods {
        display: flex;
        flex-direction: column;
        gap: 8px;
        margin: 0;
        padding: 0;
        list-style: none;
    }
    li {
        padding: 13px 16px 13px 8px;
        border: 1px solid var(--border-subtle);
        border-radius: 11px;
        background: var(--surface-panel);
    }
    li > :global(.settings) {
        margin-left: 30px;
    }
    .none {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
        padding-left: 16px;
    }
    li.held {
        position: relative;
        z-index: 1;
        border-color: var(--accent);
        background: var(--surface-raised);
        box-shadow: 0 16px 34px -16px #000;
    }
    .row {
        display: flex;
        align-items: center;
        gap: 14px;
    }
    .grip,
    .icon {
        display: grid;
        flex-shrink: 0;
        place-items: center;
        width: 34px;
        min-height: 34px;
        padding: 0;
        border-color: transparent;
        background: transparent;
        box-shadow: none;
        color: var(--text-secondary);
        font-size: 16px;
    }
    .grip {
        width: 22px;
        margin-right: -6px;
        cursor: grab;
        touch-action: none;
        color: #667080;
    }
    .held .grip {
        cursor: grabbing;
    }
    .icon + .icon {
        margin-left: -10px;
    }
    .icon.open {
        background: var(--accent-soft);
        color: var(--accent);
    }
    .about {
        flex: 1 1 auto;
        min-width: 0;
    }
    strong,
    small {
        display: block;
        overflow-wrap: anywhere;
    }
    strong {
        font-size: 14px;
        font-weight: 600;
    }
    small {
        margin-top: 3px;
        color: var(--text-secondary);
        font-size: 12px;
    }
    .off strong {
        color: var(--text-secondary);
    }
    .about p {
        margin-top: 5px;
    }
    .about .problem {
        color: #f0b47c;
    }
    .about .note {
        color: #a9b8cc;
        font-size: 12px;
    }
</style>
