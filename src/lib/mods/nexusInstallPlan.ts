import type { InstalledInventoryEntry } from "./modInventory";
import type { NexusMod, NexusModFile } from "./nexus";
import type { AuthorRequirementLink } from "./nexusAuthorHints";
import type { LocalConflict } from "./nexusConflicts";
import type { ResolvedDependency, ResolvedNestedDependency } from "./nexusDependencies";
import { fileChoiceCategoryLabel, isReviewNexusFile } from "./nexusFiles";
import {
    inferNexusInstallTarget,
    installPlacementLabel,
    installPlacementTarget,
    installPlanDependencyLookupState,
    type InstallPlacement,
    type InstallPlan
} from "./nexusInstallTarget";
import { updateVerdictForVersions } from "./nexusVersions";

// Works out what handing the chosen file to Vortex would do, and what should be looked at first.
export function buildInstallPlan(
    mod: NexusMod | null,
    file: NexusModFile | null,
    match: InstalledInventoryEntry | null,
    conflict: LocalConflict | null,
    dependencies: ResolvedDependency[],
    nestedDependencies: ResolvedNestedDependency[],
    authorRequirements: AuthorRequirementLink[],
    dependencyMessage: string,
    nestedCheckPending: boolean,
    nestedCheckSummary: string,
    isCheckingNestedDependencies: boolean,
    stagingPath: string | null,
    placement: InstallPlacement
): InstallPlan {
    if (!mod || !file) {
        return {
            action: "Choose a file",
            target: "-",
            placement: "Auto",
            tone: "blocked",
            notes: ["Select a Nexus file before handing it to Vortex."]
        };
    }

    const autoTarget = match?.expectedLocation ?? inferNexusInstallTarget(mod, file);
    const explicitTarget = installPlacementTarget(placement);
    const target = explicitTarget ?? autoTarget;
    const reviewNotes: string[] = [];
    const infoNotes: string[] = [];
    const missingCount = dependencies.filter(dependency => dependency.status === "missing").length;
    const mismatchCount = dependencies.filter(dependency => dependency.status === "version-mismatch").length;
    const reviewCount = dependencies.filter(dependency => dependency.status === "review").length;
    const nestedMissingCount = nestedDependencies.filter(source => source.dependency.status === "missing").length;
    const nestedMismatchCount = nestedDependencies.filter(
        source => source.dependency.status === "version-mismatch"
    ).length;
    const nestedReviewCount = nestedDependencies.filter(source => source.dependency.status === "review").length;
    const dependencyLookupState = installPlanDependencyLookupState(dependencyMessage);

    if (!stagingPath) {
        reviewNotes.push("Vortex deployment metadata was not detected in this game folder yet.");
    }

    if (isReviewNexusFile(file)) {
        reviewNotes.push(
            `The selected file is marked ${fileChoiceCategoryLabel(file)} and should be reviewed before Vortex handoff.`
        );
    }

    if (dependencyLookupState === "checking") {
        reviewNotes.push("Dependency lookup is still running for the selected file.");
    } else if (dependencyLookupState === "failed") {
        reviewNotes.push("Dependency lookup failed; review requirements manually before Vortex handoff.");
    } else if (dependencies.length === 0 && dependencyLookupState === "empty") {
        infoNotes.push("Nexus returned no API dependency rows for this file; still review the author's directions.");
    }

    if (missingCount > 0) {
        reviewNotes.push(`${missingCount} dependency ${missingCount === 1 ? "is" : "are"} missing locally.`);
    }

    if (mismatchCount > 0) {
        reviewNotes.push(`${mismatchCount} dependency ${mismatchCount === 1 ? "has" : "have"} a version mismatch.`);
    }

    if (reviewCount > 0) {
        reviewNotes.push(
            `${reviewCount} installed dependency ${reviewCount === 1 ? "needs" : "need"} a version review.`
        );
    }

    if (dependencies.length > 0 && missingCount === 0 && mismatchCount === 0 && reviewCount === 0) {
        infoNotes.push(
            `${dependencies.length} API dependency ${dependencies.length === 1 ? "row looks" : "rows look"} clear locally.`
        );
    }

    if (isCheckingNestedDependencies) {
        reviewNotes.push("Nested dependency check is still running.");
    } else if (nestedCheckPending) {
        reviewNotes.push(
            nestedCheckSummary ||
                "Nested dependency files have not been checked. Check them before handing this file to Vortex."
        );
    } else if (nestedCheckSummary) {
        infoNotes.push(nestedCheckSummary);
    }

    if (nestedMissingCount > 0) {
        reviewNotes.push(
            `${nestedMissingCount} nested dependency ${nestedMissingCount === 1 ? "is" : "are"} missing locally.`
        );
    }

    if (nestedMismatchCount > 0) {
        reviewNotes.push(
            `${nestedMismatchCount} nested dependency ${nestedMismatchCount === 1 ? "has" : "have"} a version mismatch.`
        );
    }

    if (nestedReviewCount > 0) {
        reviewNotes.push(
            `${nestedReviewCount} nested installed dependency ${nestedReviewCount === 1 ? "needs" : "need"} a version review.`
        );
    }

    if (
        nestedDependencies.length > 0 &&
        nestedMissingCount === 0 &&
        nestedMismatchCount === 0 &&
        nestedReviewCount === 0
    ) {
        infoNotes.push(
            `${nestedDependencies.length} nested dependency ${nestedDependencies.length === 1 ? "row looks" : "rows look"} clear locally.`
        );
    }

    const authorWarningCount = authorRequirements.filter(requirement => requirement.status === "warning").length;
    const authorReviewCount = authorRequirements.filter(requirement => requirement.status === "review").length;
    const authorDetectedCount = authorRequirements.filter(requirement => requirement.status === "detected").length;
    if (authorWarningCount > 0) {
        reviewNotes.push(
            `${authorWarningCount} author compatibility ${authorWarningCount === 1 ? "warning needs" : "warnings need"} review.`
        );
    }

    if (authorReviewCount > 0) {
        reviewNotes.push(
            `${authorReviewCount} author requirement ${authorReviewCount === 1 ? "needs" : "need"} manual review.`
        );
    }

    if (authorDetectedCount > 0) {
        infoNotes.push(
            `${authorDetectedCount} author runtime/library ${authorDetectedCount === 1 ? "hint was" : "hints were"} detected locally.`
        );
    }

    if (conflict) {
        reviewNotes.push(`Local conflict detected across ${conflict.entries.length} matching installs.`);
    }

    if (placement === "manual-review") {
        reviewNotes.push("Manual placement review selected; confirm the author's directions before Vortex handoff.");
    }

    if (explicitTarget && match && match.expectedLocation !== explicitTarget) {
        reviewNotes.push(
            `Placement override differs from the detected local install target ${match.expectedLocation}.`
        );
    }

    if (match && !match.enabled) {
        reviewNotes.push("The local match is currently disabled.");
    }

    const notes = [...reviewNotes, ...infoNotes];
    return {
        action: installPlanAction(mod, match),
        target,
        placement: installPlacementLabel(placement),
        tone: reviewNotes.length > 0 ? "review" : "ready",
        notes: notes.length > 0 ? notes : ["No local blockers detected from API dependency data."]
    };
}

function installPlanAction(mod: NexusMod, match: InstalledInventoryEntry | null): string {
    if (!match) {
        return "Install with Vortex";
    }

    if (updateVerdictForVersions(match.version, mod.version).isUpdate) {
        return "Update with Vortex";
    }

    return match.installSource === "vortex" ? "Repair/redeploy in Vortex" : "Import/update via Vortex";
}
