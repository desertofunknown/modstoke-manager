import { titleCase } from "../format";
import type { NexusUser } from "./nexus";

export function nexusMembershipLabel(user: NexusUser | undefined): string {
    if (user?.is_premium) {
        return user.membership_tier ? `Premium ${titleCase(user.membership_tier)}` : "Premium";
    }

    if (user?.is_supporter) {
        return user.membership_tier ? `Supporter ${titleCase(user.membership_tier)}` : "Supporter";
    }

    if (user?.membership_tier) {
        return titleCase(user.membership_tier);
    }

    return user?.name ? "Member" : "Nexus user";
}

function nexusMembershipNote(user: NexusUser | undefined): string {
    if (user?.is_premium) {
        return "Premium status returned by Nexus.";
    }

    if (user?.is_supporter) {
        return "Supporter status detected.";
    }

    if (user?.membership_tier) {
        return "Nexus membership tier returned by the API.";
    }

    return "Standard Nexus account.";
}

export function nexusMembershipBenefitNote(user: NexusUser | undefined): string {
    if (user?.is_premium) {
        return "Premium detected · Nexus/Vortex handles downloads";
    }

    if (user?.is_supporter) {
        return "Supporter detected · downloads stay on Nexus/Vortex";
    }

    if (user?.membership_tier) {
        return "Tier returned · account actions stay user-controlled";
    }

    return "Local token · cached requests";
}

export function nexusMembershipBenefitTitle(user: NexusUser | undefined): string {
    const parts = [
        nexusMembershipNote(user),
        "Download entitlement, speed, and queue behavior remain handled by Nexus and Vortex.",
        "The manager does not scrape, rehost, or bypass Nexus-hosted files.",
        "Tokens stay local and requests are cached."
    ];

    return parts.join(" ");
}
