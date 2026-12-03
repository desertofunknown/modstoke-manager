export type ReadinessTone = "ok" | "warn" | "review" | "";

export type ReadinessChip = {
    label: string;
    value: string | number;
    text: string;
    tone: ReadinessTone;
};

// When more than one state holds, review shows over warn, and warn over ok.
export function readinessTone(ok: boolean, warn: boolean, review: boolean): ReadinessTone {
    return review ? "review" : warn ? "warn" : ok ? "ok" : "";
}
