export function rateLimitLabel(remaining?: string, limit?: string): string {
    return `${remaining ?? "-"} / ${limit ?? "-"}`;
}

export function rateLimitStyle(remaining?: string, limit?: string): string {
    return `--rate-percent: ${rateLimitPercent(remaining, limit)}%`;
}

function rateLimitPercent(remaining?: string, limit?: string): number {
    const remainingValue = Number(remaining);
    const limitValue = Number(limit);
    if (!Number.isFinite(remainingValue) || !Number.isFinite(limitValue) || limitValue <= 0) {
        return 0;
    }

    return Math.max(0, Math.min(100, Math.round((remainingValue / limitValue) * 100)));
}

export function isRateLimitLow(remaining?: string, limit?: string): boolean {
    return rateLimitPercent(remaining, limit) > 0 && rateLimitPercent(remaining, limit) <= 10;
}

export function isRateLimitWarning(remaining?: string, limit?: string): boolean {
    const percent = rateLimitPercent(remaining, limit);
    return percent > 10 && percent <= 25;
}
