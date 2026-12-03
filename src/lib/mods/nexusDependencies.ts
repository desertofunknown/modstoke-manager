import { describeInstallSource, type InstalledInventoryEntry } from "./modInventory";
import type { NexusModDependency } from "./nexus";
import type { NestedDependencySource } from "./nexusDependencyTraversal";

export type DependencyStatus = "installed" | "missing" | "version-mismatch" | "review";

export type ResolvedDependency = NexusModDependency & {
    match: InstalledInventoryEntry | null;
    status: DependencyStatus;
    selectedCandidate?: NexusModDependency;
};

export type ResolvedNestedDependency = Omit<NestedDependencySource, "dependency"> & {
    dependency: ResolvedDependency;
};

export function dependencyRequirementLabel(dependency: NexusModDependency): string {
    return dependency.version ? `v${dependency.version}` : (dependency.version_requirement ?? "");
}

export function dependencyStatusLabel(dependency: ResolvedDependency): string {
    if (dependency.candidates && !dependency.selectedCandidate) {
        return dependency.candidates.length > 0
            ? "Choose one compatible file below; no enabled installed candidate satisfies this requirement."
            : "Nexus returned this requirement without a compatible file. Review the author's requirements.";
    }
    if (dependency.match && !dependency.match.enabled) {
        return "Installed but disabled; enable this dependency before using the mod.";
    }

    switch (dependency.status) {
        case "installed":
            return dependency.match
                ? `Installed: ${describeInstallSource(dependency.match)}${dependency.version_requirement ? `; ${dependency.version_requirement}` : ""}`
                : "Installed";
        case "version-mismatch":
            return `Version mismatch: installed ${dependency.match?.version ?? "unknown"}; wants ${dependency.version ?? dependency.version_requirement ?? "review"}`;
        case "review":
            return dependency.version_requirement
                ? `Installed: ${describeInstallSource(dependency.match)}; ${dependency.version_requirement} needs review`
                : `Installed: ${describeInstallSource(dependency.match)}; version unknown`;
        default:
            return dependency.version_requirement
                ? `Missing from this game folder; ${dependency.version_requirement}`
                : "Missing from this game folder";
    }
}

export function dependencyPrimaryActionLabel(dependency: ResolvedDependency): string {
    switch (dependency.status) {
        case "missing":
            return "Install";
        case "version-mismatch":
            return "Update";
        case "review":
            return "Review";
        default:
            return "Details";
    }
}

export function dependencyPrimaryActionTitle(dependency: ResolvedDependency): string {
    switch (dependency.status) {
        case "missing":
            return "Open this dependency in the manager so you can choose a file and hand it to Vortex.";
        case "version-mismatch":
            return "Open this dependency in the manager to review the required version.";
        case "review":
            return "Open this dependency in the manager to review version or range details.";
        default:
            return "Open this dependency in the manager.";
    }
}
