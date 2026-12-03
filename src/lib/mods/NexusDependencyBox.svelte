<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import type { NexusModDependency } from "./nexus";
    import type { AuthorRequirementLink } from "./nexusAuthorHints";
    import type { ResolvedDependency, ResolvedNestedDependency } from "./nexusDependencies";
    import {
        NESTED_DEPENDENCY_BATCH_SIZE,
        NESTED_DEPENDENCY_DEPTH_STEP,
        type NestedDependencyTraversal
    } from "./nexusDependencyTraversal";
    import NexusDependencyRow from "./NexusDependencyRow.svelte";
    import { type ReadinessChip, readinessTone } from "./nexusReadiness";
    import NexusReadinessChips from "./NexusReadinessChips.svelte";

    export let dependencies: ResolvedDependency[];
    export let nested: ResolvedNestedDependency[];
    export let requirements: AuthorRequirementLink[];
    export let lookupState: "checking" | "failed" | "empty" | "loaded" | "unknown";
    export let canRetryLookup = false;
    export let traversalStatus: NestedDependencyTraversal["status"] | undefined;
    export let nestedCheckAvailable: boolean;
    export let nestedCheckPending: boolean;
    export let resolvingNested: boolean;
    export let apiReadiness: string;
    export let authorReadiness: string;
    export let nestedReadiness: string;
    // What the nested check found so far, and what the API lookup reported, when there is something to say.
    export let nestedSummary = "";
    export let lookupMessage = "";
    // The section's root, so the page can scroll to it.
    export let element: HTMLDivElement | null = null;

    const dispatch = createEventDispatcher<{
        retryLookup: void;
        checkNested: void;
        details: ResolvedDependency;
        page: ResolvedDependency;
        openFolder: ResolvedDependency;
        candidate: NexusModDependency;
        requirement: AuthorRequirementLink;
    }>();

    function isIssue(dependency: ResolvedDependency): boolean {
        return dependency.status === "missing" || dependency.status === "version-mismatch";
    }

    $: issueCount = dependencies.filter(isIssue).length;
    $: reviewCount = dependencies.filter(dependency => dependency.status === "review").length;
    $: nestedIssueCount = nested.filter(source => isIssue(source.dependency)).length;
    $: nestedReviewCount = nested.filter(source => source.dependency.status === "review").length;
    $: requirementWarningCount = requirements.filter(requirement => requirement.status === "warning").length;
    $: requirementReviewCount = requirements.filter(requirement => requirement.status === "review").length;
    $: lookupNeedsReview = lookupState === "checking" || lookupState === "failed";

    let chips: ReadinessChip[];
    $: chips = [
        {
            label: "API",
            value: dependencies.length,
            text: apiReadiness,
            tone: readinessTone(
                dependencies.length > 0 && issueCount === 0 && reviewCount === 0,
                issueCount > 0,
                (reviewCount > 0 || lookupNeedsReview) && issueCount === 0
            )
        },
        {
            label: "Author",
            value: requirements.length,
            text: authorReadiness,
            tone: readinessTone(
                requirements.length > 0 && requirementWarningCount === 0 && requirementReviewCount === 0,
                requirementWarningCount > 0,
                requirementReviewCount > 0 && requirementWarningCount === 0
            )
        },
        {
            label: "Nested",
            value: nested.length,
            text: nestedReadiness,
            tone: readinessTone(
                traversalStatus === "complete" && nestedIssueCount === 0 && nestedReviewCount === 0,
                nestedIssueCount > 0,
                (nestedCheckPending || nestedReviewCount > 0) && nestedIssueCount === 0
            )
        }
    ];

    $: nestedCheckTitle = !nestedCheckAvailable
        ? "No dependency file IDs were returned for recursive checks"
        : traversalStatus === "complete"
          ? "All discovered dependency file IDs have been checked"
          : `Check up to ${NESTED_DEPENDENCY_BATCH_SIZE} remaining files; continue up to ${NESTED_DEPENDENCY_DEPTH_STEP} deeper levels when needed`;
    $: nestedCheckLabel = resolvingNested
        ? "Checking..."
        : traversalStatus === "failed"
          ? "Retry Check"
          : traversalStatus === "partial"
            ? `Check Next ${NESTED_DEPENDENCY_BATCH_SIZE}`
            : traversalStatus === "complete"
              ? "Checked"
              : "Check Nested";
