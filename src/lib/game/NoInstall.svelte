<script lang="ts">
    import * as dialog from "../dialog";
    import LucideFolderOpen from "~icons/lucide/folder-open";
    import { openFolder } from "../utils";
    import { games, type Game } from "../games";

    export let game: Game;
    export let home: string | null;
    export let suggestedHome: string | null;
    /** What moves, as in "BepInEx and your mods". */
    export let moves: string;
    /** Why the mods can't move out of the game folder yet. */
    export let blocked = "";
    export let locked: boolean;
    export let onMove: (intoGame: boolean) => void;

    $: steam = $games[game.id]?.fromSteam;

    async function move(intoGame: boolean) {
        const question = intoGame
            ? `${moves} go back into the game folder and load however you start the game.`
            : `${moves} move to this folder:\n${suggestedHome}\n\nStart ${game.name} from the Manager to play with them.${steam ? " Steam's Play button starts it without." : ""}`;
        const okLabel = intoGame ? "Move back" : "Move out";
        if (await dialog.ask(question, { title: "No Install", okLabel, cancelLabel: "Cancel" })) onMove(intoGame);
    }
</script>

<section class="card across" aria-labelledby="{game.id}-no-install">
    <div class="copy">
        <p class="eyebrow">No Install</p>
        {#if home}
            <h2 id="{game.id}-no-install">Your mods live outside the game folder</h2>
            <p>
                The game folder holds only the game. Start it here to play with mods{steam
                    ? "; Steam's Play button starts it without them"
                    : ""}.
            </p>
            <code>{home}</code>
        {:else}
            <h2 id="{game.id}-no-install">Keep your game folder as it was installed</h2>
            <p>
                {moves} can run from a folder of their own. {steam
                    ? "Steam's updates and file checks then never touch them"
                    : "Nothing is added to the game"}, and you can move them back at any time.
            </p>
            {#if blocked}<p class="blocked">{blocked}</p>{/if}
        {/if}
    </div>
    <div class="actions">
        {#if home}
            <button on:click={() => openFolder(home!)}><LucideFolderOpen aria-hidden="true" /> Open folder</button>
            <button disabled={locked} on:click={() => move(true)}>Move back</button>
        {:else}
            <button class="primary" disabled={locked || !!blocked} on:click={() => move(false)}>Move out</button>
        {/if}
    </div>
</section>

<style>
    .card .blocked {
        color: #f0b47c;
    }
</style>
