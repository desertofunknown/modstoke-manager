import semver from "semver";

type VersionComparison = "same" | "remote-newer" | "local-newer" | "different" | "unknown";

export type UpdateTone = "update" | "current" | "tracked" | "review" | "neutral";

// What a card says about an installed version next to the one on Nexus.
export type UpdateVerdict = {
    label: string;
    tone: UpdateTone;
    isUpdate: boolean;
    needsReview: boolean;
    reason: string;
};

export function versionsDiffer(left?: string, right?: string): boolean {
    const comparison = compareVersionValues(left, right);
    return comparison !== "same" && comparison !== "unknown";
}

export function compareVersionValues(localVersion?: string, nexusVersion?: string): VersionComparison {
    const local = normalizedSemver(localVersion);
    const remote = normalizedSemver(nexusVersion);

    if (local && remote) {
        if (semver.eq(local, remote)) {
            return "same";
        }

        if (semver.gt(remote, local)) {
            return "remote-newer";
        }

        if (semver.lt(remote, local)) {
            return "local-newer";
        }
    }

    const localToken = normalizedVersionToken(localVersion);
    const remoteToken = normalizedVersionToken(nexusVersion);
    if (!localToken || !remoteToken) {
        return "unknown";
    }

    return localToken === remoteToken ? "same" : "different";
}

function normalizedSemver(value?: string): string | null {
    const raw = value?.trim();
    if (!raw) {
        return null;
    }

    const cleaned = raw
        .replace(/^[vV]\s*/, "")
        .replace(/[_\s]+/g, "-")
        .replace(/[^0-9A-Za-z.+-]/g, "");
    const valid = semver.valid(cleaned);
    if (valid) {
        return valid;
    }

    return semver.coerce(cleaned)?.version ?? null;
}

function normalizedVersionToken(value?: string): string | null {
    const normalized = value
        ?.trim()
        .toLowerCase()
        .replace(/^[vV]\s*/, "")
        .replace(/[_\s]+/g, "")
        .replace(/[^a-z0-9.+-]/g, "");

    return normalized || null;
}

export function updateVerdictForVersions(localVersion?: string, nexusVersion?: string): UpdateVerdict {
    const comparison = compareVersionValues(localVersion, nexusVersion);

    switch (comparison) {
        case "remote-newer":
            return {
                label: "Update available",
                tone: "update",
                isUpdate: true,
                needsReview: false,
                reason: `Nexus version ${nexusVersion} is newer than local ${localVersion}.`
            };
        case "local-newer":
            return {
                label: "Local newer",
                tone: "current",
                isUpdate: false,
                needsReview: true,
                reason: `Local version ${localVersion} appears newer than Nexus ${nexusVersion}.`
            };
        case "different":
            return {
                label: "Review version",
                tone: "review",
                isUpdate: false,
                needsReview: true,
                reason: `Local version ${localVersion ?? "-"} differs from Nexus ${nexusVersion ?? "-"} but could not be ordered safely.`
            };
        case "same":
            return {
                label: "Current",
                tone: "current",
                isUpdate: false,
                needsReview: false,
                reason: `Local version ${localVersion} matches Nexus ${nexusVersion}.`
            };
        default:
            if (nexusVersion && !localVersion) {
                return {
                    label: "Review version",
                    tone: "review",
                    isUpdate: false,
                    needsReview: true,
                    reason: `Nexus reports ${nexusVersion}, but the local install does not expose a comparable version.`
                };
            }

            return {
                label: "Installed",
                tone: "neutral",
                isUpdate: false,
                needsReview: false,
                reason: localVersion
                    ? "Nexus did not return a comparable version for this match."
                    : "Neither local inventory nor Nexus exposed a comparable version."
            };
    }
}
