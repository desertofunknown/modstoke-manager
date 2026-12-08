import { compareNumbers, compareText } from "../format";
import { describeInstallSource, type InstalledInventoryEntry } from "./modInventory";
import type { NexusMod } from "./nexus";
import {
    installedEntryMatchesTypeFilterValue,
    loaderTypeLabel,
    modUpdatedValue,
    nexusModMatchesCategoryFilter,
    nexusModMatchesTypeFilterValue,
    type CatalogMode,
    type FilterCountOption,
    type InstalledSortMode,
    type InstallFilter,
    type ModTypeFilter,
    type NexusSortMode
} from "./nexusCatalog";
import {
    hasInventoryUpdate,
    hasNexusUpdate,
    installedMatch,
    inventoryEntryNeedsEndorsement,
    inventoryNeedsAttention,
    isConflictedEntry,
    isNexusModTracked,
    nexusModNeedsEndorsement,
    nexusNeedsAttention,
    type NexusLibrary
} from "./nexusLibrary";

export const INSTALL_FILTERS: InstallFilter[] = [
    "all",
    "attention",
    "installed",
    "missing",
    "updates",
    "disabled",
    "vortex",
    "native",
    "manual",
    "tracked",
    "endorsements",
    "conflicts"
];

export const MOD_TYPE_FILTERS: ModTypeFilter[] = [
    "all",
    "bepinex-plugin",
    "redloader-mod",
    "redloader-library",
    "vortex",
    "native",
    "manual"
];

// What the filter row and the search box are set to.
export type CatalogFilters = {
    search: string;
    category: string;
    install: InstallFilter;
    modType: ModTypeFilter;
};

export function installFilterLabel(filter: InstallFilter): string {
    switch (filter) {
        case "attention":
            return "Needs attention";
        case "installed":
            return "Installed";
        case "missing":
            return "Not installed";
        case "updates":
            return "Updates";
        case "disabled":
            return "Disabled";
        case "vortex":
            return "Vortex";
        case "native":
            return "Modstoke";
        case "manual":
            return "Manual";
        case "tracked":
            return "Tracked";
        case "endorsements":
            return "Needs endorsement";
        case "conflicts":
            return "Conflicts";
        default:
            return "All installs";
    }
}

export function modTypeFilterLabel(filter: ModTypeFilter): string {
    switch (filter) {
        case "bepinex-plugin":
            return "BepInEx plugins";
        case "redloader-mod":
            return "RedLoader mods";
        case "redloader-library":
            return "RedLoader libraries";
        case "vortex":
            return "Vortex / Nexus";
        case "native":
            return "Modstoke";
        case "manual":
            return "Manual / local";
        default:
            return "All mod types";
    }
}

export function nexusSortLabel(sort: NexusSortMode): string {
    switch (sort) {
        case "updated":
            return "Updated";
        case "downloads":
            return "Downloads";
        case "endorsements":
            return "Endorsements";
        case "name":
            return "Name";
        case "version":
            return "Version";
        default:
            return "Attention";
    }
}

function matchesNexusSearch(mod: NexusMod, term: string): boolean {
    const search = term.trim().toLowerCase();

    return (
        !search ||
        [mod.name, mod.summary ?? "", mod.author ?? "", mod.uploaded_by ?? ""].some(value =>
            value.toLowerCase().includes(search)
        )
    );
}

function matchesInstalledSearch(entry: InstalledInventoryEntry, term: string): boolean {
    const search = term.trim().toLowerCase();

    return (
        !search ||
        [
            entry.name,
            entry.author ?? "",
            entry.version ?? "",
            entry.vortexPackage ?? "",
            entry.expectedLocation,
            entry.loaderType,
            loaderTypeLabel(entry),
            describeInstallSource(entry)
        ].some(value => value.toLowerCase().includes(search))
    );
}

function nexusModMatchesInstallFilter(
    library: NexusLibrary,
    mod: NexusMod,
    match: InstalledInventoryEntry | null,
    filter: InstallFilter
): boolean {
    switch (filter) {
        case "installed":
            return !!match;
        case "missing":
            return !match;
        case "updates":
            return hasNexusUpdate(library, mod);
        case "disabled":
            return !!match && !match.enabled;
        case "vortex":
        case "native":
        case "manual":
            return match?.installSource === filter;
        case "tracked":
            return isNexusModTracked(library, mod.mod_id);
        case "endorsements":
            return nexusModNeedsEndorsement(library, mod);
        case "conflicts":
            return isConflictedEntry(library, match);
        case "attention":
            return nexusNeedsAttention(library, mod);
        default:
            return true;
    }
}

