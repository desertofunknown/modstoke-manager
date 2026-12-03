<script lang="ts">
    import { formatCount, formatTimestamp } from "../format";
    import type { NexusMod } from "./nexus";

    export let details: NexusMod | null;
    export let updateLabel: string;
    export let updateReason: string;
    export let tracked: boolean;
    export let installed: string;
    export let dependencies: string;
</script>

<div class="detail-facts">
    <span>Version <b>{details?.version ?? "-"}</b></span>
    <span>Type <b>{details?.loader_type ?? "Unknown"}</b></span>
    <span>Update <b title={updateReason}>{updateLabel}</b></span>
    <span>Tracked <b>{tracked ? "Yes" : "No"}</b></span>
    <span>Updated <b>{formatTimestamp(details?.updated_timestamp, details?.updated_time)}</b></span>
    <span>Downloads <b>{formatCount(details?.mod_downloads)}</b></span>
    <span>Installed <b>{installed}</b></span>
    <span>Dependencies <b>{dependencies}</b></span>
</div>

<style>
    .detail-facts {
        box-sizing: border-box;
        color: #9da6b6;
        display: grid;
        font-size: 12px;
        gap: 0.45em;
        grid-template-columns: repeat(2, minmax(0, 1fr));
        order: 1;
        padding: 0 0 4px;
    }

    .detail-facts b {
        color: #e4e4e4;
    }
</style>
