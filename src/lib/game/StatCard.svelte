<script lang="ts">
    export let label: string;
    export let value: string;
    export let note = "";
    export let warn = false;
    export let onOpen: () => void;
</script>

<button class="stat" class:warn on:click={onOpen}>
    <span>{label}</span>
    <strong>{value}</strong>
    <small>{note}</small>
</button>

<style>
    .stat {
        display: flex;
        flex-direction: column;
        gap: 5px;
        min-width: 0;
        padding: 16px 18px;
        border: 1px solid var(--border-subtle);
        border-radius: 12px;
        background: var(--surface-panel);
        box-shadow: none;
        text-align: left;
    }
    .stat:enabled:hover {
        border-color: color-mix(in srgb, var(--accent) 45%, transparent);
        background: var(--surface-raised);
    }
    span {
        color: var(--text-secondary);
        font-size: 12px;
    }
    strong {
        font-size: 20px;
        font-weight: 650;
        letter-spacing: -0.3px;
        line-height: 1.25;
        overflow-wrap: anywhere;
    }
    small {
        color: var(--text-secondary);
        font-size: 12px;
        font-weight: 400;
    }
    .warn strong {
        color: #f0b47c;
    }
</style>