function installedEntryMatchesInstallFilter(
    library: NexusLibrary,
    entry: InstalledInventoryEntry,
    filter: InstallFilter
): boolean {
    switch (filter) {
        case "vortex":
        case "native":
        case "manual":
            return entry.installSource === filter;
        case "updates":
            return hasInventoryUpdate(library, entry);
        case "disabled":
            return !entry.enabled;
        case "missing":
            return false;
        case "tracked":
            return isNexusModTracked(library, entry.nexusModId);
        case "endorsements":
            return inventoryEntryNeedsEndorsement(library, entry);
        case "conflicts":
            return isConflictedEntry(library, entry);
        case "attention":
            return inventoryNeedsAttention(library, entry);
        default:
            return true;
    }
}

export function matchesNexusFilters(library: NexusLibrary, mod: NexusMod, filters: CatalogFilters): boolean {
    const match = installedMatch(library, mod);
    return (
        matchesNexusSearch(mod, filters.search) &&
        nexusModMatchesCategoryFilter(mod, filters.category) &&
        nexusModMatchesTypeFilterValue(mod, match, filters.modType) &&
        nexusModMatchesInstallFilter(library, mod, match, filters.install)
    );
}

export function matchesInstalledFilters(
    library: NexusLibrary,
    entry: InstalledInventoryEntry,
    filters: CatalogFilters
): boolean {
    return (
        matchesInstalledSearch(entry, filters.search) &&
        installedEntryMatchesTypeFilterValue(entry, filters.modType) &&
        installedEntryMatchesInstallFilter(library, entry, filters.install)
    );
}

// Lower ranks sort first: conflicts, then updates, then disabled installs, then tracked mods not yet installed.
function nexusAttentionRank(library: NexusLibrary, mod: NexusMod): number {
    const match = installedMatch(library, mod);
    if (isConflictedEntry(library, match)) {
        return 0;
    }

    if (hasNexusUpdate(library, mod)) {
        return 1;
    }

    if (match && !match.enabled) {
        return 2;
    }

    if (!match && isNexusModTracked(library, mod.mod_id)) {
        return 3;
    }

    return match ? 4 : 5;
}

function installedAttentionRank(library: NexusLibrary, entry: InstalledInventoryEntry): number {
    if (isConflictedEntry(library, entry)) {
        return 0;
    }

    if (hasInventoryUpdate(library, entry)) {
        return 1;
    }

    if (!entry.enabled) {
        return 2;
    }

    return 3;
}

export function sortNexusMods(library: NexusLibrary, items: NexusMod[], sort: NexusSortMode): NexusMod[] {
    return [...items].sort((left, right) => {
        switch (sort) {
            case "updated":
                return (
                    compareNumbers(modUpdatedValue(right), modUpdatedValue(left)) || compareText(left.name, right.name)
                );
            case "downloads":
                return compareNumbers(right.mod_downloads, left.mod_downloads) || compareText(left.name, right.name);
            case "endorsements":
                return (
                    compareNumbers(right.endorsement_count, left.endorsement_count) ||
                    compareText(left.name, right.name)
                );
            case "name":
                return compareText(left.name, right.name);
            case "version":
                return compareText(left.version ?? "", right.version ?? "") || compareText(left.name, right.name);
            default:
                return (
                    compareNumbers(nexusAttentionRank(library, left), nexusAttentionRank(library, right)) ||
                    compareNumbers(modUpdatedValue(right), modUpdatedValue(left)) ||
                    compareText(left.name, right.name)
                );
        }
    });
}

