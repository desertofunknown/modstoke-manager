<script lang="ts">
    import { onDestroy, onMount, tick } from "svelte";
    import { invoke } from "@tauri-apps/api/core";
    import LucideCopy from "~icons/lucide/copy";
    import LucideFolderOpen from "~icons/lucide/folder-open";
    import LucideSearch from "~icons/lucide/search";
    import { errorMessage } from "../format";
    import { games, type GameId } from "../games";
    import { openFolder } from "../utils";
    import CommandLine from "./CommandLine.svelte";
    import { readConsole, sendCommand, type Snapshot } from "./console";

    export let id: GameId;
    /** The game's loader takes commands while the game runs. */
    export let hasCommands = false;

    type LogRead = {
        path: string;
        missing: boolean;
        restarted: boolean;
        shortened: boolean;
        text: string;
        next: number;
    };
    type Level = "error" | "warning" | "plain" | "command" | "answer";
    type Line = { number: number; text: string; level: Level; time?: string; source?: string };

    const MOST_LINES = 4000;
    const SHOWS: { id: "all" | "warning" | "error"; label: string }[] = [
        { id: "all", label: "Everything" },
        { id: "warning", label: "Warnings and errors" },
        { id: "error", label: "Errors" }
    ];

    let lines: Line[] = [];
    let path = "";
    let missing = false;
    let problem = "";
    let after = 0;
    let count = 0;
    let show: "all" | "warning" | "error" = "all";
    let live: Snapshot | null = null;
    let processId = 0;
    // From the console of a game that has ended since. The log would only repeat them.
    let ended = false;
    let search = "";
    let following = true;
    let copied = false;
    let output: HTMLDivElement;
    let content: HTMLDivElement;
    let timer: ReturnType<typeof setTimeout>;
    let closed = false;
    let reading = false;

    $: wanted = search.trim().toLowerCase();
    $: shown = lines.filter(
        line =>
            (show === "all" || line.level === "error" || (show === "warning" && line.level === "warning")) &&
            (!wanted || line.text.toLowerCase().includes(wanted))
    );
    $: errors = lines.filter(line => line.level === "error").length;
    // The console closes a moment before the game is seen to be gone.
    $: running = $games[id]?.running && !ended;

    function level(text: string): Level {
        // BepInEx names the level first; the GPS5 loader writes plain sentences.
        const named = /^\[(Fatal|Error|Warning|Message|Info|Debug)\b/.exec(text)?.[1];
        if (named) return named === "Fatal" || named === "Error" ? "error" : named === "Warning" ? "warning" : "plain";
        if (/\b(crash(ed)?|exception|failed|can't|cannot|error)\b/i.test(text)) return "error";
        return /\b(skipped|missing|unknown|warning|ignored)\b/i.test(text) ? "warning" : "plain";
    }

    async function add(added: Omit<Line, "number">[]) {
        lines = [...lines, ...added.map(line => ({ number: ++count, ...line }))].slice(-MOST_LINES);
        await tick();
        if (following) output?.scrollTo({ top: output.scrollHeight });
    }

    /** False when there is no console, and the log has to do. */
    async function readLive(): Promise<boolean> {
        // Catches up a few pages at a time after a busy moment.
        for (let page = 0; page < 8; page++) {
            const same = live;
            const result = await readConsole(id, same ? same.lastId : null);
            if (closed) return true;
            const fresh = result.snapshot;
            if (!fresh) {
                ended = !!live || ended;
                live = null;
                return ended;
            }
            if (same && same.sessionId !== fresh.sessionId) {
                live = null;
                continue;
            }
            if (!same) lines = [];
            ended = false;
            processId = result.processId ?? 0;
            const last = fresh.entries.at(-1)?.id ?? fresh.lastId;
            live = { ...fresh, lastId: last };
            if (fresh.entries.length)
                await add(
                    fresh.entries.map(entry => ({
                        text: entry.message.replace(/^> /, ""),
                        level: entryLevel(entry),
                        time: new Date(entry.timestamp).toLocaleTimeString("en-GB"),
                        source: entry.source
                    }))
                );
            if (last >= fresh.lastId) break;
        }
        return true;
    }

    function entryLevel(entry: Snapshot["entries"][number]): Level {
        if (entry.source === "console") return "command";
        if (entry.level === "Error" || entry.level === "Fatal") return "error";
        if (entry.level === "Warning") return "warning";
        return entry.source === "commands" ? "answer" : "plain";
    }

    async function send(command: string, args: string, confirmed: boolean): Promise<string> {
        try {
            const result = await sendCommand(id, processId, command, args, confirmed, live?.lastId ?? 0);
            if (!result.accepted) return result.detail ?? "The game did not take the command.";
        } catch (error) {
            return errorMessage(error);
        }
        // The game answers with its next pictures.
        follow();
        clearTimeout(timer);
        timer = setTimeout(read, 120);
        return "";
    }

    async function read() {
        if (reading) return;
        reading = true;
        try {
            if (hasCommands && (await readLive())) problem = "";
            else await readLog();
        } catch (error) {
            problem = errorMessage(error);
        }
        reading = false;
        clearTimeout(timer);
        if (!closed) timer = setTimeout(read, live ? 400 : 1000);
    }

    async function readLog() {
        try {
            const log = await invoke<LogRead>("read_game_log", { id, after });
            if (closed) return;
            ({ path, missing } = log);
            problem = "";
            if (log.restarted) lines = [];
            after = log.next;
            if (log.text) {
                await add(
                    log.text
                        .trimEnd()
                        .split(/\r?\n/)
                        .map(text => ({ text, level: level(text) }))
                );
            }
        } catch (error) {
            problem = errorMessage(error);
        }
    }

    onMount(() => {
        void read();
        // The command line grows and takes some of the room, and lines get their real height once they are in view.
        const resized = new ResizeObserver(() => following && output.scrollTo({ top: output.scrollHeight }));
        resized.observe(output);
        resized.observe(content);
        return () => resized.disconnect();
    });
    onDestroy(() => {
        closed = true;
        clearTimeout(timer);
    });

    function onScroll() {
        following = output.scrollHeight - output.scrollTop - output.clientHeight < 40;
    }

    function follow() {
        following = true;
        output.scrollTo({ top: output.scrollHeight });
    }

    function asText(line: Line): string {
        return line.source ? `${line.time}  ${line.source}: ${line.text}` : line.text;
    }

    async function copy() {
        await navigator.clipboard.writeText(shown.map(asText).join("\n"));
        copied = true;
        setTimeout(() => (copied = false), 1800);
    }
</script>

<section class="log" aria-label="Log">
    <div class="bar">
        <label class="search">
            <LucideSearch aria-hidden="true" />
            <input type="search" placeholder="Search the log" aria-label="Search the log" bind:value={search} />
        </label>
        <div class="shows" role="group" aria-label="Lines to show">
            {#each SHOWS as option (option.id)}
                <button
                    class:chosen={show === option.id}
                    aria-pressed={show === option.id}
                    on:click={() => (show = option.id)}
                >
                    {option.label}{option.id === "error" && errors ? ` (${errors})` : ""}
                </button>
            {/each}
        </div>
        <button class="tool" disabled={!shown.length} on:click={copy}>
            <LucideCopy aria-hidden="true" />
            {copied ? "Copied" : "Copy"}
        </button>
        <button
            class="tool"
            disabled={!path || missing}
            aria-label="Open the log's folder"
            title="Open the log's folder"
            on:click={() => openFolder(path.replace(/[\\/][^\\/]+$/, ""))}
        >
            <LucideFolderOpen aria-hidden="true" />
        </button>
    </div>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="output" role="log" aria-live="off" tabindex="0" bind:this={output} on:scroll={onScroll}>
        <div bind:this={content}>
            {#each shown as line (line.number)}
                <div class="line {line.level}" class:tagged={line.source}>
                    {#if line.source}
                        <span class="time">{line.time}</span>
                        <span class="source" title={line.source}>
                            {line.level === "command" ? "›" : line.level === "answer" ? "" : line.source}
                        </span>
                    {/if}
                    <span class="text">{line.text}</span>
                </div>
            {:else}
                <p>
                    {#if problem}{problem}{:else if missing}The log appears here after the first start with mods.
                    {:else if lines.length}No line matches.{:else}Reading the log…{/if}
                </p>
            {/each}
        </div>
    </div>
    {#if hasCommands}
        <CommandLine
            commands={live?.commands ?? []}
            ready={!!live?.ready}
            hint={live?.ready
                ? "Type a command, or help"
                : running
                  ? live
                      ? "The game is still starting…"
                      : "This loader takes no commands from here. A newer one does."
                  : "Commands work while the game runs"}
            {send}
        />
    {/if}
    <div class="state">
        <span class="dot" class:on={running || live} aria-hidden="true"></span>
        <span>
            {#if live}{live.phase}{live.summary ? `: ${live.summary}` : ""}
            {:else if running}The game is running, new lines appear as they are written.
            {:else}From the last time the game ran.{/if}
        </span>
        {#if !following && shown.length}<button on:click={follow}>Go to the newest line</button>{/if}
    </div>
</section>

<style>
    .log {
        display: flex;
        flex: 1 1 auto;
        flex-direction: column;
        min-height: 340px;
        overflow: hidden;
        border: 1px solid var(--border-subtle);
        border-radius: 12px;
        background: rgba(8, 10, 13, 0.82);
    }
    .bar {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 9px;
        padding: 11px 12px;
        border-bottom: 1px solid var(--border-subtle);
        background: var(--surface-panel);
    }
    .search {
        display: flex;
        flex: 1 1 180px;
        align-items: center;
        position: relative;
        color: var(--text-secondary);
    }
    .search :global(svg) {
        position: absolute;
        left: 11px;
    }
    .search input {
        width: 100%;
        padding-left: 34px;
    }
    .shows {
        display: flex;
        gap: 2px;
        padding: 3px;
        border-radius: 9px;
        background: #11141a;
    }
    .shows button {
        min-height: 30px;
        padding: 5px 11px;
        border: 0;
        background: transparent;
        box-shadow: none;
        color: var(--text-secondary);
        font-size: 12px;
    }
    .shows .chosen {
        background: var(--accent-soft);
        color: var(--accent);
    }
    .tool {
        display: inline-flex;
        align-items: center;
        gap: 7px;
        font-size: 12px;
    }
    .output {
        flex: 1 1 0;
        min-height: 0;
        padding: 12px 0;
        overflow: auto;
        font-family: "Cascadia Mono", Consolas, monospace;
        font-size: 12px;
        line-height: 1.6;
        user-select: text;
    }
    .output:focus-visible {
        outline-offset: -2px;
    }
    .output p {
        padding: 18px;
        font-family: "SonsRoboto", "Segoe UI", sans-serif;
    }
    .line {
        padding: 0 16px;
        border-left: 2px solid transparent;
        color: #c2c9d4;
        white-space: pre-wrap;
        overflow-wrap: anywhere;
        content-visibility: auto;
        contain-intrinsic-size: auto 19px;
    }
    .line.tagged {
        display: grid;
        grid-template-columns: 62px 112px 1fr;
        gap: 10px;
    }
    .time {
        color: #687282;
    }
    .source {
        overflow: hidden;
        color: #8b96a7;
        text-overflow: ellipsis;
        white-space: nowrap;
    }
    .line.command {
        margin-top: 5px;
        color: var(--accent);
        font-weight: 600;
    }
    .line.command .source {
        color: var(--accent);
        text-align: right;
    }
    .line.answer {
        color: #f0f3f8;
    }
    .line.warning {
        border-left-color: #d9a441;
        color: #ecca8b;
    }
    .line.error {
        border-left-color: #e2646c;
        background: rgba(226, 100, 108, 0.07);
        color: #f3a5aa;
    }
    .state {
        display: flex;
        align-items: center;
        gap: 9px;
        min-height: 38px;
        padding: 0 14px;
        border-top: 1px solid var(--border-subtle);
        background: var(--surface-panel);
        color: var(--text-secondary);
        font-size: 12px;
    }
    .state button {
        min-height: 26px;
        margin-left: auto;
        padding: 3px 10px;
        font-size: 12px;
    }
    .dot {
        width: 7px;
        height: 7px;
        border-radius: 50%;
        background: #5c6573;
    }
    .dot.on {
        background: #63d68b;
    }
</style>
