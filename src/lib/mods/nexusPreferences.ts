import type { CatalogMode, InstalledSortMode, InstallFilter, ModTypeFilter, NexusSortMode } from "./nexusCatalog";
import { INSTALL_FILTERS, MOD_TYPE_FILTERS } from "./nexusFilters";

const STORAGE_KEY = "openacai-nexus-ui-preferences";
const CATALOG_MODES: CatalogMode[] = ["online", "installed"];
const NEXUS_SORT_MODES: NexusSortMode[] = ["attention", "updated", "downloads", "endorsements", "name", "version"];
const INSTALLED_SORT_MODES: InstalledSortMode[] = ["attention", "name", "source", "location", "state", "version"];

// The Nexus page's list choices, remembered between visits.
export type NexusUiPreferences = {
    catalogMode: CatalogMode;
    nexusSearchTerm: string;
    selectedNexusCategory: string;
    selectedInstallFilter: InstallFilter;
    selectedModTypeFilter: ModTypeFilter;
    selectedNexusSort: NexusSortMode;
    selectedInstalledSort: InstalledSortMode;
};

function validOption<T extends string>(value: unknown, options: T[], fallback: T): T {
    return typeof value === "string" && options.includes(value as T) ? (value as T) : fallback;
}

// Reads the saved choices. A choice that is missing or no longer offered keeps its value from `current`.
export function readNexusUiPreferences(current: NexusUiPreferences): NexusUiPreferences {
    try {
        const parsed = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "null") as Partial<NexusUiPreferences> | null;
        if (!parsed || typeof parsed !== "object") {
            return current;
        }

        return {
            catalogMode: validOption(parsed.catalogMode, CATALOG_MODES, current.catalogMode),
            nexusSearchTerm: typeof parsed.nexusSearchTerm === "string" ? parsed.nexusSearchTerm : "",
            selectedNexusCategory:
                typeof parsed.selectedNexusCategory === "string" ? parsed.selectedNexusCategory : "all",
            selectedInstallFilter: validOption(
                parsed.selectedInstallFilter,
                INSTALL_FILTERS,
                current.selectedInstallFilter
            ),
            selectedModTypeFilter: validOption(
                parsed.selectedModTypeFilter,
                MOD_TYPE_FILTERS,
                current.selectedModTypeFilter
            ),
            selectedNexusSort: validOption(parsed.selectedNexusSort, NEXUS_SORT_MODES, current.selectedNexusSort),
            selectedInstalledSort: validOption(
                parsed.selectedInstalledSort,
                INSTALLED_SORT_MODES,
                current.selectedInstalledSort
            )
        };
    } catch {
        localStorage.removeItem(STORAGE_KEY);
        return current;
    }
}

export function writeNexusUiPreferences(preferences: NexusUiPreferences): void {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(preferences));
}
