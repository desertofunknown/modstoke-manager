<script lang="ts">
    import { invoke } from "@tauri-apps/api/core";
    import LucideUndo from "~icons/lucide/undo-2";
    import { errorMessage } from "../format";
    import ModSwitch from "../game/ModSwitch.svelte";
    import type { GameId } from "../games";
    import type { Gps5Setting } from "./gps5";

    export let game: GameId;
    export let id: string;
    export let locked: boolean;

    let settings: Gps5Setting[] | null = null;
    let problem = "";

    $: void load(id);

    async function load(mod: string) {
        try {
            const found = await invoke<Gps5Setting[]>("read_gps5_settings", { game, id: mod });
            if (mod === id) settings = found;
        } catch (error) {
            problem = errorMessage(error);
        }
    }

    async function save(setting: Gps5Setting, value: string) {
        if (value === setting.value) return;
        problem = "";
        try {
            await invoke("set_gps5_setting", { game, id, key: setting.key, value });
        } catch (error) {
            problem = errorMessage(error);
        }
        await load(id);
    }

    const label = (key: string) => key[0].toUpperCase() + key.slice(1).replace(/_/g, " ");
    const isDefault = (setting: Gps5Setting) =>
        setting.default === null || setting.default.toLowerCase() === setting.value.toLowerCase();
</script>

<div class="settings">
    {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
    {#each settings ?? [] as setting (setting.key)}
        <div class="setting">
            <div class="about">
                <label for="{id}-{setting.key}">{label(setting.key)}</label>
                {#if setting.about}<p>{setting.about}</p>{/if}
            </div>
            {#if !isDefault(setting)}
                <button
                    class="reset"
                    disabled={locked}
                    title="Back to {setting.default}"
                    aria-label="Set {label(setting.key)} back to {setting.default}"
                    on:click={() => save(setting, setting.default!)}
                >
                    <LucideUndo aria-hidden="true" />
                </button>
            {/if}
            {#if setting.kind === "switch"}
                <ModSwitch
                    on={setting.value.toLowerCase() === setting.choices[0]}
                    label={label(setting.key)}
                    disabled={locked}
                    onChange={on => save(setting, setting.choices[on ? 0 : 1])}
                />
            {:else if setting.kind === "choice"}
                <select
                    id="{id}-{setting.key}"
                    value={setting.value}
                    disabled={locked}
                    on:change={event => save(setting, event.currentTarget.value)}
                >
                    {#each setting.choices as choice (choice)}<option value={choice}>{choice}</option>{/each}
                </select>
            {:else}
                <input
                    id="{id}-{setting.key}"
                    class:short={setting.kind === "number"}
                    inputmode={setting.kind === "number" ? "decimal" : undefined}
                    value={setting.value}
                    disabled={locked}
                    on:change={event => save(setting, event.currentTarget.value)}
                />
            {/if}
        </div>
    {:else}
        {#if settings && !problem}<p>This mod has no settings.</p>{/if}
    {/each}
</div>

<style>
    .settings {
        display: flex;
        flex-direction: column;
        margin: 13px 0 -6px;
        border-top: 1px solid var(--border-subtle);
    }
    .setting {
        display: flex;
        align-items: center;
        gap: 12px;
        padding: 13px 2px;
        border-bottom: 1px solid rgba(255, 255, 255, 0.05);
    }
    .setting:last-child {
        border-bottom: 0;
    }
    .about {
        flex: 1 1 auto;
        min-width: 0;
    }
    label {
        font-size: 13px;
        font-weight: 600;
    }
    p {
        margin-top: 3px;
        max-width: 620px;
    }
    .problem {
        padding: 12px 2px 0;
        color: #f0b47c;
    }
    select,
    input {
        width: 220px;
    }
    .short {
        width: 96px;
        text-align: right;
    }
    .reset {
        display: grid;
        place-items: center;
        width: 32px;
        min-height: 32px;
        padding: 0;
        border-color: transparent;
        background: transparent;
        box-shadow: none;
        color: var(--text-secondary);
    }
</style>
