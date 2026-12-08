import type { InstalledInventoryEntry } from "./modInventory";
import type { NexusModFile } from "./nexus";
import type { AuthorRequirementLink } from "./nexusAuthorHints";
import type { LocalConflict } from "./nexusConflicts";
import type { DependencyStatus, ResolvedDependency, ResolvedNestedDependency } from "./nexusDependencies";
import type { DeploymentChecklistItem } from "./nexusDetailSections";
import { isReviewNexusFile } from "./nexusFiles";
import type { InstallPlacement, InstallPlan, installPlanDependencyLookupState } from "./nexusInstallTarget";

type DependencyLookupState = ReturnType<typeof installPlanDependencyLookupState>;

// How ready the chosen file's requirements are, as the counts and the short texts the detail window shows.
export type DependencyReadiness = {
    // Missing or wrong-version rows, direct and nested.
    issueCount: number;
    // Rows and author hints that want a look, warnings included.
    reviewCount: number;
    authorWarningCount: number;
    needsReview: boolean;
    summary: string;
    api: string;
    author: string;
    nested: string;
    checklistValue: string;
    showFooterReview: boolean;
    footerReviewLabel: string;
    footerReviewTitle: string;
};

type StatusCounts = Record<DependencyStatus, number>;

function countStatuses(statuses: DependencyStatus[]): StatusCounts {
    const counts: StatusCounts = { installed: 0, missing: 0, "version-mismatch": 0, review: 0 };
    for (const status of statuses) {
        counts[status] += 1;
    }

    return counts;
}

function statusCountsLabel(counts: StatusCounts): string {
    const parts: string[] = [];
    if (counts.installed > 0) {
        parts.push(`${counts.installed} installed`);
    }

    if (counts.missing > 0) {
        parts.push(`${counts.missing} missing`);
    }

    if (counts["version-mismatch"] > 0) {
        parts.push(`${counts["version-mismatch"]} version`);
    }

    if (counts.review > 0) {
        parts.push(`${counts.review} review`);
    }

    return parts.length > 0 ? parts.join(" · ") : "Ready";
}

export function describeDependencyReadiness(input: {
    dependencies: ResolvedDependency[];
    nestedDependencies: ResolvedNestedDependency[];
    authorRequirements: AuthorRequirementLink[];
    lookupState: DependencyLookupState;
    nestedCheckPending: boolean;
    nestedProgressLabel: string;
}): DependencyReadiness {
    const { dependencies, nestedDependencies, authorRequirements, lookupState, nestedCheckPending } = input;
    const direct = countStatuses(dependencies.map(dependency => dependency.status));
    const nested = countStatuses(nestedDependencies.map(source => source.dependency.status));
    const authorWarningCount = authorRequirements.filter(requirement => requirement.status === "warning").length;
    const authorReviewCount = authorRequirements.filter(requirement => requirement.status === "review").length;
    const authorDetectedCount = authorRequirements.filter(requirement => requirement.status === "detected").length;
    const issueCount = direct.missing + direct["version-mismatch"] + nested.missing + nested["version-mismatch"];
    const reviewCount = direct.review + nested.review + authorReviewCount + authorWarningCount;
    const hasAuthorHints = authorRequirements.length > 0;

    const authorParts: string[] = [];
    if (authorWarningCount > 0) {
        authorParts.push(`${authorWarningCount} warning`);
    }

    if (authorReviewCount > 0) {
        authorParts.push(`${authorReviewCount} review`);
    }

    if (authorDetectedCount > 0) {
        authorParts.push(`${authorDetectedCount} detected`);
    }

    const author = authorParts.length > 0 ? authorParts.join(" · ") : "No author hints";

    let summary = "Ready";
    if (lookupState === "checking") {
        summary = "Checking API rows";
    } else if (lookupState === "failed") {
        summary = "Lookup failed";
    } else if (dependencies.length === 0 && nestedDependencies.length === 0) {
        summary = hasAuthorHints ? author : "None listed";
    } else if (issueCount > 0) {
        summary = `${issueCount} need attention`;
    } else if (reviewCount > 0) {
        summary = `${reviewCount} review`;
    } else if (nestedCheckPending) {
        summary = input.nestedProgressLabel;
    }

    let api = statusCountsLabel(direct);
    if (dependencies.length === 0) {
        api =
            lookupState === "checking"
                ? "Checking API rows"
                : lookupState === "failed"
                  ? "Lookup failed"
                  : lookupState === "empty"
                    ? "No API rows returned"
                    : "No API rows listed";
    }

    let checklistValue = "None";
    const reviewParts: string[] = [];
    if (authorWarningCount > 0) {
        reviewParts.push(`${authorWarningCount} warn`);
    }

    if (reviewCount > authorWarningCount) {
        reviewParts.push(`${reviewCount - authorWarningCount} rev`);
    }

    if (issueCount > 0) {
        checklistValue = `${issueCount} issue${issueCount === 1 ? "" : "s"}`;
    } else if (reviewParts.length > 0) {
        checklistValue = reviewParts.join(" · ");
    } else if (nestedCheckPending) {
        checklistValue = input.nestedProgressLabel;
    } else if (lookupState === "checking") {
        checklistValue = "Checking";
    } else if (lookupState === "failed") {
        checklistValue = "Failed";
    } else if (dependencies.length > 0 || nestedDependencies.length > 0 || authorDetectedCount > 0) {
        checklistValue = "Ready";
    }

    let footerReviewLabel = "Review Dependencies";
    if (issueCount === 0) {
        if (authorWarningCount > 0) {
            footerReviewLabel = "Review Warnings";
        } else if (reviewCount > 0 || hasAuthorHints) {
            footerReviewLabel = "Review Requirements";
        } else if (nestedCheckPending) {
            footerReviewLabel = "Check Dependencies";
        }
    }

    let footerReviewTitle = "Jump to dependency details.";
    if (issueCount > 0) {
        footerReviewTitle = "Jump to missing or version-mismatched dependency rows before Vortex handoff.";
    } else if (reviewCount > 0 || hasAuthorHints) {
        footerReviewTitle = "Jump to API, nested, or author requirement review details before Vortex handoff.";
    } else if (nestedCheckPending) {
        footerReviewTitle = "Jump to dependency checks; nested dependency lookup is available for this file.";
    }

    return {
        issueCount,
        reviewCount,
        authorWarningCount,
        needsReview:
            issueCount > 0 ||
            reviewCount > 0 ||
            lookupState === "checking" ||
            lookupState === "failed" ||
            nestedCheckPending,
        summary,
        api,
        author,
        nested:
            !nestedCheckPending && nestedDependencies.length > 0
                ? statusCountsLabel(nested)
                : input.nestedProgressLabel,
        checklistValue,
        showFooterReview: issueCount > 0 || reviewCount > 0 || hasAuthorHints || nestedCheckPending,
        footerReviewLabel,
        footerReviewTitle
    };
}

