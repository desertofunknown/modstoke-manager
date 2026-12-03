<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import LucideChevronDown from "~icons/lucide/chevron-down";
    import LucideUserRound from "~icons/lucide/user-round";
    import type { NexusSession } from "./nexus";
    import { nexusMembershipBenefitNote, nexusMembershipBenefitTitle, nexusMembershipLabel } from "./nexusMembership";
    import NexusRateMeters from "./NexusRateMeters.svelte";

    type InventoryView = "installed" | "attention" | "updates" | "conflicts";

    export let session: NexusSession;
    export let vortexStagingPath: string | null | undefined;
    export let refreshingInventory = false;
    export let disconnecting = false;
    export let online: boolean;
    export let installFilter: string;
    export let installedCount: number;
    export let attentionCount: number;
    export let vortexCount: number;
    export let nativeCount: number;
    export let manualCount: number;
    export let updateCount: number;
    export let disabledCount: number;
    export let conflictCount: number;

    const dispatch = createEventDispatcher<{
        openNexus: void;
        openStaging: void;
        refreshInventory: void;
        disconnect: void;
        show: InventoryView;
    }>();
</script>

<details class="account-menu">
    <summary>
        <LucideUserRound aria-hidden="true" /> Account & deployment <LucideChevronDown aria-hidden="true" />
    </summary>
    <div class="account-menu-content">
        <div class="account-actions">
            <button on:click={() => dispatch("openNexus")}>Open Nexus</button>
            {#if vortexStagingPath}
                <button on:click={() => dispatch("openStaging")}>Open Vortex Staging</button>
            {/if}
            <button
                disabled={refreshingInventory}
                title="Rescan local and Vortex-managed mod inventory"
                on:click={() => dispatch("refreshInventory")}
            >
                {refreshingInventory ? "Scanning..." : "Refresh Inventory"}
            </button>
            <button class="disconnect" disabled={disconnecting} on:click={() => dispatch("disconnect")}>
                {disconnecting ? "Disconnecting..." : "Disconnect"}
            </button>
        </div>
        {#if session.rate_limit}
            <NexusRateMeters rateLimit={session.rate_limit} />
        {/if}

        <div class="vortex-summary">
            <div
                class="summary-card"
                class:premium-summary={!!session.user?.is_premium}
                class:supporter-summary={!session.user?.is_premium && !!session.user?.is_supporter}
                title={nexusMembershipBenefitTitle(session.user)}
            >
                <span class="summary-label">Nexus Account</span>
                <span class="summary-value">{nexusMembershipLabel(session.user)}</span>
                <span class="summary-note">{nexusMembershipBenefitNote(session.user)}</span>
            </div>
            <div class="summary-card" class:active-summary={!!vortexStagingPath}>
                <span class="summary-label">Vortex Deployment</span>
                <span class="summary-value">{vortexStagingPath ? "Detected" : "Not detected"}</span>
            </div>
            <button
                type="button"
                class="summary-card"
                class:summary-card-selected={!online && installFilter === "all"}
                on:click={() => dispatch("show", "installed")}
            >
                <span class="summary-label">Installed</span>
                <span class="summary-value">{installedCount}</span>
            </button>
            <button
                type="button"
                class="summary-card"
                class:summary-card-selected={installFilter === "attention"}
                class:attention-summary={attentionCount > 0}
                on:click={() => dispatch("show", "attention")}
            >
                <span class="summary-label">Attention</span>
                <span class="summary-value">{attentionCount}</span>
                <span class="summary-note">
                    {online ? "Tracked missing, updates, conflicts" : "Updates, disabled, conflicts"}
                </span>
            </button>
            <div class="summary-card">
                <span class="summary-label">Vortex / Native / Manual</span>
                <span class="summary-value">{vortexCount} / {nativeCount} / {manualCount}</span>
            </div>
            <button
                type="button"
                class="summary-card"
                class:summary-card-selected={installFilter === "updates" || installFilter === "disabled"}
                class:update-summary={updateCount > 0 || disabledCount > 0}
                on:click={() => dispatch("show", "updates")}
            >
                <span class="summary-label">Updates / Disabled</span>
                <span class="summary-value">{updateCount} / {disabledCount}</span>
                <span class="summary-note">Local deployment state</span>
            </button>
            <button
                type="button"
                class="summary-card"
                class:summary-card-selected={installFilter === "conflicts"}
                class:conflict-summary={conflictCount > 0}
                on:click={() => dispatch("show", "conflicts")}
            >
                <span class="summary-label">Local Conflicts</span>
                <span class="summary-value">{conflictCount}</span>
                <span class="summary-note">
                    {conflictCount > 0 ? "Review duplicate deployments" : "No duplicate installs"}
                </span>
            </button>
        </div>
    </div>
</details>

<style>
    .account-menu {
        flex: 0 0 auto;
    }

    .account-menu > summary {
        align-items: center;
        background: #20242c;
        border: 1px solid #343a45;
        border-radius: 7px;
        color: #c9d0db;
        cursor: pointer;
        display: flex;
        font-size: 12px;
        font-weight: 550;
        gap: 7px;
        line-height: 1.4;
        list-style: none;
        min-height: 32px;
        padding: 0 10px;
    }

    .account-menu > summary::-webkit-details-marker {
        display: none;
    }

    .account-menu > summary:focus-visible {
        outline: 2px solid #eeb66b;
        outline-offset: 3px;
    }

    .account-menu[open] > summary {
        border-color: #806441;
        color: #eeb66b;
    }

    .account-menu summary :global(svg) {
        flex: 0 0 auto;
        height: 14px;
        width: 14px;
    }

    .account-menu-content {
        background: #1b1f27;
        border: 1px solid #3a414d;
        border-radius: 10px;
        box-shadow: 0 16px 40px #0006;
        box-sizing: border-box;
        display: flex;
        flex-direction: column;
        gap: 16px;
        max-height: min(400px, calc(100vh - 330px));
        overflow-y: auto;
        padding: 18px;
        position: absolute;
        right: 0;
        top: calc(100% - 2px);
        width: min(720px, 100%);
    }

    .account-actions {
        align-items: center;
        display: flex;
        flex-wrap: wrap;
        gap: 6px;
        justify-content: flex-start;
        min-width: 0;
    }

    .account-actions .disconnect {
        color: #efa6a2;
        margin-left: auto;
    }

    .vortex-summary {
        border-top: 1px solid #303641;
        display: grid;
        gap: 8px;
        grid-template-columns: repeat(4, minmax(0, 1fr));
        padding-top: 12px;
    }

    .summary-card,
    .vortex-summary button.summary-card {
        background: transparent;
        border: 1px solid transparent;
        border-radius: 7px;
        box-sizing: border-box;
        display: flex;
        flex-direction: column;
        gap: 3px;
        min-width: 0;
        padding: 8px;
        text-align: left;
    }

    .vortex-summary button.summary-card:hover,
    .vortex-summary button.summary-card-selected {
        background: #282c34;
        border-color: #6e583d;
    }

    .summary-label,
    .summary-note {
        color: #9da6b6;
        font-size: 11px;
        font-weight: 400;
        line-height: 1.4;
        overflow-wrap: anywhere;
    }

    .summary-value {
        color: #eef0f4;
        font-size: 15px;
        font-weight: 600;
        line-height: 1.4;
    }

    .premium-summary .summary-value,
    .supporter-summary .summary-value,
    .attention-summary .summary-value,
    .update-summary .summary-value,
    .conflict-summary .summary-value {
        color: #eeb66b;
    }

    .active-summary .summary-value {
        color: #9ccbb2;
    }

    @media (max-width: 1120px) {
        .vortex-summary {
            grid-template-columns: repeat(3, minmax(0, 1fr));
        }
    }

    @media (max-width: 860px) {
        .vortex-summary {
            grid-template-columns: repeat(2, minmax(0, 1fr));
        }
    }
</style>
