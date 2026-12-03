export function clampNumber(value: number, min: number, max: number): number {
    return Math.min(max, Math.max(min, value));
}

export function cssPixels(value: string): number {
    const parsed = Number.parseFloat(value);
    return Number.isFinite(parsed) ? parsed : 0;
}

export function formatCount(value?: number): string {
    return typeof value === "number" ? value.toLocaleString() : "-";
}

export function formatDate(dateString: string): string {
    const date = new Date(dateString);
    return date.toLocaleDateString("en-US", {
        year: "numeric",
        month: "2-digit",
        day: "2-digit"
    });
}

export function errorMessage(error: unknown): string {
    return error instanceof Error ? error.message : String(error);
}

export function compareText(left: string, right: string): number {
    return left.localeCompare(right, undefined, { numeric: true, sensitivity: "base" });
}

export function compareNumbers(left: number | undefined, right: number | undefined): number {
    return (left ?? 0) - (right ?? 0);
}

export function titleCase(value: string): string {
    return value
        .replace(/[_-]+/g, " ")
        .replace(/\s+/g, " ")
        .trim()
        .replace(/\b\w/g, letter => letter.toUpperCase());
}

export function formatTimestamp(value?: number, fallback?: string): string {
    if (value) {
        return new Date(value * 1000).toLocaleDateString();
    }

    return fallback ? new Date(fallback).toLocaleDateString() : "-";
}

export function formatCatalogLoadedAt(value: number | null): string {
    if (!value) {
        return "Not loaded";
    }

    return `Loaded ${new Date(value).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })}`;
}

export function formatSizeKb(value?: number): string {
    if (!value) {
        return "-";
    }

    if (value > 1024 * 1024) {
        return `${(value / 1024 / 1024).toFixed(1)} GB`;
    }

    if (value > 1024) {
        return `${(value / 1024).toFixed(1)} MB`;
    }

    return `${Math.round(value)} KB`;
}
