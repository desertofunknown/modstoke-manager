<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import type { NexusModDependency } from "./nexus";
    import {
        dependencyPrimaryActionLabel,
        dependencyPrimaryActionTitle,
        dependencyRequirementLabel,
        dependencyStatusLabel,
        type ResolvedDependency
    } from "./nexusDependencies";

    export let dependency: ResolvedDependency;
    // Where a nested dependency came from, e.g. "From Some Mod · depth 2".
    export let origin = "";

    const dispatch = createEventDispatcher<{
        details: void;
        page: void;
        openFolder: void;
        candidate: NexusModDependency;
    }>();

    function fileLabel(item: NexusModDependency): string {
        const requirement = dependencyRequirementLabel(item);
        return `${item.file_name ?? item.group_name ?? "Candidate file"}${requirement ? ` · ${requirement}` : ""}`;
    }

    $: needsChoice = !!dependency.candidates?.length && !dependency.selectedCandidate;
</script>

<div
    class="dependency-row"
    class:dependency-installed={dependency.status === "installed"}
    class:dependency-missing={dependency.status === "missing"}
    class:dependency-mismatch={dependency.status === "version-mismatch"}
    class:dependency-review={dependency.status === "review"}
>
    <div class="dependency-head">
        <span>{needsChoice ? "Choose a compatible dependency" : dependency.mod_name}</span>
        <b>
            {dependency.status === "installed"
                ? "Installed"
                : dependency.status === "missing"
                  ? "Missing"
                  : dependency.status === "version-mismatch"
                    ? "Version"
                    : "Review"}
        </b>
    </div>
    {#if origin}
        <small>{origin}</small>
    {/if}
    <small>{fileLabel(dependency)}</small>
    <small>{dependencyStatusLabel(dependency)}</small>
    {#if dependency.candidates && dependency.candidates.length > 0}
        <details class="dependency-alternatives">
            <summary>Accepts one of {dependency.candidates.length} compatible files</summary>
            {#each dependency.candidates as candidate}
                <div class="dependency-alternative">
                    <span>{candidate.mod_name} · {fileLabel(candidate)}</span>
                    {#if candidate.mod_id}
                        <button type="button" on:click={() => dispatch("candidate", candidate)}>Details</button>
                    {/if}
                </div>
            {/each}
        </details>
    {/if}
    <div class="dependency-actions">
        {#if dependency.mod_id && (!dependency.candidates || dependency.selectedCandidate)}
            <button
                class="dependency-primary-action"
                class:dependency-primary-warn={dependency.status === "missing" ||
                    dependency.status === "version-mismatch"}
                title={dependencyPrimaryActionTitle(dependency)}
                on:click={() => dispatch("details")}
            >
                {dependencyPrimaryActionLabel(dependency)}
            </button>
            <button on:click={() => dispatch("page")}>Nexus</button>
        {/if}
        {#if dependency.match}
            <button on:click={() => dispatch("openFolder")}>Open Folder</button>
        {/if}
    </div>
</div>

<style>
    .dependency-row {
        border-bottom: 1px solid rgba(255, 255, 255, 0.08);
        display: flex;
        flex-direction: column;
        gap: 0.15em;
        padding: 0.55em 0;
    }

    .dependency-row small {
        color: #9aa5af;
        font-size: 12px;
        font-weight: 500;
    }

    .dependency-row span {
        color: #eeb66b;
        font-weight: 600;
    }

    .dependency-head {
        align-items: flex-start;
        display: flex;
        gap: 0.55em;
        justify-content: space-between;
        min-width: 0;
    }

    .dependency-head span {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .dependency-head b {
        background: rgba(255, 255, 255, 0.06);
        border: 1px solid rgba(255, 255, 255, 0.1);
        color: #aeb7c5;
        flex: 0 0 auto;
        font-size: 11px;
        font-weight: 600;
        padding: 0.18em 0.45em;
        text-transform: none;
    }

    .dependency-installed .dependency-head span,
    .dependency-installed .dependency-head b {
        color: #9ccbb2;
    }

    .dependency-missing .dependency-head span,
    .dependency-missing .dependency-head b,
    .dependency-mismatch .dependency-head span,
    .dependency-mismatch .dependency-head b {
        color: #eeb66b;
    }

    .dependency-review .dependency-head span,
    .dependency-review .dependency-head b {
        color: #c7d4e3;
    }

    .dependency-actions {
        display: flex;
        flex-wrap: wrap;
        gap: 0.35em;
        margin-top: 0.25em;
    }

    .dependency-alternatives summary {
        color: #c7d4e3;
        cursor: pointer;
        font-size: 0.85em;
        padding: 0.4em 0;
    }

    .dependency-alternative {
        align-items: center;
        border-top: 1px solid rgba(255, 255, 255, 0.1);
        display: flex;
        gap: 0.6em;
        padding: 0.5em 0;
    }

    .dependency-alternative span {
        color: #aeb7c5;
        flex: 1;
        font-size: 0.85em;
        font-weight: 400;
        min-width: 0;
        overflow-wrap: anywhere;
    }

    /* The button rules are named from the row down so they outweigh the page's base button rule. */
    .dependency-row .dependency-alternative button {
        flex: 0 0 auto;
        font-size: 11px;
        margin: 0;
        min-width: 5em;
        padding: 0.35em 0.55em;
    }

    .dependency-row .dependency-actions button {
        font-size: 11px;
        margin: 0;
        min-height: 2.15em;
        min-width: 6em;
        padding: 0.35em 0.55em;
    }

    .dependency-row .dependency-actions .dependency-primary-action {
        color: #c7d4e3;
        min-width: 7.2em;
    }

    .dependency-row .dependency-actions .dependency-primary-warn {
        color: #eeb66b;
    }
</style>
