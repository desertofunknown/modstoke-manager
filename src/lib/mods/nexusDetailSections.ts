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
