import { normalizeNexusMarkup } from "./nexusRichText";

// The parts of the Nexus detail window that the section bar, checklist and hints can jump to.
export type DetailSectionTarget = "description" | "files" | "dependencies" | "plan" | "changelog" | "deployment";

export type DetailNavItem = {
    target: DetailSectionTarget;
    label: string;
    value: string | number;
};

export type DeploymentChecklistTone = "ready" | "review" | "blocked";

export type DeploymentChecklistItem = {
    key: string;
    label: string;
    value: string;
    detail: string;
    tone: DeploymentChecklistTone;
    target: DetailSectionTarget;
};

// The tabs of a mod's page on the Nexus Mods site that the header's menu opens.
export type NexusSurfaceTab = "description" | "files" | "posts" | "images" | "bugs";

export type NexusSurfaceLink = {
    key: NexusSurfaceTab;
    label: string;
    status: string;
    title: string;
};

export function describeDetailDependencyNav(
    issueCount: number,
    reviewCount: number,
    apiCount: number,
    nestedCount: number,
    authorCount: number,
    authorWarningCount: number,
    pendingCheckLabel: string
): string {
    if (issueCount > 0) {
        return `${issueCount} issue${issueCount === 1 ? "" : "s"}`;
    }

    if (authorWarningCount > 0) {
        const remainingReviewCount = Math.max(0, reviewCount - authorWarningCount);
        return remainingReviewCount > 0
            ? `${authorWarningCount} warning · ${remainingReviewCount} review`
            : `${authorWarningCount} warning`;
    }

    if (reviewCount > 0) {
        return `${reviewCount} review`;
    }

    if (pendingCheckLabel) {
        return pendingCheckLabel;
    }

    const total = apiCount + nestedCount + authorCount;
    return total > 0 ? `${total} listed` : "None listed";
}

export function shouldOfferDetailDescriptionToggle(description: string, source?: string): boolean {
    const normalized = normalizeNexusMarkup(source);
    const structuralWeight =
        (normalized.match(/\[\*\]/g)?.length ?? 0) +
        (normalized.match(
            /\[(?:img|quote|code|spoiler|heading|h[1-6]|hr|youtube|video|table|tr|olist|indent|columns|cols|tabs|note|info|warning|important|tip)\b/gi
        )?.length ?? 0) *
            2;
    return description.length > 900 || description.split("\n").length > 12 || structuralWeight >= 8;
}
