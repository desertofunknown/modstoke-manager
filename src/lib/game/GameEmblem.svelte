<script lang="ts">
    import type { GameId } from "../games";

    export let id: GameId;
</script>

<!-- Our own drawings, for a PC without Steam's pictures of the game. docs/assets has the same ones on the banners. -->
<svg
    viewBox="0 0 64 64"
    fill="none"
    stroke="currentColor"
    stroke-width="3"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
>
    {#if id === "sons"}
        <path d="M32 7 43 23H38L48 38H42L53 53H11L22 38H16L26 23H21Z" />
        <path d="M32 53V60" />
    {:else if id === "rounds"}
        <circle cx="32" cy="32" r="11" />
        <path d="M32 9A23 23 0 0 1 54.7 28M51.9 43.5A23 23 0 0 1 24.1 53.6M12.1 43.5A23 23 0 0 1 17.2 14.4" />
        <path d="M54.8 35.5H54.8M17.5 49.9H17.5M23.7 10.5H23.7" stroke-width="5" />
    {:else}
        <circle cx="32" cy="32" r="23" />
        <ellipse cx="32" cy="32" rx="9.5" ry="23" />
        <path d="M9 32H55M12.6 20H51.4M12.6 44H51.4" />
    {/if}
</svg>

<style>
    svg {
        display: block;
        width: 100%;
        height: 100%;
    }
</style>
