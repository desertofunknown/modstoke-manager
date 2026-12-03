<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import type { ActionQueueChip, ActionQueueKey } from "./nexusActionQueue";

    export let chips: ActionQueueChip[];

    const dispatch = createEventDispatcher<{ select: ActionQueueKey }>();
</script>

<div class="action-queue" aria-label="Nexus action queue">
    {#each chips as chip (chip.key)}
        <button
            type="button"
            class="queue-chip"
            class:queue-chip-hot={chip.count > 0}
            class:queue-chip-selected={chip.selected}
            on:click={() => dispatch("select", chip.key)}
        >
            <b>{chip.count}</b>
            <span>
                <span>{chip.label}</span>
                <small>{chip.note}</small>
            </span>
        </button>
    {/each}
</div>

<style>
    .action-queue {
        display: grid;
        flex: 0 0 auto;
        gap: 6px;
        grid-template-columns: repeat(5, minmax(0, 1fr));
        min-width: 0;
    }

    .action-queue .queue-chip {
        align-items: center;
        background: #171a21;
        border-color: #2c323d;
        display: flex;
        gap: 8px;
        min-height: 40px;
        padding: 7px 10px;
        text-align: left;
    }

    .queue-chip b {
        color: #aeb7c5;
        font-size: 15px;
        font-weight: 600;
        min-width: 14px;
    }

    .queue-chip > span {
        display: flex;
        flex-direction: column;
        gap: 2px;
        min-width: 0;
    }

    .queue-chip > span > span,
    .queue-chip small {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .queue-chip > span > span {
        color: #b8c0cd;
        font-size: 11px;
        font-weight: 500;
        line-height: 1.4;
    }

    .queue-chip small {
        color: #7f8999;
        font-size: 10px;
        font-weight: 400;
        line-height: 1.3;
    }

    .queue-chip-hot b,
    .queue-chip-selected b {
        color: #eeb66b;
    }

    .action-queue .queue-chip-selected {
        border-color: #806441;
    }

    @media (max-width: 1120px) {
        .queue-chip small {
            display: none;
        }

        .action-queue .queue-chip {
            min-height: 34px;
            padding: 6px 8px;
        }
    }

    @media (max-height: 760px) {
        .queue-chip small {
            display: none;
        }

        .action-queue .queue-chip {
            min-height: 32px;
            padding: 5px 8px;
        }
    }
</style>
