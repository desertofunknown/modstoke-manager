<script lang="ts">
    export let on: boolean;
    export let label: string;
    export let disabled = false;
    export let onChange: (on: boolean) => void;
</script>

<button
    class="switch"
    class:on
    type="button"
    role="switch"
    aria-checked={on}
    aria-label={label}
    {disabled}
    on:click={() => onChange(!on)}
>
    <span></span>
</button>

<style>
    .switch {
        flex-shrink: 0;
        width: 40px;
        height: 22px;
        min-height: 0;
        padding: 2px;
        border: 1px solid rgba(255, 255, 255, 0.14);
        border-radius: 11px;
        background: #11141a;
        box-shadow: none;
    }
    span {
        display: block;
        width: 16px;
        height: 16px;
        border-radius: 50%;
        background: #77808f;
        transition:
            transform 0.16s ease,
            background-color 0.16s ease;
    }
    .switch.on,
    .switch.on:enabled:hover {
        border-color: transparent;
        background: var(--accent);
    }
    .on span {
        background: var(--on-accent);
        transform: translateX(18px);
    }
</style>
