import type { InstalledInventoryEntry } from "./modInventory";
import type { NexusCategory, NexusCategorySource, NexusMod, NexusModChangelog, NexusModFile, NexusView } from "./nexus";
import { nexusRichTextImageUrls, uniquePreviewUrls } from "./nexusRichText";
import type { UpdateTone } from "./nexusVersions";

export type ModTypeFilter =
    "all" | "bepinex-plugin" | "redloader-mod" | "redloader-library" | "vortex" | "native" | "manual";
export type InstalledSortMode = "attention" | "name" | "source" | "location" | "state" | "version";

export function cacheableNexusCatalogMod(mod: NexusMod): NexusMod {
    const imageUrls = uniquePreviewUrls([...(mod.image_urls ?? []), mod.picture_url]).slice(0, 12);

    return {
        mod_id: Number(mod.mod_id) || 0,
        name: mod.name ?? `Nexus Mod #${mod.mod_id}`,
        summary: mod.summary,
        version: mod.version,
        author: mod.author,
        uploaded_by: mod.uploaded_by,
        picture_url: mod.picture_url ?? imageUrls[0],
        image_urls: imageUrls,
        category_id: mod.category_id,
        category_name: mod.category_name,
        category_source: mod.category_source,
        endorsement_count: mod.endorsement_count,
        mod_downloads: mod.mod_downloads,
        mod_unique_downloads: mod.mod_unique_downloads,
        created_timestamp: mod.created_timestamp,
        updated_timestamp: mod.updated_timestamp,
        created_time: mod.created_time,
        updated_time: mod.updated_time,
        loader_type: mod.loader_type
    };
}

export function catalogPreviewUrlsFromLoadedDetails(
    details: NexusMod,
    file: NexusModFile | null,
    changelogs: NexusModChangelog[]
): string[] {
    const richTextSources = [
        details.description,
        file?.description,
        file?.changelog_html,
        ...changelogs.map(changelog => changelog.changes)
    ];
    return uniquePreviewUrls([
        ...(details.image_urls ?? []),
        details.picture_url,
        ...richTextSources.flatMap(source => nexusRichTextImageUrls(source))
    ]);
}

export function previewUrlListsEqual(left: string[], right: string[]): boolean {
    return left.length === right.length && left.every((value, index) => value === right[index]);
}

export function modUpdatedValue(mod: NexusMod): number {
    if (mod.updated_timestamp) {
        return mod.updated_timestamp;
    }

    const parsed = mod.updated_time ? Date.parse(mod.updated_time) : Number.NaN;
    return Number.isFinite(parsed) ? parsed / 1000 : 0;
}

export function buildNexusCategoryOptions(categories: NexusCategory[], loadedMods: NexusMod[]): string[] {
    const ordered = categories
        .map(category => category.name)
        .filter(
            (name, index, names) =>
                name && names.findIndex(candidate => nexusCategoryKey(candidate) === nexusCategoryKey(name)) === index
        );
    const orderedNames = new Set(ordered.map(name => nexusCategoryKey(name)));
    const extra = Array.from(
        new Set(
            loadedMods
                .map(mod => mod.category_name)
                .filter((name): name is string => !!name && !orderedNames.has(nexusCategoryKey(name)))
        )
    ).sort((left, right) => left.localeCompare(right));

    return [...ordered, ...extra];
}

export function installedSortLabel(sort: InstalledSortMode): string {
    switch (sort) {
        case "name":
            return "Name";
        case "source":
            return "Source";
        case "location":
            return "Location";
        case "state":
            return "State";
        case "version":
            return "Version";
        default:
            return "Attention";
    }
}

function nexusCategoryKey(category: string | undefined): string {
    return (category ?? "").trim().replace(/\s+/g, " ").toLowerCase();
}

export function nexusCategorySourceBadge(source: NexusCategorySource | undefined): string | null {
    switch (source) {
        case "local":
            return "taxonomy";
        case "inferred":
            return "inferred";
        default:
            return null;
    }
}

export function nexusCategorySourceTitle(mod: NexusMod | null | undefined): string {
    const category = mod?.category_name ?? "Nexus";
    switch (mod?.category_source) {
        case "api":
            return `${category} category from Nexus game metadata.`;
        case "local":
            return `${category} category from the local Sons Of The Forest taxonomy cache.`;
        case "inferred":
            return `${category} category inferred from API-provided mod text because the feed omitted category data.`;
        default:
            return `${category} category.`;
    }
}

export function nexusModMatchesCategoryFilter(mod: NexusMod, category: string): boolean {
    return category === "all" || nexusCategoryKey(mod.category_name) === nexusCategoryKey(category);
}

export function nexusModMatchesTypeFilterValue(
    mod: NexusMod,
    match: InstalledInventoryEntry | null,
    filter: ModTypeFilter
): boolean {
    if (filter === "all") {
        return true;
    }

    if (filter === "vortex" || filter === "native" || filter === "manual") {
        return match?.installSource === filter;
    }

    if (match) {
        return match.loaderType === filter;
    }

    const text = [mod.loader_type, mod.category_name, mod.name, mod.summary, mod.description]
        .filter(Boolean)
        .join(" ")
        .toLowerCase();

    switch (filter) {
        case "bepinex-plugin":
            return /\b(bepinex|plugin|plugins)\b/.test(text);
        case "redloader-library":
            return /\b(redloader|red loader)\b/.test(text) && /\b(library|libraries|lib|libs)\b/.test(text);
        case "redloader-mod":
            return /\b(redloader|red loader)\b/.test(text) && !/\b(library|libraries|lib|libs)\b/.test(text);
        default:
            return true;
    }
}

export function installedEntryMatchesTypeFilterValue(entry: InstalledInventoryEntry, filter: ModTypeFilter): boolean {
    switch (filter) {
        case "all":
            return true;
        case "vortex":
        case "native":
        case "manual":
            return entry.installSource === filter;
        default:
            return entry.loaderType === filter;
    }
}

export function loaderTypeLabel(entry: InstalledInventoryEntry): string {
    switch (entry.loaderType) {
        case "bepinex-plugin":
            return "BepInEx plugin";
        case "redloader-library":
            return "RedLoader library";
        default:
            return "RedLoader mod";
    }
}

export type InstallFilter =
    | "all"
    | "attention"
    | "installed"
    | "missing"
    | "updates"
    | "disabled"
    | "vortex"
    | "native"
    | "manual"
    | "tracked"
    | "endorsements"
    | "conflicts";
export type NexusSortMode = "attention" | "updated" | "downloads" | "endorsements" | "name" | "version";

export type FilterCountOption<T extends string = string> = {
    count: number;
    label: string;
    value: T;
};

// One "label value" pair in a mod card's line of facts.
export type CardFact = {
    label: string;
    value: string;
    tone?: UpdateTone;
    title?: string;
};

// Whether the Nexus page lists the online catalog or what is installed.
export type CatalogMode = "online" | "installed";

export function viewLabel(view: NexusView): string {
    switch (view) {
        case "all":
            return "All";
        case "latest_added":
            return "Latest";
        case "latest_updated":
            return "Updated";
        default:
            return "Trending";
    }
}
