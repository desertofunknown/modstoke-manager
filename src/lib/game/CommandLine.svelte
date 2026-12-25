<script lang="ts">
    import { tick } from "svelte";
    import LucideChevronRight from "~icons/lucide/chevron-right";
    import LucideCornerDownLeft from "~icons/lucide/corner-down-left";
    import type { Command } from "./console";

    export let commands: Command[] = [];
    /** The game takes commands. */
    export let ready = false;
    /** Shown in the empty line. */
    export let hint = "";
    /** Sends a command. Returns why it was not taken, or nothing. */
    export let send: (name: string, args: string, confirmed: boolean) => Promise<string>;

    const MOST_SUGGESTIONS = 8;
    const MOST_REMEMBERED = 100;

    let text = "";
    let input: HTMLInputElement;
    let open = false;
    let picked = -1;
    let sent: string[] = [];
    let recalled = -1;
    let draft = "";
    let problem = "";
    let sending = false;
    let asking: { command: Command; args: string } | null = null;
    let cancelButton: HTMLButtonElement;

    $: name = text.trimStart().split(/\s/, 1)[0].toLowerCase();
    $: typingName = !/^\s*\S+\s/.test(text);
    $: known = commands.find(command => command.name === name) ?? null;
    $: suggestions = open && typingName ? matching(name) : [];
    $: if (picked >= suggestions.length) picked = -1;

    function matching(wanted: string): Command[] {
        const starting = commands.filter(command => command.name.startsWith(wanted));
        const others = commands.filter(command => wanted && command.name.indexOf(wanted) > 0);
        return [...starting, ...others].slice(0, MOST_SUGGESTIONS);
    }

    function complete(command: Command) {
        text = command.name + (command.acceptsArguments ? " " : "");
        open = false;
        picked = -1;
        input.focus();
    }

    function recall(step: number) {
        if (!sent.length) return;
        if (recalled < 0) draft = text;
        recalled = Math.min(recalled + step, sent.length - 1);
        text = recalled < 0 ? draft : sent[recalled];
        recalled = Math.max(recalled, -1);
        open = false;
        void tick().then(() => input.setSelectionRange(text.length, text.length));
    }

    function onKey(event: KeyboardEvent) {
        const choosing = suggestions.length > 0 && recalled < 0 && (picked >= 0 || name !== "");
        if (event.key === "ArrowUp" || event.key === "ArrowDown") {
            const up = event.key === "ArrowUp";
            event.preventDefault();
            if (!choosing) return recall(up ? 1 : -1);
            const count = suggestions.length;
            picked = up ? (picked <= 0 ? count - 1 : picked - 1) : (picked + 1) % count;
        } else if (event.key === "Tab" && !event.shiftKey && suggestions.length && name) {
            event.preventDefault();
            complete(suggestions[Math.max(picked, 0)]);
        } else if (event.key === "Escape" && (open || text)) {
            event.preventDefault();
            if (open && suggestions.length) open = false;
            else text = "";
            picked = -1;
        } else if (event.key === "Enter") {
            event.preventDefault();
            if (picked >= 0) complete(suggestions[picked]);
            else void run();
        }
    }

    function onInput() {
        open = true;
        picked = -1;
        recalled = -1;
        problem = "";
    }

    async function run() {
        const line = text.trim();
        if (!line || !ready || sending) return;
        const args = line.slice(name.length).trim();
        if (known?.requiresConfirmation) {
            asking = { command: known, args };
            await tick();
            cancelButton?.focus();
            return;
        }
        await submit(name, args, false);
    }

    async function submit(command: string, args: string, confirmed: boolean) {
        sending = true;
        open = false;
        try {
            problem = await send(command, args, confirmed);
            if (!problem) {
                const line = args ? `${command} ${args}` : command;
                sent = [line, ...sent.filter(other => other !== line)].slice(0, MOST_REMEMBERED);
                text = "";
            }
        } finally {
            sending = false;
            recalled = -1;
            asking = null;
            await tick();
            input?.focus();
        }
    }

    function cancel() {
        asking = null;
        void tick().then(() => input.focus());
    }
</script>

