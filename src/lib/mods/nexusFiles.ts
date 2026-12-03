import { formatSizeKb } from "../format";
import { type NexusModFile, pickRecommendedNexusFile } from "./nexus";

export type NexusFileListFilter = "all" | "main" | "review" | "selected";

export function preferredNexusFileVersion(files: NexusModFile[]): string | undefined {
    const recommended = pickRecommendedNexusFile(files) ?? files[0];
    return recommended?.mod_version ?? recommended?.version;
}

export function fileVersionLabel(file: NexusModFile): string {
    return file.mod_version ?? file.version ?? "-";
}

function sortNexusFilesForDisplay(files: NexusModFile[], recommendedFileId: number | null): NexusModFile[] {
    return [...files].sort(
        (a, b) =>
            nexusFileDisplayRank(a, recommendedFileId) - nexusFileDisplayRank(b, recommendedFileId) ||
            (b.uploaded_timestamp ?? 0) - (a.uploaded_timestamp ?? 0) ||
            a.name.localeCompare(b.name)
    );
}

export function filterDisplayedNexusFiles(
    files: NexusModFile[],
    recommendedFileId: number | null,
    selectedId: number | null,
    filter: NexusFileListFilter
): NexusModFile[] {
    const sorted = sortNexusFilesForDisplay(files, recommendedFileId);

    switch (filter) {
        case "main":
            return sorted.filter(file => isMainNexusFileChoice(file, recommendedFileId));
        case "review":
            return sorted.filter(isReviewNexusFile);
        case "selected":
            return selectedId === null ? [] : sorted.filter(file => file.file_id === selectedId);
        default:
            return sorted;
    }
}

export function isMainNexusFileChoice(file: NexusModFile, recommendedFileId: number | null): boolean {
    return (
        !isReviewNexusFile(file) &&
        (file.file_id === recommendedFileId || file.is_primary || normalizedNexusFileCategory(file) === "main")
    );
}

export function describeFileListFilter(filter: NexusFileListFilter): string {
    switch (filter) {
        case "main":
            return "current main or recommended files";
        case "review":
            return "archived, old, or removed files";
        case "selected":
            return "the selected file";
        default:
            return "files";
    }
}

function nexusFileDisplayRank(file: NexusModFile, recommendedFileId: number | null): number {
    if (recommendedFileId !== null && file.file_id === recommendedFileId) {
        return 0;
    }

    const category = normalizedNexusFileCategory(file);
    if (file.is_primary || category === "main") {
        return 1;
    }

    if (category === "optional" || category === "miscellaneous") {
        return 2;
    }

    return isReviewNexusFile(file) ? 4 : 3;
}

function normalizedNexusFileCategory(file: NexusModFile): string {
    return (file.category_name ?? "unknown").trim().toLowerCase();
}

export function isReviewNexusFile(file: NexusModFile): boolean {
    return /^(archived|old_version|removed)$/i.test(normalizedNexusFileCategory(file));
}

export function fileChoiceCategoryLabel(file: NexusModFile): string {
    return (file.category_name ?? "file").replace(/_/g, " ");
}

export function fileChoiceBadge(file: NexusModFile, recommendedFileId: number | null): string {
    if (recommendedFileId !== null && file.file_id === recommendedFileId) {
        return "Recommended";
    }

    if (isReviewNexusFile(file)) {
        return "Review";
    }

    const category = normalizedNexusFileCategory(file);
    if (file.is_primary) {
        return "Primary";
    }

    if (category === "main") {
        return "Main";
    }

    return "";
}

export function describeFileChoiceReadiness(
    fileCount: number,
    recommendedCount: number,
    reviewCount: number,
    loading: boolean
): string {
    if (fileCount === 0) {
        return loading ? "Loading files" : "No files returned";
    }

    const parts = [`${fileCount} total`];
    if (recommendedCount > 0) {
        parts.push(`${recommendedCount} main`);
    }

    if (reviewCount > 0) {
        parts.push(`${reviewCount} review`);
    }

    return parts.join(" · ");
}

export function describeSelectedFileReadiness(
    file: NexusModFile | null,
    recommendedFileId: number | null,
    fileCount: number
): string {
    if (!file) {
        return fileCount > 0 ? "Choose a file" : "No file selected";
    }

    const badge = fileChoiceBadge(file, recommendedFileId);
    const review = isReviewNexusFile(file) ? "Review" : "Ready";
    return [badge, fileChoiceCategoryLabel(file), `v${fileVersionLabel(file)}`, formatSizeKb(file.size), review]
        .filter(Boolean)
        .join(" · ");
}

export function describeFileReviewReadiness(fileCount: number, reviewCount: number): string {
    if (fileCount === 0) {
        return "No review files";
    }

    if (reviewCount === 0) {
        return "No archived/old files";
    }

    return `${reviewCount} archived/old`;
}
