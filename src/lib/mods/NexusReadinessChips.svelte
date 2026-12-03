<script lang="ts">
    import type { ReadinessChip } from "./nexusReadiness";

    export let label: string;
    export let chips: ReadinessChip[];
</script>

<div class="readiness-grid" aria-label={label}>
    {#each chips as chip (chip.label)}
        <span
            class="readiness-chip"
            class:ok={chip.tone === "ok"}
            class:warn={chip.tone === "warn"}
            class:review={chip.tone === "review"}
            title={chip.text}
        >
            <small>{chip.label}</small>
            <b>{chip.value}</b>
            <span>{chip.text}</span>
        </span>
    {/each}
</div>

<style>
    .readiness-grid {
        display: grid;
        gap: 0.45em;
        grid-template-columns: repeat(auto-fit, minmax(8.4em, 1fr));
    }

    .readiness-chip {
        align-content: start;
        background: rgba(255, 255, 255, 0.045);
        border: 1px solid rgba(255, 255, 255, 0.11);
        border-radius: 7px;
        box-sizing: border-box;
        display: grid;
        gap: 0.16em;
        grid-template-columns: auto minmax(0, 1fr);
        min-height: 5.1em;
        min-width: 0;
        padding: 0.45em 0.5em;
    }

    .readiness-chip small {
        color: #88939e;
        font-size: 11px;
        font-weight: 600;
        grid-column: 1 / -1;
        letter-spacing: 0;
        text-transform: none;
    }

    .readiness-chip b {
        color: #dce4ea;
        font-size: 1.05em;
        line-height: 1.05;
    }

    .readiness-chip span {
        align-self: center;
        color: #a8b2bc;
        font-size: 11px;
        font-weight: 550;
        grid-column: 1 / -1;
        line-height: 1.25;
        min-width: 0;
        overflow-wrap: anywhere;
        white-space: normal;
    }

    .ok {
        border-color: rgba(98, 240, 155, 0.34);
    }

    .ok b,
    .ok small {
        color: #9ccbb2;
    }

    .warn {
        border-color: rgba(253, 198, 109, 0.42);
    }

    .warn b,
    .warn small {
        color: #eeb66b;
    }

    .review {
        border-color: rgba(120, 217, 244, 0.34);
    }

    .review b,
    .review small {
        color: #c7d4e3;
    }
</style>
