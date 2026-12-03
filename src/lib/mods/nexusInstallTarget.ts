import type { NexusMod, NexusModFile } from "./nexus";

export type InstallPlanTone = "ready" | "review" | "blocked";

export type InstallPlacement = "auto" | "bepinex-plugin" | "redloader-mod" | "redloader-library" | "manual-review";

export const INSTALL_PLACEMENTS: InstallPlacement[] = [
    "auto",
    "bepinex-plugin",
    "redloader-mod",
    "redloader-library",
    "manual-review"
];

export type InstallPlan = {
    action: string;
    target: string;
    placement: string;
    tone: InstallPlanTone;
    notes: string[];
};

export function installPlanDependencyLookupState(
    message: string
): "checking" | "failed" | "empty" | "loaded" | "unknown" {
    const normalized = message.trim().toLowerCase();
    if (!normalized) {
        return "unknown";
    }

    if (normalized.includes("checking")) {
        return "checking";
    }

    if (normalized.includes("failed")) {
        return "failed";
    }

    if (normalized.includes("no api") || normalized.includes("returned no")) {
        return "empty";
    }

    if (normalized.includes("returned")) {
        return "loaded";
    }

    return "unknown";
}

export function installPlacementLabel(placement: InstallPlacement): string {
    switch (placement) {
        case "bepinex-plugin":
            return "BepInEx plugin";
        case "redloader-mod":
            return "RedLoader mod";
        case "redloader-library":
            return "RedLoader library";
        case "manual-review":
            return "Manual review";
        default:
            return "Auto";
    }
}

export function installPlacementTarget(placement: InstallPlacement): string | null {
    switch (placement) {
        case "bepinex-plugin":
            return "BepInEx/plugins";
        case "redloader-mod":
            return "Mods";
        case "redloader-library":
            return "Libs";
        case "manual-review":
            return "Manual review";
        default:
            return null;
    }
}

export function inferNexusInstallTarget(mod: NexusMod, file: NexusModFile): string {
    const text = [mod.loader_type, mod.category_name, mod.name, file.category_name, file.name, file.description]
        .filter(Boolean)
        .join(" ")
        .toLowerCase();

    if (/\b(bepinex|plugin|plugins)\b/.test(text)) {
        return "BepInEx/plugins";
    }

    if (/\b(library|libraries|lib|libs)\b/.test(text)) {
        return "Libs";
    }

    return "Mods";
}

export function installPlanToneLabel(tone: InstallPlanTone): string {
    switch (tone) {
        case "ready":
            return "Ready";
        case "blocked":
            return "Blocked";
        default:
            return "Review";
    }
}
