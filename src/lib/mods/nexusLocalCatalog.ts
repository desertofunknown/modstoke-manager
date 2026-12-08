import type { NexusMod } from "./nexus";
import { cacheableNexusCatalogMod } from "./nexusCatalog";

const STORAGE_KEY = "openacai-nexus-sotf-catalog-v1";
const SCHEMA = 2;
const MAX_MODS = 5000;
const MAX_AGE_MS = 24 * 60 * 60 * 1000;

// The last full catalog an account loaded, kept in the browser store so the list is not empty before Nexus answers.
export type NexusLocalCatalogCache = {
    schema: number;
    updatedAt: number;
    ownerId: number;
    mods: NexusMod[];
};

export function discardLocalCatalog(): void {
    localStorage.removeItem(STORAGE_KEY);
}

// Returns the saved catalog if it belongs to this account and is still good. Anything else is thrown away.
export function readLocalCatalog(ownerId: number | null): NexusLocalCatalogCache | null {
    try {
        const parsed = JSON.parse(
            localStorage.getItem(STORAGE_KEY) ?? "null"
        ) as Partial<NexusLocalCatalogCache> | null;
        const now = Date.now();
        if (
            !ownerId ||
            !parsed ||
            parsed.schema !== SCHEMA ||
            parsed.ownerId !== ownerId ||
            typeof parsed.updatedAt !== "number" ||
            !Number.isFinite(parsed.updatedAt) ||
            parsed.updatedAt > now ||
            now - parsed.updatedAt >= MAX_AGE_MS ||
            !Array.isArray(parsed.mods) ||
            parsed.mods.length > MAX_MODS ||
            parsed.mods.some(
                mod => !mod || !Number.isSafeInteger(mod.mod_id) || mod.mod_id <= 0 || typeof mod.name !== "string"
            ) ||
            new Set(parsed.mods.map(mod => mod.mod_id)).size !== parsed.mods.length
        ) {
            discardLocalCatalog();
            return null;
        }

        return {
            schema: SCHEMA,
            ownerId,
            updatedAt: parsed.updatedAt,
            mods: parsed.mods.map(cacheableNexusCatalogMod)
        };
    } catch {
        discardLocalCatalog();
        return null;
    }
}

// Saves the catalog for this account and returns what was stored, or null if it could not be kept.
export function saveLocalCatalog(ownerId: number | null, rows: NexusMod[]): NexusLocalCatalogCache | null {
    if (!ownerId || rows.length > MAX_MODS) {
        discardLocalCatalog();
        return null;
    }

    const cache: NexusLocalCatalogCache = {
        schema: SCHEMA,
        ownerId,
        updatedAt: Date.now(),
        mods: rows.map(cacheableNexusCatalogMod)
    };

    try {
        localStorage.setItem(STORAGE_KEY, JSON.stringify(cache));
        return cache;
    } catch (error) {
        discardLocalCatalog();
        console.warn("Failed to persist Nexus catalog cache", error);
        return null;
    }
}