</script>

{#snippet requirementSection()}
    {#if requirements.length > 0}
        <div class="author-requirement-section">
            <span class="dependency-subtitle">Author requirement hints</span>
            {#each requirements as requirement (requirement.key)}
                <div
                    class="author-requirement-row"
                    class:author-requirement-detected={requirement.status === "detected"}
                    class:author-requirement-warning={requirement.status === "warning"}
                >
                    <div class="author-requirement-main">
                        <span>{requirement.label}</span>
                        <small>
                            {requirement.source}{requirement.mod_id ? ` · Mod ${requirement.mod_id}` : ""} · {requirement.status ===
                            "detected"
                                ? "Detected locally"
                                : requirement.status === "warning"
                                  ? "Compatibility warning"
                                  : "Review manually"}
                        </small>
                        {#if requirement.detail}
                            <small>{requirement.detail}</small>
                        {/if}
                        {#if requirement.excerpt}
                            <small class="author-requirement-excerpt">Matched: {requirement.excerpt}</small>
                        {/if}
                    </div>
                    {#if requirement.mod_id || requirement.url || requirement.match}
                        <button on:click={() => dispatch("requirement", requirement)}>
                            {requirement.mod_id ? "Details" : requirement.match ? "Folder" : "Open"}
                        </button>
                    {/if}
                </div>
            {/each}
            <span class="dependency-empty">
                These came from Nexus author text, selected file notes, or changelog text and are not API dependency
                rows.
            </span>
        </div>
    {/if}
{/snippet}

<div class="dependency-box" tabindex="-1" bind:this={element}>
    <div class="dependency-box-head">
        <span class="detail-section-title">Dependencies</span>
        {#if canRetryLookup}
            <button type="button" on:click={() => dispatch("retryLookup")}>Retry Lookup</button>
        {/if}
        <button
            type="button"
            disabled={!nestedCheckPending || resolvingNested}
            title={nestedCheckTitle}
            on:click={() => dispatch("checkNested")}
        >
            {nestedCheckLabel}
        </button>
    </div>
    <NexusReadinessChips label="Dependency readiness summary" {chips} />
    {#if dependencies.length === 0}
        {@render requirementSection()}
    {/if}
    {#if nestedSummary}
        <span class="dependency-empty">{nestedSummary}</span>
    {/if}
    {#if lookupMessage}
        <span class="dependency-empty">{lookupMessage}</span>
    {/if}
    {#if dependencies.length === 0}
        <span class="dependency-empty">
            {lookupMessage
                ? "Still review the author directions for manual requirements."
                : "No API-listed dependencies for the selected file. Still review the author directions for manual requirements."}
        </span>
    {:else}
        {#each dependencies as dependency (`${dependency.id}:${dependency.mod_id ?? ""}:${dependency.file_id ?? ""}:${dependency.nexus_file_id ?? ""}`)}
            <NexusDependencyRow
                {dependency}
                on:details={() => dispatch("details", dependency)}
                on:page={() => dispatch("page", dependency)}
                on:openFolder={() => dispatch("openFolder", dependency)}
                on:candidate={event => dispatch("candidate", event.detail)}
            />
        {/each}
        {@render requirementSection()}
    {/if}
    {#if nested.length > 0}
        <div class="dependency-nested-section">
            <span class="dependency-subtitle">Nested dependencies</span>
            {#each nested as source (source.key)}
                <NexusDependencyRow
                    dependency={source.dependency}
                    origin={`From ${source.parentName} · depth ${source.depth}`}
                    on:details={() => dispatch("details", source.dependency)}
                    on:page={() => dispatch("page", source.dependency)}
                    on:openFolder={() => dispatch("openFolder", source.dependency)}
                    on:candidate={event => dispatch("candidate", event.detail)}
                />
            {/each}
        </div>
    {/if}
</div>

<style>
    .dependency-box {
        background: #171a21;
        border: 1px solid #303641;
        border-radius: 9px;
        box-sizing: border-box;
        display: flex;
        flex: 1 1 15em;
        flex-direction: column;
        gap: 0.45em;
        max-height: var(--detail-scroll-section-max);
        min-height: clamp(15em, 28vh, 22em);
        order: 3;
        overflow-y: auto;
        padding: 14px;
    }

    .detail-section-title {
        color: #e1e5ed;
        font-size: 13px;
        font-weight: 600;
        letter-spacing: 0;
        line-height: 1.5;
    }

    .dependency-box-head {
        align-items: center;
        display: flex;
        gap: 0.65em;
        justify-content: space-between;
        min-width: 0;
    }

    /* The button rules are named from the box down so they outweigh the page's base button rules. */
    .dependency-box .dependency-box-head button {
        flex: 0 0 auto;
        font-size: 11px;
        margin: 0;
        min-height: 2.15em;
        min-width: 8.4em;
        padding: 0.35em 0.55em;
    }

    .dependency-box .dependency-box-head button:disabled {
        cursor: default;
        opacity: 0.52;
    }

    .dependency-empty {
        color: #9aa5af;
        font-size: 12px;
        font-weight: 500;
    }

    .dependency-nested-section {
        border-top: 1px solid rgba(255, 255, 255, 0.11);
        display: flex;
        flex-direction: column;
        gap: 0.1em;
        margin-top: 0.25em;
        padding-top: 0.45em;
    }

    .dependency-subtitle {
        color: #d4d9df;
        font-size: 11px;
        font-weight: 600;
        text-transform: none;
    }

    .author-requirement-section {
        border-top: 1px solid rgba(120, 217, 244, 0.14);
        display: flex;
        flex-direction: column;
        gap: 0.35em;
        margin-top: 0.3em;
        padding-top: 0.5em;
    }

    .author-requirement-row {
        align-items: center;
        background: rgba(120, 217, 244, 0.05);
        border: 1px solid rgba(120, 217, 244, 0.12);
        border-radius: 7px;
        display: flex;
        gap: 0.55em;
        justify-content: space-between;
        min-width: 0;
        padding: 0.45em 0.55em;
    }

    .author-requirement-detected {
        background: rgba(98, 240, 155, 0.055);
        border-color: rgba(98, 240, 155, 0.2);
    }

    .author-requirement-warning {
        background: rgba(253, 198, 109, 0.06);
        border-color: rgba(253, 198, 109, 0.24);
    }

    .author-requirement-main {
        display: flex;
        flex: 1 1 auto;
        flex-direction: column;
        min-width: 0;
    }

    .author-requirement-main span {
        color: #c7d4e3;
        font-size: 0.84em;
        font-weight: 600;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .author-requirement-main small {
        color: #9aa5af;
        font-size: 11px;
        font-weight: 500;
    }

    .author-requirement-main .author-requirement-excerpt {
        color: #b9c6cf;
        font-size: 11px;
        font-style: italic;
        line-height: 1.25;
    }

    .author-requirement-detected .author-requirement-main span,
    .author-requirement-detected .author-requirement-main small {
        color: #9edeb9;
    }

    .author-requirement-warning .author-requirement-main span,
    .author-requirement-warning .author-requirement-main small {
        color: #f1cf92;
    }

    .dependency-box .author-requirement-row button {
        flex: 0 0 auto;
        font-size: 11px;
        margin: 0;
        min-height: 2.1em;
        min-width: 5.8em;
        padding: 0.3em 0.5em;
    }

    @media (max-width: 1080px) {
        .dependency-box {
            max-height: none;
            min-height: 0;
            overflow-y: visible;
        }
    }
</style>
