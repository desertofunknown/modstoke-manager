<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import { formatSizeKb, formatTimestamp } from "../format";
    import type { NexusModFile } from "./nexus";
    import type { AuthorInstructionHint } from "./nexusAuthorHints";
    import { fileVersionLabel } from "./nexusFiles";
    import {
        INSTALL_PLACEMENTS,
        type InstallPlacement,
        type InstallPlan,
        installPlacementLabel,
        installPlanToneLabel
    } from "./nexusInstallTarget";

    export let plan: InstallPlan;
    export let placement: InstallPlacement;
    export let file: NexusModFile | null;
    export let fileLabel: string;
    export let apiDependencyCount: number;
    export let apiDependencyReadiness: string;
    export let authorHintReadiness: string;
    export let nestedReadiness: string;
    export let instructions: AuthorInstructionHint[];
    // The section's root, so the page can scroll to it.
    export let element: HTMLDivElement | null = null;

    const dispatch = createEventDispatcher<{ section: AuthorInstructionHint["target"] }>();
</script>

<div
    class="install-plan"
    class:install-plan-ready={plan.tone === "ready"}
    class:install-plan-review={plan.tone === "review"}
    class:install-plan-blocked={plan.tone === "blocked"}
    bind:this={element}
    tabindex="-1"
>
    <div class="install-plan-head">
        <span class="detail-section-title">Install Plan</span>
        <b>{installPlanToneLabel(plan.tone)}</b>
    </div>
    <label class="install-placement-control">
        <span>Placement</span>
        <select bind:value={placement} aria-label="Install placement override" disabled={!file}>
            {#each INSTALL_PLACEMENTS as option (option)}
                <option value={option}>{installPlacementLabel(option)}</option>
            {/each}
        </select>
    </label>
    <div class="install-plan-facts">
        <span>Action <b>{plan.action}</b></span>
        <span>Placement <b>{plan.placement}</b></span>
        <span>Target <b>{plan.target}</b></span>
        <span class="install-plan-file-fact">File <b>{fileLabel}</b></span>
        <span>File ID <b>{file?.file_id ?? "-"}</b></span>
        <span>File version <b>{file ? fileVersionLabel(file) : "-"}</b></span>
        <span>Uploaded <b>{file ? formatTimestamp(file.uploaded_timestamp, file.uploaded_time) : "-"}</b></span>
        <span>Size <b>{file ? formatSizeKb(file.size) : "-"}</b></span>
        <span>API deps <b title={apiDependencyReadiness}>{apiDependencyCount}</b></span>
        <span>Author hints <b title={authorHintReadiness}>{authorHintReadiness}</b></span>
        <span>Instructions <b>{instructions.length > 0 ? `${instructions.length} found` : "Review text"}</b></span>
        <span class="install-plan-file-fact">Nested <b title={nestedReadiness}>{nestedReadiness}</b></span>
    </div>
    <div class="install-plan-notes">
        {#each plan.notes as note (note)}
            <span>{note}</span>
        {/each}
    </div>
    {#if instructions.length > 0}
        <div class="author-instructions" aria-label="Author installation instructions">
            <div class="author-instructions-head">
                <span class="detail-section-title">Author Instructions</span>
                <b>{instructions.length}</b>
            </div>
            <div class="author-instruction-list">
                {#each instructions as instruction (instruction.key)}
                    <button
                        type="button"
                        class="author-instruction-row"
                        class:author-instruction-warning={instruction.kind === "warning"}
                        class:author-instruction-requirement={instruction.kind === "requirement"}
                        title={`${instruction.source}: ${instruction.detail}`}
                        on:click={() => dispatch("section", instruction.target)}
                    >
                        <small>{instruction.source} · {instruction.kind}</small>
                        <span>{instruction.title}</span>
                        <p>{instruction.detail}</p>
                    </button>
                {/each}
            </div>
        </div>
    {/if}
</div>

<style>
    .install-plan {
        background: #171a21;
        border: 1px solid #303641;
        border-radius: 9px;
        box-sizing: border-box;
        flex: 0 0 auto;
        order: 5;
        padding: 14px;
    }

    .detail-section-title {
        color: #e1e5ed;
        font-size: 13px;
        font-weight: 600;
        letter-spacing: 0;
        line-height: 1.5;
    }

    .install-plan-head {
        align-items: center;
        display: flex;
        gap: 0.65em;
        justify-content: space-between;
        min-width: 0;
    }

    .install-plan-head b {
        background: rgba(255, 255, 255, 0.06);
        border: 1px solid rgba(255, 255, 255, 0.1);
        color: #aeb7c5;
        flex: 0 0 auto;
        font-size: 11px;
        font-weight: 600;
        padding: 0.2em 0.5em;
        text-transform: none;
    }

    .install-plan-ready .install-plan-head b {
        color: #9ccbb2;
    }

    .install-plan-review .install-plan-head b {
        color: #eeb66b;
    }

    .install-plan-blocked .install-plan-head b {
        color: #efa6a2;
    }

    .install-placement-control {
        align-items: center;
        color: #9da6b6;
        display: grid;
        font-size: 12px;
        gap: 0.5em;
        grid-template-columns: minmax(5.5em, 0.35fr) minmax(0, 1fr);
        margin-top: 0.55em;
        min-width: 0;
    }

    .install-placement-control span {
        font-weight: 600;
        text-transform: none;
    }

    .install-placement-control select {
        margin: 0;
        min-width: 0;
        width: 100%;
    }

    .install-plan-facts {
        color: #9da6b6;
        display: grid;
        font-size: 12px;
        gap: 0.35em 0.75em;
        grid-template-columns: repeat(2, minmax(0, 1fr));
        margin-top: 0.55em;
    }

    .install-plan-facts span,
    .install-plan-facts b {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .install-plan-facts b {
        color: #c9d0db;
        display: block;
        font-weight: 550;
    }

    .install-plan-file-fact {
        grid-column: 1 / -1;
    }

    .install-plan-file-fact b {
        overflow-wrap: anywhere;
        white-space: normal;
    }

    .install-plan-notes {
        display: flex;
        flex-direction: column;
        gap: 0.18em;
        margin-top: 0.55em;
    }

    .install-plan-notes span {
        color: #9aa5af;
        font-size: 12px;
        font-weight: 500;
        min-width: 0;
        overflow-wrap: anywhere;
    }

    .install-plan-ready .install-plan-notes span {
        color: #98d9af;
    }

    .author-instructions {
        border-top: 1px solid rgba(255, 255, 255, 0.1);
        display: flex;
        flex-direction: column;
        gap: 0.45em;
        margin-top: 0.65em;
        padding-top: 0.55em;
    }

    .author-instructions-head {
        align-items: center;
        display: flex;
        gap: 0.65em;
        justify-content: space-between;
        min-width: 0;
    }

    .author-instructions-head b {
        background: rgba(120, 217, 244, 0.08);
        border: 1px solid rgba(120, 217, 244, 0.22);
        color: #bdeefa;
        flex: 0 0 auto;
        font-size: 11px;
        font-weight: 600;
        padding: 0.2em 0.5em;
        text-transform: none;
    }

    .author-instruction-list {
        display: grid;
        gap: 0.38em;
        max-height: clamp(9em, 18vh, 14em);
        min-height: 0;
        overflow-y: auto;
    }

    /* A single class on purpose: where the page's base button rule sets the same property, the base rule
       still wins, as it did when this row lived in the page. */
    .author-instruction-row {
        background: rgba(255, 255, 255, 0.035);
        border: 1px solid rgba(120, 217, 244, 0.16);
        border-radius: 7px;
        box-shadow: none;
        display: grid;
        gap: 0.18em;
        line-height: 1.24;
        margin: 0;
        min-width: 0;
        padding: 0.48em 0.58em;
        text-align: left;
        text-transform: none;
        -webkit-mask-image: none;
        mask-image: none;
    }

    .author-instruction-row small {
        color: #9da6b6;
        font-size: 11px;
        font-weight: 600;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        text-transform: none;
        white-space: nowrap;
    }

    .author-instruction-row span {
        color: #dce4ea;
        font-size: 12px;
        font-weight: 600;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .author-instruction-row p {
        color: #aeb9c2;
        font-size: 11px;
        font-weight: 500;
        margin: 0;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .author-instruction-warning {
        border-color: rgba(253, 198, 109, 0.35);
    }

    .author-instruction-requirement {
        border-color: rgba(98, 240, 155, 0.22);
    }
</style>
