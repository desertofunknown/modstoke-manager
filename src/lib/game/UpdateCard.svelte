<script lang="ts">
    import type { Game } from "../games";
    import { updateOffers, updates } from "../updates";
    import { getOffers, listed } from "./shop";

    export let game: Game;
    export let locked: boolean;
    export let onChanged: () => Promise<void>;

    $: found = $updates.find(found => found.game.id === game.id);
</script>

{#if found}
    <section class="card across">
        <div class="copy">
            <h2>{found.mods.length === 1 ? "An update is" : `${found.mods.length} updates are`} ready</h2>
            <p>{listed(found.mods.map(mod => `${mod.name} ${mod.version}`))}. Your settings and load order stay.</p>
        </div>
        <button class="primary" disabled={locked} on:click={() => getOffers(game.id, updateOffers(found!), onChanged)}>
            {found.mods.length === 1 ? "Update" : "Update all"}
        </button>
    </section>
{/if}
