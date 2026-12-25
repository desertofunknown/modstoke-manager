<script lang="ts">
    import { onDestroy, onMount } from "svelte";
    import LucideAlert from "~icons/lucide/triangle-alert";
    import LucideInfo from "~icons/lucide/info";
    import type { Question } from "./dialog";

    export let question: Question;

    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    let ok: HTMLButtonElement;
    let cancel: HTMLButtonElement | undefined;

    // A question with a warning starts on the button that changes nothing.
    onMount(() => (question.kind === "warning" && cancel ? cancel : ok).focus());
    // The page behind is inert until this dialog is gone.
    onDestroy(() => requestAnimationFrame(() => opener?.isConnected && opener.focus({ preventScroll: true })));

    function onKeyDown(event: KeyboardEvent) {
        if (event.key !== "Escape" || event.isComposing) return;
        event.preventDefault();
        event.stopPropagation();
        question.answer(false);
    }
</script>

<div class="backdrop">
    <div
        class="dialog {question.kind}"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="ask-title"
        aria-describedby="ask-text"
        tabindex="-1"
        on:keydown={onKeyDown}
    >
        <span class="symbol" aria-hidden="true">
            {#if question.kind === "info"}<LucideInfo />{:else}<LucideAlert />{/if}
        </span>
        <h2 id="ask-title">{question.title}</h2>
        <p id="ask-text">{question.text}</p>
        <div class="buttons">
            {#if question.cancel}
                <button bind:this={cancel} on:click={() => question.answer(false)}>{question.cancel}</button>
            {/if}
            <button class="ok" bind:this={ok} on:click={() => question.answer(true)}>{question.ok}</button>
        </div>
    </div>
</div>

<style>
    .backdrop {
        position: fixed;
        inset: var(--operation-inset);
        z-index: 110;
        display: grid;
        place-items: center;
        padding: 24px;
        overflow: auto;
        background: rgba(7, 9, 13, 0.7);
        backdrop-filter: blur(9px);
        animation: appear 0.14s ease-out;
    }
    .dialog {
        --tone: var(--accent);
        display: grid;
        grid-template-columns: auto minmax(0, 1fr);
        gap: 6px 16px;
        box-sizing: border-box;
        width: min(100%, 480px);
        padding: 24px 26px 22px;
        border: 1px solid color-mix(in srgb, var(--tone) 26%, transparent);
        border-radius: 16px;
        background: var(--surface-panel);
        box-shadow: 0 32px 110px rgba(0, 0, 0, 0.55);
        text-align: left;
        animation: rise 0.2s cubic-bezier(0.16, 0.84, 0.3, 1);
    }
    .dialog:focus {
        outline: none;
    }
    .warning {
        --tone: #f0a35c;
    }
    .error {
        --tone: #ff7b72;
    }
    .symbol {
        display: grid;
        grid-row: span 2;
        width: 36px;
        height: 36px;
        place-items: center;
        border-radius: 10px;
        background: color-mix(in srgb, var(--tone) 14%, transparent);
        color: var(--tone);
        font-size: 18px;
    }
    h2 {
        margin: 0;
        padding-top: 5px;
        font-size: 17px;
        font-weight: 600;
        line-height: 1.4;
    }
    p {
        margin: 0;
        max-height: 46vh;
        overflow: auto;
        color: #c6cdd9;
        font-size: 13px;
        line-height: 1.6;
        overflow-wrap: anywhere;
        user-select: text;
        white-space: pre-line;
    }
    .buttons {
        display: flex;
        flex-wrap: wrap;
        grid-column: 1 / -1;
        justify-content: flex-end;
        gap: 10px;
        margin-top: 18px;
    }
    .buttons button {
        min-width: 92px;
    }
    .buttons .ok {
        border-color: transparent;
        background: var(--accent);
        color: var(--on-accent);
    }
    .buttons .ok:enabled:hover {
        background: var(--accent-strong);
    }
    @keyframes appear {
        from {
            opacity: 0;
        }
    }
    @keyframes rise {
        from {
            opacity: 0;
            transform: translateY(8px) scale(0.985);
        }
    }
</style>
