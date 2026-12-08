import { formatCatalogLoadedAt, formatCount } from "../format";
import { NEXUS_CACHE_TTL_MINUTES, type NexusView } from "./nexus";
import { viewLabel, type CatalogMode } from "./nexusCatalog";
import { installFilterLabel, modTypeFilterLabel, type CatalogFilters } from "./nexusFilters";

export type EmptyListText = {
    title: string;
    detail: string;
    chips: string[];
};

function truncateChipValue(value: string): string {
    return value.length > 36 ? `${value.slice(0, 33)}...` : value;
}

function listChoiceChips(mode: CatalogMode, view: NexusView, filters: CatalogFilters, sortLabel: string): string[] {
    const isOnline = mode === "online";
    const chips: string[] = [isOnline ? "Mode: Online Nexus" : "Mode: Installed inventory"];

    if (isOnline) {
        chips.push(`Feed: ${viewLabel(view)}`);
    }

    const search = filters.search.trim();
    if (search) {
        chips.push(`Search: ${truncateChipValue(search)}`);
    }

    if (isOnline && filters.category !== "all") {
        chips.push(`Category: ${filters.category}`);
    }

    if (filters.install !== "all") {
        chips.push(`Install: ${installFilterLabel(filters.install)}`);
    }

    if (filters.modType !== "all") {
        chips.push(`Type: ${modTypeFilterLabel(filters.modType)}`);
    }

    chips.push(`Sort: ${sortLabel}`);
    return chips;
}

// What the list says when it has no rows to show. The title and detail are empty while rows are visible.
export function describeEmptyList(input: {
    mode: CatalogMode;
    view: NexusView;
    filters: CatalogFilters;
    sortLabel: string;
    loadedCount: number;
    visibleCount: number;
    hasActiveFilters: boolean;
    catalogFailed: boolean;
}): EmptyListText {
    const { view, loadedCount } = input;
    const isOnline = input.mode === "online";
    const chips = listChoiceChips(input.mode, view, input.filters, input.sortLabel);

    if (input.visibleCount > 0) {
        return { title: "", detail: "", chips };
    }

    if (isOnline && input.catalogFailed && loadedCount === 0) {
        return {
            title: "Nexus catalog unavailable",
            detail: `The ${viewLabel(view)} feed could not be loaded. Retry above or choose another feed.`,
            chips
        };
    }

    if (input.hasActiveFilters && loadedCount > 0) {
        return {
            title: isOnline ? "No Nexus mods match these filters" : "No installed mods match these filters",
            detail: `${formatCount(loadedCount)} ${isOnline ? "catalog" : "installed"} ${loadedCount === 1 ? "row is" : "rows are"} loaded, but the active filters hide every result. Clear filters or adjust the chips below.`,
            chips
        };
    }

    if (!isOnline) {
        return {
            title: "No installed mods detected",
            detail: "Refresh inventory after installing with Vortex, the native store, or a manual local package.",
            chips
        };
    }

    return {
        title: "No Nexus catalog rows loaded",
        detail:
            view === "all"
                ? "The official Nexus catalog sync and local cache do not have visible Sons Of The Forest rows yet. Refresh the catalog after connecting Nexus, or choose a narrower feed."
                : `The ${viewLabel(view)} feed for Online Nexus did not return visible rows yet. Refresh the catalog or choose another feed.`,
        chips
    };
}

// The short note beside the list's counts in the page header.
export function describeListSummary(input: {
    mode: CatalogMode;
    filters: CatalogFilters;
    attentionCount: number;
    sharedSearch: boolean;
    vortexCount: number;
    nativeCount: number;
    manualCount: number;
    trackedCount: number;
}): string {
    const { mode, filters } = input;
    if (input.attentionCount > 0) {
        return `${input.attentionCount} need attention`;
    }

    if (filters.install !== "all" || filters.modType !== "all") {
        return "Source filters active";
    }

    if (mode === "online" && filters.category !== "all") {
        return "Category filter active";
    }

    if (filters.search.trim().length > 0) {
        return input.sharedSearch ? "Shared search" : "Search active";
    }

    if (mode === "installed") {
        return `${input.vortexCount} Vortex / ${input.nativeCount} native / ${input.manualCount} manual`;
    }

    return input.trackedCount > 0 ? `${input.trackedCount} tracked` : "Known Nexus catalog";
}

// The line under the filters saying how fresh the catalog is and where it came from.
export function describeCatalogCache(input: {
    savedCount: number;
    refreshedCount: number;
    usedLocalFallback: boolean;
    loadedAt: number | null;
    savedAt: number | null;
}): string {
    const parts = [
        `Official metadata cached for ${NEXUS_CACHE_TTL_MINUTES} minutes. Account snapshots expire after 24 hours; use Refresh to sync.`
    ];

    if (input.savedCount > 0) {
        parts.push(`${formatCount(input.savedCount)} saved for this account.`);
    }

    if (input.refreshedCount > 0) {
        parts.push(`${formatCount(input.refreshedCount)} refreshed from Nexus.`);
    }

    if (input.usedLocalFallback) {
        parts.push("Using local catalog fallback.");
    }

    if (input.loadedAt) {
        parts.push(formatCatalogLoadedAt(input.loadedAt));
    } else if (input.savedAt) {
        parts.push(
            `Remembered ${new Date(input.savedAt).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })}.`
        );
    }

    return parts.join(" ");
}
