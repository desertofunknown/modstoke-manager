import modstokeMark from "/modstoke-mark.svg";

export const fallbackPreviewUrl = modstokeMark;

// For an <img> error handler: swaps a preview that failed to load for the fallback, once.
export function showFallbackPreview(event: Event): void {
    const image = event.currentTarget instanceof HTMLImageElement ? event.currentTarget : null;
    if (image && image.src !== fallbackPreviewUrl) {
        image.src = fallbackPreviewUrl;
    }
}