// The four steps in the detail window's footer: file, requirements, target folder and deployment.
export function buildDeploymentChecklist(input: {
    file: NexusModFile | null;
    fileLabel: string;
    fileReadiness: string;
    dependencies: DependencyReadiness;
    plan: InstallPlan;
    placement: InstallPlacement;
    stagingPath: string | null;
    conflict: LocalConflict | null;
    match: InstalledInventoryEntry | null;
}): DeploymentChecklistItem[] {
    const { file, dependencies, plan, stagingPath, conflict, match } = input;
    const fileNeedsReview = !!file && isReviewNexusFile(file);
    const hasPlacementReview =
        input.placement === "manual-review" ||
        plan.notes.some(note => /placement override|manual placement/i.test(note));
    const hasDeploymentReview = !stagingPath || !!conflict || !!(match && !match.enabled);

    return [
        {
            key: "file",
            label: "File",
            value: file ? (fileNeedsReview ? "Review" : "Ready") : "Choose",
            detail: file
                ? `${input.fileLabel}. ${input.fileReadiness}`
                : "Choose a Nexus file before handing it to Vortex.",
            tone: file ? (fileNeedsReview ? "review" : "ready") : "blocked",
            target: "files"
        },
        {
            key: "dependencies",
            label: "Deps",
            value: dependencies.checklistValue,
            detail: `${dependencies.api} · ${dependencies.author} · ${dependencies.nested}`,
            tone: dependencies.needsReview ? "review" : "ready",
            target: "dependencies"
        },
        {
            key: "target",
            label: "Target",
            value: plan.placement,
            detail: `Target ${plan.target}. Action ${plan.action}.`,
            tone: plan.tone === "blocked" ? "blocked" : hasPlacementReview ? "review" : "ready",
            target: "plan"
        },
        {
            key: "deploy",
            label: "Deploy",
            value: conflict ? "Conflict" : stagingPath ? "Vortex" : "Review",
            detail: conflict
                ? `Local conflict across ${conflict.entries.length} matching installs.`
                : stagingPath
                  ? `Vortex staging detected at ${stagingPath}.`
                  : "Vortex deployment metadata was not detected in this game folder yet.",
            tone: hasDeploymentReview ? "review" : "ready",
            target: conflict ? "deployment" : "plan"
        }
    ];
}