export function sortInstalledEntries(
    library: NexusLibrary,
    items: InstalledInventoryEntry[],
    sort: InstalledSortMode
): InstalledInventoryEntry[] {
    return [...items].sort((left, right) => {
        switch (sort) {
            case "name":
                return compareText(left.name, right.name);
            case "source":
                return compareText(left.installSource, right.installSource) || compareText(left.name, right.name);
            case "location":
                return compareText(left.expectedLocation, right.expectedLocation) || compareText(left.name, right.name);
            case "state":
                return (
                    compareNumbers(Number(right.enabled), Number(left.enabled)) || compareText(left.name, right.name)
                );
            case "version":
                return compareText(left.version ?? "", right.version ?? "") || compareText(left.name, right.name);
            default:
                return (
                    compareNumbers(installedAttentionRank(library, left), installedAttentionRank(library, right)) ||
                    compareText(left.name, right.name)
                );
        }
    });
}

function countedOption<T extends string>(value: T, label: string, count: number): FilterCountOption<T> {
    return { count, label: `${label} (${count})`, value };
}

// Each filter's options count what would be listed if that option were picked with the other filters as they are.
export function buildNexusCategoryFilterOptions(
    library: NexusLibrary,
    filters: CatalogFilters,
    mode: CatalogMode,
    categories: string[]
): FilterCountOption[] {
    const baseMods = library.mods.filter(mod => {
        const match = installedMatch(library, mod);
        return (
            matchesNexusSearch(mod, filters.search) &&
            nexusModMatchesInstallFilter(library, mod, match, filters.install) &&
            nexusModMatchesTypeFilterValue(mod, match, filters.modType)
        );
    });

    return [
        countedOption("all", mode === "installed" ? "All categories (online)" : "All categories", baseMods.length),
        ...categories.map(category =>
            countedOption(
                category,
                category,
                baseMods.filter(mod => nexusModMatchesCategoryFilter(mod, category)).length
            )
        )
    ];
}

export function buildInstallFilterOptions(
    library: NexusLibrary,
    filters: CatalogFilters,
    mode: CatalogMode
): FilterCountOption<InstallFilter>[] {
    if (mode === "installed") {
        const baseEntries = library.inventory.filter(
            entry =>
                matchesInstalledSearch(entry, filters.search) &&
                installedEntryMatchesTypeFilterValue(entry, filters.modType)
        );
        return INSTALL_FILTERS.map(filter =>
            countedOption(
                filter,
                installFilterLabel(filter),
                baseEntries.filter(entry => installedEntryMatchesInstallFilter(library, entry, filter)).length
            )
        );
    }

    const baseMods = library.mods
        .map(mod => ({ mod, match: installedMatch(library, mod) }))
        .filter(
            ({ mod, match }) =>
                matchesNexusSearch(mod, filters.search) &&
                nexusModMatchesCategoryFilter(mod, filters.category) &&
                nexusModMatchesTypeFilterValue(mod, match, filters.modType)
        );

    return INSTALL_FILTERS.map(filter =>
        countedOption(
            filter,
            installFilterLabel(filter),
            baseMods.filter(({ mod, match }) => nexusModMatchesInstallFilter(library, mod, match, filter)).length
        )
    );
}

export function buildModTypeFilterOptions(
    library: NexusLibrary,
    filters: CatalogFilters,
    mode: CatalogMode
): FilterCountOption<ModTypeFilter>[] {
    if (mode === "installed") {
        const baseEntries = library.inventory.filter(
            entry =>
                matchesInstalledSearch(entry, filters.search) &&
                installedEntryMatchesInstallFilter(library, entry, filters.install)
        );
        return MOD_TYPE_FILTERS.map(filter =>
            countedOption(
                filter,
                modTypeFilterLabel(filter),
                baseEntries.filter(entry => installedEntryMatchesTypeFilterValue(entry, filter)).length
            )
        );
    }

    const baseMods = library.mods
        .map(mod => ({ mod, match: installedMatch(library, mod) }))
        .filter(
            ({ mod, match }) =>
                matchesNexusSearch(mod, filters.search) &&
                nexusModMatchesCategoryFilter(mod, filters.category) &&
                nexusModMatchesInstallFilter(library, mod, match, filters.install)
        );

    return MOD_TYPE_FILTERS.map(filter =>
        countedOption(
            filter,
            modTypeFilterLabel(filter),
            baseMods.filter(({ mod, match }) => nexusModMatchesTypeFilterValue(mod, match, filter)).length
        )
    );
}
