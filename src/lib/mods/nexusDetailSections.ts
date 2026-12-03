// The parts of the Nexus detail window that the section bar, checklist and hints can jump to.
export type DetailSectionTarget = "description" | "files" | "dependencies" | "plan" | "changelog" | "deployment";

export type DetailNavItem = {
    target: DetailSectionTarget;
    label: string;
    value: string | number;
};

export type DeploymentChecklistTone = "ready" | "review" | "blocked";

export type DeploymentChecklistItem = {
    key: string;
    label: string;
    value: string;
    detail: string;
    tone: DeploymentChecklistTone;
    target: DetailSectionTarget;
};

// The tabs of a mod's page on the Nexus Mods site that the header's menu opens.
export type NexusSurfaceTab = "description" | "files" | "posts" | "images" | "bugs";

export type NexusSurfaceLink = {
    key: NexusSurfaceTab;
    label: string;
    status: string;
    title: string;
};
