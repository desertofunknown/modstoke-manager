import { describeInstallSource, findMatchingInstall, type InstalledInventoryEntry } from "./modInventory";
import type { NexusEndorsement, NexusMod, NexusTrackedMod } from "./nexus";
import { loaderTypeLabel } from "./nexusCatalog";
import { inventoryEntryKey, numericNexusId, type LocalConflict } from "./nexusConflicts";
import { updateVerdictForVersions, type UpdateVerdict } from "./nexusVersions";

// What the Nexus page knows at one moment: the loaded catalog, the game folder and the account's lists.
export type NexusLibrary = {
    mods: NexusMod[];
    // Mods whose full details were fetched, by Nexus id. Newer than the catalog row when both exist.
    details: Record<number, NexusMod>;
    inventory: InstalledInventoryEntry[];
    conflicts: LocalConflict[];
    conflictKeys: Set<string>;
    tracked: NexusTrackedMod[];
    endorsements: NexusEndorsement[];
    endorsementsLoaded: boolean;
};

export function installedMatch(library: NexusLibrary, mod: NexusMod): InstalledInventoryEntry | null {
    return findMatchingInstall(library.inventory, mod.name, mod.mod_id);
}

export function isConflictedEntry(library: NexusLibrary, entry: InstalledInventoryEntry | null | undefined): boolean {
    return !!entry && library.conflictKeys.has(inventoryEntryKey(entry));
}

export function conflictForEntry(
    library: NexusLibrary,
    entry: InstalledInventoryEntry | null | undefined
): LocalConflict | null {
    if (!entry) {
        return null;
    }

    const key = inventoryEntryKey(entry);
    return (
        library.conflicts.find(conflict =>
            conflict.entries.some(conflictEntry => inventoryEntryKey(conflictEntry) === key)
        ) ?? null
    );
}

export function isNexusModEndorsed(library: NexusLibrary, modIdValue?: number | string | null): boolean {
    const modId = numericNexusId(modIdValue);
    if (!modId) {
        return false;
    }

    return library.endorsements.some(endorsement => {
        const status = endorsement.status?.toLowerCase() ?? "";
        return endorsement.mod_id === modId && !/abstain|unendors/.test(status);
    });
}

export function isNexusModTracked(library: NexusLibrary, modIdValue?: number | string | null): boolean {
    const modId = numericNexusId(modIdValue);
    if (!modId) {
        return false;
    }

    return library.tracked.some(tracked => tracked.mod_id === modId);
}

export function inventoryHasNexusModId(library: NexusLibrary, modId: number | string | null | undefined): boolean {
    const normalizedModId = numericNexusId(modId);
    return !!normalizedModId && library.inventory.some(entry => numericNexusId(entry.nexusModId) === normalizedModId);
}

export function findOnlineModForEntry(library: NexusLibrary, entry: InstalledInventoryEntry): NexusMod | null {
    const entryNexusId = numericNexusId(entry.nexusModId);
    if (entryNexusId) {
        return library.details[entryNexusId] ?? library.mods.find(mod => mod.mod_id === entryNexusId) ?? null;
    }

    return library.mods.find(mod => findMatchingInstall([entry], mod.name, mod.mod_id) !== null) ?? null;
}

// The Nexus mod behind an installed entry. An entry with a Nexus id but no loaded row gets a stand-in
// built from what the game folder says, so its detail window can still open.
export function nexusModForInstalledEntry(library: NexusLibrary, entry: InstalledInventoryEntry): NexusMod | null {
    const modId = numericNexusId(entry.nexusModId);
    if (!modId) {
        return null;
    }

    return (
        findOnlineModForEntry(library, entry) ?? {
            mod_id: modId,
            name: entry.name,
            version: entry.version,
            author: entry.author,
            category_name: "Installed",
            loader_type: loaderTypeLabel(entry),
            summary: `${describeInstallSource(entry)} package detected in ${entry.expectedLocation}.`
        }
    );
}

export function nexusUpdateVerdict(
    library: NexusLibrary,
    mod: NexusMod,
    match: InstalledInventoryEntry | null = installedMatch(library, mod)
): UpdateVerdict {
    if (!match) {
        return isNexusModTracked(library, mod.mod_id)
            ? {
                  label: "Tracked",
                  tone: "tracked",
                  isUpdate: false,
                  needsReview: false,
                  reason: "Tracked on Nexus but not installed in this game folder."
              }
            : {
                  label: "Not installed",
                  tone: "neutral",
                  isUpdate: false,
                  needsReview: false,
                  reason: "No matching local install was detected."
              };
    }

    return updateVerdictForVersions(match.version, mod.version);
}

export function inventoryUpdateVerdict(library: NexusLibrary, entry: InstalledInventoryEntry): UpdateVerdict {
    const onlineMod = findOnlineModForEntry(library, entry);
    if (!onlineMod) {
        return entry.installSource === "vortex"
            ? {
                  label: "Refresh Nexus",
                  tone: "review",
                  isUpdate: false,
                  needsReview: true,
                  reason: "This Vortex-managed install has no loaded Nexus catalog match yet."
              }
            : {
                  label: "Local only",
                  tone: "neutral",
                  isUpdate: false,
                  needsReview: false,
                  reason: "No Nexus catalog match was found for this local package."
              };
    }

    return updateVerdictForVersions(entry.version, onlineMod.version);
}

export function hasNexusUpdate(library: NexusLibrary, mod: NexusMod): boolean {
    return nexusUpdateVerdict(library, mod).isUpdate;
}

export function hasInventoryUpdate(library: NexusLibrary, entry: InstalledInventoryEntry): boolean {
    return inventoryUpdateVerdict(library, entry).isUpdate;
}

export function nexusNeedsAttention(library: NexusLibrary, mod: NexusMod): boolean {
    const match = installedMatch(library, mod);
    return (
        hasNexusUpdate(library, mod) ||
        isConflictedEntry(library, match) ||
        (!!match && !match.enabled) ||
        (!match && isNexusModTracked(library, mod.mod_id))
    );
}

export function inventoryNeedsAttention(library: NexusLibrary, entry: InstalledInventoryEntry): boolean {
    return hasInventoryUpdate(library, entry) || isConflictedEntry(library, entry) || !entry.enabled;
}

export function inventoryEntryNeedsEndorsement(library: NexusLibrary, entry: InstalledInventoryEntry): boolean {
    if (!library.endorsementsLoaded) {
        return false;
    }

    const modId = numericNexusId(entry.nexusModId);
    return !!modId && !isNexusModEndorsed(library, modId);
}

export function nexusModNeedsEndorsement(library: NexusLibrary, mod: NexusMod): boolean {
    const match = installedMatch(library, mod);
    return !!match && inventoryEntryNeedsEndorsement(library, match);
}

export function vortexActionLabel(library: NexusLibrary, mod: NexusMod): string {
    const match = installedMatch(library, mod);
    if (!match) {
        return "Install with Vortex";
    }

    if (match.installSource === "vortex") {
        return nexusUpdateVerdict(library, mod, match).isUpdate ? "Update in Vortex" : "Reinstall in Vortex";
    }

    return "Get Vortex File";
}