<div class="command-line">
    {#if asking}
        <div class="asking" role="alertdialog" aria-label="Confirm {asking.command.name}">
            <p>{asking.command.description} Do you want that?</p>
            <button bind:this={cancelButton} on:click={cancel}>Cancel</button>
            <button
                class="go"
                disabled={sending}
                on:click={() => asking && submit(asking.command.name, asking.args, true)}
            >
                Yes, {asking.command.name}
            </button>
        </div>
    {:else}
        {#if suggestions.length}
            <ul id="command-suggestions" role="listbox" aria-label="Commands">
                {#each suggestions as command, index (command.name)}
                    <li
                        id="command-suggestion-{index}"
                        role="option"
                        aria-selected={index === picked}
                        class:picked={index === picked}
                        class:off={!command.enabled}
                        on:mousedown|preventDefault={() => complete(command)}
                    >
                        <span class="usage"><b>{command.name}</b> {command.arguments ?? ""}</span>
                        <span class="about">{command.description}</span>
                        {#if !command.enabled}<span class="when">only in a game</span>{/if}
                    </li>
                {/each}
            </ul>
        {:else if problem}
            <p class="problem" role="alert">{problem}</p>
        {:else if known && !typingName}
            <p class="about-known"><b>{known.name}</b> {known.arguments ?? ""} <span>{known.description}</span></p>
        {/if}
        <form on:submit|preventDefault={run}>
            <LucideChevronRight aria-hidden="true" />
            <input
                type="text"
                role="combobox"
                aria-label="Command"
                aria-expanded={suggestions.length > 0}
                aria-controls="command-suggestions"
                aria-autocomplete="list"
                aria-activedescendant={picked >= 0 ? `command-suggestion-${picked}` : undefined}
                autocomplete="off"
                autocapitalize="off"
                spellcheck="false"
                maxlength="1200"
                placeholder={hint}
                disabled={!ready}
                bind:this={input}
                bind:value={text}
                on:input={onInput}
                on:keydown={onKey}
                on:focus={() => (open = text !== "" && typingName)}
                on:blur={() => (open = false)}
            />
            <button
                class="run"
                aria-label="Run the command"
                title="Run (Enter)"
                disabled={!ready || sending || !text.trim()}
            >
                <LucideCornerDownLeft aria-hidden="true" />
            </button>
        </form>
    {/if}
</div>

<style>
    .command-line {
        position: relative;
        border-top: 1px solid var(--border-subtle);
        background: var(--surface-panel);
        font-family: "Cascadia Mono", Consolas, monospace;
        font-size: 13px;
    }
    form {
        display: flex;
        align-items: center;
        gap: 8px;
        padding: 7px 8px 7px 12px;
        color: var(--accent);
    }
    form:focus-within {
        box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--accent) 55%, transparent);
    }
    input {
        flex: 1 1 auto;
        min-width: 0;
        padding: 6px 0;
        border: 0;
        outline: 0;
        background: transparent;
        box-shadow: none;
        color: var(--text-primary);
        font: inherit;
    }
    input:is(:focus, :focus-visible) {
        outline: 0;
        box-shadow: none;
    }
    input::placeholder {
        color: #7d8797;
    }
    .run {
        display: grid;
        place-items: center;
        width: 34px;
        min-height: 32px;
        padding: 0;
    }
    ul {
        position: absolute;
        right: 8px;
        bottom: calc(100% + 6px);
        left: 8px;
        z-index: 2;
        margin: 0;
        padding: 6px;
        list-style: none;
        border: 1px solid var(--border-subtle);
        border-radius: 10px;
        background: linear-gradient(var(--surface-raised), var(--surface-raised)), var(--sidebar-foot);
        box-shadow: 0 18px 44px rgba(0, 0, 0, 0.45);
    }
    li {
        display: grid;
        grid-template-columns: minmax(190px, 34%) 1fr auto;
        align-items: baseline;
        gap: 14px;
        padding: 7px 10px;
        border-radius: 6px;
        cursor: pointer;
    }
    li:hover,
    li.picked {
        background: var(--accent-soft);
    }
    li b,
    .about-known b {
        color: var(--accent);
        font-weight: 600;
    }
    .usage {
        color: var(--text-secondary);
        overflow-wrap: anywhere;
    }
    .about,
    .about-known span {
        color: var(--text-primary);
        font-family: "SonsRoboto", "Segoe UI", sans-serif;
        font-size: 12.5px;
    }
    .when {
        color: var(--text-secondary);
        font-family: "SonsRoboto", "Segoe UI", sans-serif;
        font-size: 11px;
    }
    li.off .usage,
    li.off .about {
        opacity: 0.55;
    }
    .about-known,
    .problem {
        margin: 0;
        padding: 9px 14px 0;
        color: var(--text-secondary);
        font-size: 12.5px;
    }
    .about-known span {
        margin-left: 10px;
        color: var(--text-secondary);
    }
    .problem {
        color: #f3a5aa;
        font-family: "SonsRoboto", "Segoe UI", sans-serif;
    }
    .asking {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 9px;
        padding: 9px 9px 9px 14px;
        background: rgba(226, 100, 108, 0.1);
        font-family: "SonsRoboto", "Segoe UI", sans-serif;
    }
    .asking p {
        flex: 1 1 260px;
        margin: 0;
        color: var(--text-primary);
        font-size: 13px;
    }
    .go {
        border-color: transparent;
        background: #c8484f;
        color: #fff;
    }
    .go:enabled:hover {
        border-color: transparent;
        background: #d9585f;
        color: #fff;
    }
    @media (max-width: 760px) {
        li {
            grid-template-columns: 1fr auto;
        }
        .about {
            grid-column: 1 / -1;
            grid-row: 2;
        }
    }
</style>
