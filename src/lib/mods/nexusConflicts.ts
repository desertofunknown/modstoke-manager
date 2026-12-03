import { describeInstallSource, type InstalledInventoryEntry, normalizeMatchKey } from "./modInventory";

export type LocalConflict = {
    key: string;
    label: string;
    entries: InstalledInventoryEntry[];
};

export function numericNexusId(value?: number | string | null): number | null {
    if (typeof value === "number" && Number.isFinite(value) && value > 0) {
        return value;
    }

    if (typeof value === "string") {
        const parsed = Number(value.trim());
        return Number.isFinite(parsed) && parsed > 0 ? parsed : null;
    }

    return null;
}

export function findLocalConflicts(entries: InstalledInventoryEntry[]): LocalConflict[] {
    const groups = new Map<string, InstalledInventoryEntry[]>();

    for (const entry of entries) {
        for (const key of conflictCandidateKeys(entry)) {
            groups.set(key, [...(groups.get(key) ?? []), entry]);
        }
    }

    const seenGroups = new Set<string>();
    const conflicts: LocalConflict[] = [];

    for (const [key, groupedEntries] of groups) {
        const uniqueEntries = uniqueInventoryEntries(groupedEntries);
        if (uniqueEntries.length < 2) {
            continue;
        }

        const distinctInstallTargets = new Set(uniqueEntries.map(conflictInstallTarget));
        if (distinctInstallTargets.size < 2) {
            continue;
        }

        const signature = uniqueEntries.map(inventoryEntryKey).sort().join("||");
        if (seenGroups.has(signature)) {
            continue;
        }

        seenGroups.add(signature);
        conflicts.push({
            key,
            label: conflictLabel(key, uniqueEntries),
            entries: uniqueEntries
        });
    }

    return conflicts.sort((left, right) => left.label.localeCompare(right.label));
}

function conflictCandidateKeys(entry: InstalledInventoryEntry): string[] {
    const keys: string[] = [];
    const nexusId = numericNexusId(entry.nexusModId);
    if (nexusId) {
        keys.push(`nexus:${nexusId}`);
    }

    const nameKey = normalizeMatchKey(entry.name);
    if (nameKey.length >= 4) {
        keys.push(`name:${nameKey}`);
    }

    const idKey = normalizeMatchKey(entry.id);
    if (idKey.length >= 4 && idKey !== nameKey) {
        keys.push(`id:${idKey}`);
    }

    const packageKey = normalizeMatchKey(entry.vortexPackage);
    if (packageKey.length >= 4 && packageKey !== nameKey && packageKey !== idKey) {
        keys.push(`package:${packageKey}`);
    }

    return keys;
}

function uniqueInventoryEntries(entries: InstalledInventoryEntry[]): InstalledInventoryEntry[] {
    const seen = new Set<string>();
    return entries.filter(entry => {
        const key = inventoryEntryKey(entry);
        if (seen.has(key)) {
            return false;
        }

        seen.add(key);
        return true;
    });
}

export function inventoryEntryKey(entry: InstalledInventoryEntry): string {
    return [
        entry.installSource,
        entry.expectedLocation,
        entry.nexusModId ?? "",
        entry.packagePath ?? "",
        entry.assemblyPath ?? "",
        entry.vortexPackage ?? "",
        entry.id,
        entry.name
    ].join("|");
}

function conflictInstallTarget(entry: InstalledInventoryEntry): string {
    return [
        entry.installSource,
        entry.expectedLocation,
        entry.packagePath ?? entry.assemblyPath ?? entry.vortexPackage ?? entry.id
    ].join("|");
}

function conflictLabel(key: string, entries: InstalledInventoryEntry[]): string {
    const displayName =
        entries
            .map(entry => entry.name)
            .sort((left, right) => left.length - right.length || left.localeCompare(right))[0] ?? "Duplicate mod";

    if (key.startsWith("nexus:")) {
        return `${displayName} (${key.replace("nexus:", "Nexus #")})`;
    }

    return displayName;
}

export function conflictGroupSummary(conflict: LocalConflict): string {
    const sources = Array.from(new Set(conflict.entries.map(describeInstallSource))).join(" / ");
    const locations = Array.from(new Set(conflict.entries.map(entry => entry.expectedLocation))).join(" / ");
    return `${conflict.entries.length} installs · ${sources} · ${locations}`;
}

export function conflictEntryPath(entry: InstalledInventoryEntry): string {
    return entry.packagePath ?? entry.assemblyPath ?? entry.vortexPackage ?? entry.id;
}
