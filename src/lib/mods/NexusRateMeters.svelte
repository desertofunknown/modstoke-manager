<script lang="ts">
    import type { NexusRateLimit } from "./nexus";
    import { isRateLimitLow, isRateLimitWarning, rateLimitLabel, rateLimitStyle } from "./nexusRateLimit";

    export let rateLimit: NexusRateLimit;

    $: meters = [
        { label: "Hourly", remaining: rateLimit.hourly_remaining, limit: rateLimit.hourly_limit },
        { label: "Daily", remaining: rateLimit.daily_remaining, limit: rateLimit.daily_limit }
    ];
</script>

<div class="rate-row">
    {#each meters as meter (meter.label)}
        <div
            class="rate-meter"
            class:rate-meter-warning={isRateLimitWarning(meter.remaining, meter.limit)}
            class:rate-meter-low={isRateLimitLow(meter.remaining, meter.limit)}
            style={rateLimitStyle(meter.remaining, meter.limit)}
        >
            <span>
                <b>{meter.label}</b>
                {rateLimitLabel(meter.remaining, meter.limit)}
            </span>
            <div class="rate-track"><span></span></div>
        </div>
    {/each}
</div>

<style>
    .rate-row {
        color: #9da6b6;
        display: grid;
        font-size: 11px;
        gap: 20px;
        grid-template-columns: repeat(2, minmax(0, 1fr));
        line-height: 1.5;
    }

    .rate-meter {
        display: grid;
        gap: 6px;
        min-width: 0;
    }

    .rate-meter > span {
        display: flex;
        gap: 10px;
        justify-content: space-between;
    }

    .rate-meter b {
        color: #c9d0db;
        font-weight: 550;
    }

    .rate-track {
        background: #303641;
        border-radius: 4px;
        height: 3px;
        overflow: hidden;
    }

    .rate-track span {
        background: #8db9a0;
        display: block;
        height: 100%;
        width: var(--rate-percent, 0%);
    }

    .rate-meter-warning .rate-track span {
        background: #eeb66b;
    }

    .rate-meter-low .rate-track span {
        background: #df8987;
    }
</style>
