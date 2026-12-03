<script lang="ts">
    // Renders HTML that renderNexusRichText produced from a Nexus description or changelog.
    export let html: string;
    export let variant: "description" | "changelog" | "notes";
    // Cuts a long description short on narrow windows until the reader expands it.
    export let collapsed = false;
</script>

<div class="nexus-rich-text {variant}" class:collapsed>
    {@html html}
</div>

<style>
    .nexus-rich-text {
        color: #b8c1ce;
        overflow-wrap: anywhere;
    }

    .description {
        font-size: 0.9em;
        line-height: 1.6;
        margin: 0.55em 0 0;
    }

    .changelog {
        font-size: 12px;
        line-height: 1.35;
        margin: 0.3em 0 0;
    }

    .notes {
        font-size: 12px;
        line-height: 1.38;
        margin: 0;
    }

    .nexus-rich-text::after {
        clear: both;
        content: "";
        display: block;
    }

    .nexus-rich-text :global(*) {
        box-sizing: border-box;
        max-width: 100%;
    }

    .nexus-rich-text :global(p) {
        margin: 0.55em 0 0;
        min-width: 0;
        overflow-wrap: anywhere;
    }

    .nexus-rich-text :global(.nexus-rich-line-block) {
        border-left: 2px solid rgba(120, 217, 244, 0.18);
        color: #c6d0d9;
        line-height: 1.48;
        margin: 0.65em 0 0;
        max-width: 100%;
        overflow-wrap: anywhere;
        padding-left: 0.7em;
    }

    .nexus-rich-text :global(.nexus-rich-line-block-mono) {
        font-family: Consolas, "Courier New", monospace;
        font-size: 0.95em;
        overflow-x: auto;
        tab-size: 4;
        white-space: break-spaces;
    }

    .nexus-rich-text :global(p:first-child),
    .nexus-rich-text :global(ul:first-child),
    .nexus-rich-text :global(ol:first-child),
    .nexus-rich-text :global(blockquote:first-child),
    .nexus-rich-text :global(pre:first-child),
    .nexus-rich-text :global(.nexus-rich-line-block:first-child),
    .nexus-rich-text :global(.nexus-rich-table-wrap:first-child),
    .nexus-rich-text :global(.nexus-rich-definition-list:first-child),
    .nexus-rich-text :global(.nexus-rich-spoiler-block:first-child),
    .nexus-rich-text :global(.nexus-rich-box:first-child),
    .nexus-rich-text :global(.nexus-rich-rule:first-child) {
        margin-top: 0;
    }

    .nexus-rich-text :global(ul),
    .nexus-rich-text :global(ol) {
        margin: 0.65em 0 0;
        padding-left: 1.4em;
    }

    .nexus-rich-text :global(ul.nexus-rich-list-circle) {
        list-style-type: circle;
    }

    .nexus-rich-text :global(ul.nexus-rich-list-square) {
        list-style-type: square;
    }

    .nexus-rich-text :global(ul.nexus-rich-list-none),
    .nexus-rich-text :global(ul.nexus-rich-list-dash),
    .nexus-rich-text :global(ul.nexus-rich-list-check) {
        list-style: none;
        padding-left: 0.95em;
    }

    .nexus-rich-text :global(ul.nexus-rich-list-dash li),
    .nexus-rich-text :global(ul.nexus-rich-list-check li) {
        position: relative;
    }

    .nexus-rich-text :global(ul.nexus-rich-list-dash li::before),
    .nexus-rich-text :global(ul.nexus-rich-list-check li::before) {
        color: #c7d4e3;
        font-weight: 600;
        left: -0.95em;
        position: absolute;
    }

    .nexus-rich-text :global(ul.nexus-rich-list-dash li::before) {
        content: "-";
    }

    .nexus-rich-text :global(ul.nexus-rich-list-check li::before) {
        content: "+";
    }

    .nexus-rich-text :global(li) {
        margin: 0.18em 0;
    }

    .nexus-rich-text :global(li > p:first-child) {
        display: inline;
        margin-top: 0;
    }

    .nexus-rich-text :global(li > p:first-child + ul),
    .nexus-rich-text :global(li > p:first-child + ol),
    .nexus-rich-text :global(li > p:first-child + .nexus-rich-table-wrap) {
        margin-top: 0.4em;
    }

    .nexus-rich-text :global(strong),
    .nexus-rich-text :global(.nexus-rich-heading) {
        color: #eef0f4;
        font-weight: 600;
    }

    .nexus-rich-text :global(.nexus-rich-heading) {
        display: block;
        font-size: 1.05em;
        margin-top: 0.75em;
    }

    .nexus-rich-text :global(.nexus-rich-heading-1) {
        font-size: 1.24em;
    }

    .nexus-rich-text :global(.nexus-rich-heading-2) {
        font-size: 1.14em;
    }

    .nexus-rich-text :global(.nexus-rich-heading-4),
    .nexus-rich-text :global(.nexus-rich-heading-5),
    .nexus-rich-text :global(.nexus-rich-heading-6) {
        font-size: 0.98em;
    }

    .nexus-rich-text :global(a) {
        color: #c7d4e3;
        font-weight: 550;
        text-decoration: underline;
        text-decoration-color: rgba(120, 217, 244, 0.45);
        text-underline-offset: 0.18em;
    }

    .nexus-rich-text :global(blockquote) {
        border-left: 3px solid rgba(120, 217, 244, 0.35);
        color: #c9d0db;
        margin: 0.75em 0 0;
        min-width: 0;
        overflow-wrap: anywhere;
        padding: 0.1em 0 0.1em 0.8em;
    }

    .nexus-rich-text :global(blockquote cite) {
        color: #eef0f4;
        display: block;
        font-size: 12px;
        font-style: normal;
        font-weight: 600;
        margin-bottom: 0.35em;
    }

    .nexus-rich-text :global(.nexus-rich-rule) {
        border: 0;
        border-top: 1px solid rgba(255, 255, 255, 0.16);
        margin: 0.85em 0 0;
    }

    .nexus-rich-text :global(code),
    .nexus-rich-text :global(pre) {
        background: rgba(0, 0, 0, 0.28);
        border: 1px solid rgba(255, 255, 255, 0.1);
        color: #c9d0db;
        font-family: Consolas, "Courier New", monospace;
    }

    .nexus-rich-text :global(code) {
        padding: 0.08em 0.3em;
    }

    .nexus-rich-text :global(pre) {
        margin: 0.75em 0 0;
        overflow-x: auto;
        padding: 0.65em;
        white-space: pre-wrap;
    }

    .nexus-rich-text :global(pre[data-nexus-label])::before {
        color: #c7d4e3;
        content: attr(data-nexus-label);
        display: block;
        font-family: "Segoe UI", Arial, sans-serif;
        font-size: 12px;
        font-weight: 600;
        margin-bottom: 0.45em;
        text-transform: none;
    }

    .nexus-rich-text :global(.nexus-rich-image) {
        border: 1px solid rgba(255, 255, 255, 0.12);
        box-sizing: border-box;
        display: block;
        height: auto;
        margin: 0.75em 0 0;
        max-height: clamp(140px, 28vh, 320px);
        max-width: 100%;
        object-fit: contain;
    }

    .nexus-rich-text :global(.nexus-rich-image-left) {
        float: left;
        margin: 0.35em 0.9em 0.45em 0;
        max-width: min(46%, 18em);
    }

    .nexus-rich-text :global(.nexus-rich-image-right) {
        float: right;
        margin: 0.35em 0 0.45em 0.9em;
        max-width: min(46%, 18em);
    }

    .nexus-rich-text :global(.nexus-rich-image-center) {
        margin-left: auto;
        margin-right: auto;
    }

    .nexus-rich-text :global(.nexus-rich-align-center),
    .nexus-rich-text :global(.nexus-rich-align-left),
    .nexus-rich-text :global(.nexus-rich-align-right),
    .nexus-rich-text :global(.nexus-rich-align-justify) {
        display: block;
    }

    .nexus-rich-text :global(.nexus-rich-align-center) {
        text-align: center;
    }

    .nexus-rich-text :global(.nexus-rich-align-left) {
        text-align: left;
    }

    .nexus-rich-text :global(.nexus-rich-align-right) {
        text-align: right;
    }

    .nexus-rich-text :global(.nexus-rich-align-justify) {
        text-align: justify;
    }

    .nexus-rich-text :global(.nexus-rich-align-center .nexus-rich-image),
    .nexus-rich-text :global(.nexus-rich-align-right .nexus-rich-image) {
        display: inline-block;
    }

    .nexus-rich-text :global(.nexus-rich-indent),
    .nexus-rich-text :global(.nexus-rich-indent-inline) {
        border-left: 2px solid rgba(255, 255, 255, 0.1);
        display: block;
        margin-top: 0.65em;
        padding-left: 0.8em;
    }

    .nexus-rich-text :global(.nexus-rich-indent-2) {
        margin-left: 0.85em;
    }

    .nexus-rich-text :global(.nexus-rich-indent-3) {
        margin-left: 1.45em;
    }

    .nexus-rich-text :global(.nexus-rich-indent-4) {
        margin-left: 2em;
    }

    .nexus-rich-text :global(.nexus-rich-highlight),
    .nexus-rich-text :global(.nexus-rich-font[style*="background-color"]) {
        border-radius: 2px;
        box-decoration-break: clone;
        color: #101820;
        padding: 0.04em 0.2em;
    }

    .nexus-rich-text :global(.nexus-rich-font-mono) {
        font-family: Consolas, "Courier New", monospace;
        white-space: break-spaces;
    }

    .nexus-rich-text :global(.nexus-rich-font-serif) {
        font-family: Georgia, "Times New Roman", serif;
    }

    .nexus-rich-text :global(.nexus-rich-font-sans) {
        font-family: Arial, "Segoe UI", sans-serif;
    }

    .nexus-rich-text :global(.nexus-rich-abbr) {
        border-bottom: 1px dotted rgba(198, 208, 217, 0.55);
        cursor: help;
        text-decoration: none;
    }

    .nexus-rich-text :global(.nexus-rich-cite) {
        color: #9fb1bf;
        font-style: italic;
    }

    .nexus-rich-text :global(.nexus-rich-float) {
        box-sizing: border-box;
        display: block;
        max-width: min(48%, 20em);
    }

    .nexus-rich-text :global(.nexus-rich-float-left) {
        float: left;
        margin: 0.25em 0.9em 0.55em 0;
    }

    .nexus-rich-text :global(.nexus-rich-float-right) {
        float: right;
        margin: 0.25em 0 0.55em 0.9em;
    }

    .nexus-rich-text :global(.nexus-rich-float-center) {
        margin: 0.65em auto 0;
        max-width: 100%;
    }

    .nexus-rich-text :global(.nexus-rich-clear) {
        clear: both;
        display: block;
    }

    .nexus-rich-text :global(.nexus-rich-size-small) {
        font-size: 0.86em;
    }

    .nexus-rich-text :global(.nexus-rich-size-tiny) {
        color: #9aaab6;
        font-size: 12px;
    }

    .nexus-rich-text :global(.nexus-rich-size-medium) {
        font-size: 1em;
    }

    .nexus-rich-text :global(.nexus-rich-size-large) {
        color: #eef0f4;
        font-size: 1.12em;
        font-weight: 600;
    }

    .nexus-rich-text :global(.nexus-rich-size-xlarge) {
        color: #eef0f4;
        display: inline-block;
        font-size: 1.28em;
        font-weight: 600;
        line-height: 1.16;
        margin-top: 0.1em;
    }

    .nexus-rich-text :global(.nexus-rich-caption) {
        color: #8fa3b5;
        display: block;
        font-size: 12px;
        font-style: italic;
        margin-top: 0.35em;
        text-align: center;
    }

    .nexus-rich-text :global(.nexus-rich-anchor-ref) {
        color: #9fb1bf;
        font-weight: 550;
    }

    .nexus-rich-text :global(.nexus-rich-anchor:empty) {
        display: inline-block;
        height: 0;
        overflow: hidden;
        width: 0;
    }

    .nexus-rich-text :global(.nexus-rich-anchor:not(:empty)) {
        color: #9fb1bf;
        font-weight: 550;
    }

    .nexus-rich-text :global(.nexus-rich-spoiler) {
        background: rgba(255, 255, 255, 0.08);
        border: 1px solid rgba(255, 255, 255, 0.12);
        color: #c9d0db;
        padding: 0.05em 0.3em;
    }

    .nexus-rich-text :global(.nexus-rich-spoiler b) {
        color: #eef0f4;
        font-weight: 600;
    }

    .nexus-rich-text :global(.nexus-rich-spoiler-block) {
        background: rgba(255, 255, 255, 0.05);
        border: 1px solid rgba(255, 255, 255, 0.12);
        margin: 0.75em 0 0;
        padding: 0.65em 0.75em;
    }

    .nexus-rich-text :global(.nexus-rich-disclosure-details) {
        border-left: 3px solid rgba(120, 217, 244, 0.3);
    }

    .nexus-rich-text :global(.nexus-rich-disclosure-spoiler) {
        border-left: 3px solid rgba(253, 198, 109, 0.28);
    }

    .nexus-rich-text :global(.nexus-rich-disclosure) {
        padding: 0;
    }

    .nexus-rich-text :global(.nexus-rich-disclosure > summary) {
        align-items: center;
        color: #eef0f4;
        cursor: pointer;
        display: flex;
        font-size: 12px;
        font-weight: 600;
        gap: 0.45em;
        list-style: none;
        min-height: 2.35em;
        padding: 0.55em 0.7em;
        text-transform: none;
    }

    .nexus-rich-text :global(.nexus-rich-disclosure > summary::-webkit-details-marker) {
        display: none;
    }

    .nexus-rich-text :global(.nexus-rich-disclosure > summary::before) {
        border-color: transparent transparent transparent currentColor;
        border-style: solid;
        border-width: 0.32em 0 0.32em 0.48em;
        content: "";
        flex: 0 0 auto;
        transform-origin: 35% 50%;
        transition: transform 120ms ease;
    }

    .nexus-rich-text :global(.nexus-rich-disclosure[open] > summary::before) {
        transform: rotate(90deg);
    }

    .nexus-rich-text :global(.nexus-rich-disclosure > summary:focus-visible) {
        outline: 2px solid rgba(120, 217, 244, 0.55);
        outline-offset: -2px;
    }

    .nexus-rich-text :global(.nexus-rich-disclosure > div) {
        border-top: 1px solid rgba(255, 255, 255, 0.08);
        padding: 0 0.75em 0.7em;
    }

    .nexus-rich-text :global(.nexus-rich-disclosure > div > :first-child) {
        margin-top: 0.55em;
    }

    .nexus-rich-text :global(.nexus-rich-spoiler-block > span) {
        color: #eef0f4;
        display: block;
        font-size: 12px;
        font-weight: 600;
        margin-bottom: 0.35em;
        text-transform: none;
    }

    .nexus-rich-text :global(.nexus-rich-columns) {
        clear: both;
        display: grid;
        gap: 0.7em;
        grid-template-columns: repeat(auto-fit, minmax(min(13em, 100%), 1fr));
        margin: 0.8em 0 0;
    }

    .nexus-rich-text :global(.nexus-rich-columns > div) {
        min-width: 0;
    }

    .nexus-rich-text :global(.nexus-rich-columns-inline) {
        display: block;
    }

    .nexus-rich-text :global(.nexus-rich-tabs) {
        display: grid;
        gap: 0.55em;
        margin: 0.8em 0 0;
    }

    .nexus-rich-text :global(.nexus-rich-tabs section) {
        border-left: 2px solid rgba(120, 217, 244, 0.24);
        min-width: 0;
        padding-left: 0.7em;
    }

    .nexus-rich-text :global(.nexus-rich-tabs section > b) {
        color: #eef0f4;
        display: block;
        font-size: 12px;
        margin-bottom: 0.25em;
        text-transform: none;
    }

    .nexus-rich-text :global(.nexus-rich-callout) {
        background: rgba(120, 217, 244, 0.06);
        border: 1px solid rgba(120, 217, 244, 0.18);
        border-left-width: 3px;
        margin: 0.8em 0 0;
        min-width: 0;
        overflow-wrap: anywhere;
        padding: 0.6em 0.7em;
    }

    .nexus-rich-text :global(.nexus-rich-callout > span),
    .nexus-rich-text :global(.nexus-rich-callout-inline > b) {
        color: #eef0f4;
        font-size: 12px;
        font-weight: 600;
        text-transform: none;
    }

    .nexus-rich-text :global(.nexus-rich-callout-warning),
    .nexus-rich-text :global(.nexus-rich-callout-important) {
        background: rgba(253, 198, 109, 0.07);
        border-color: rgba(253, 198, 109, 0.28);
    }

    .nexus-rich-text :global(.nexus-rich-callout-tip) {
        background: rgba(98, 240, 155, 0.06);
        border-color: rgba(98, 240, 155, 0.22);
    }

    .nexus-rich-text :global(.nexus-rich-box) {
        background: rgba(15, 18, 20, 0.58);
        border: 1px solid rgba(255, 255, 255, 0.13);
        border-left: 3px solid rgba(198, 208, 217, 0.24);
        margin: 0.8em 0 0;
        min-width: 0;
        overflow-wrap: anywhere;
        padding: 0.65em 0.75em;
    }

    .nexus-rich-text :global(.nexus-rich-box > span),
    .nexus-rich-text :global(.nexus-rich-box-inline > b) {
        color: #eef0f4;
        display: block;
        font-size: 12px;
        font-weight: 600;
        margin-bottom: 0.25em;
        text-transform: none;
    }

    .nexus-rich-text :global(.nexus-rich-box-success) {
        background: rgba(98, 240, 155, 0.06);
        border-color: rgba(98, 240, 155, 0.22);
    }

    .nexus-rich-text :global(.nexus-rich-box-danger),
    .nexus-rich-text :global(.nexus-rich-box-error) {
        background: rgba(253, 126, 126, 0.07);
        border-color: rgba(253, 126, 126, 0.28);
    }

    .nexus-rich-text :global(.nexus-rich-box-notice),
    .nexus-rich-text :global(.nexus-rich-box-panel),
    .nexus-rich-text :global(.nexus-rich-box-fieldset) {
        background: rgba(120, 217, 244, 0.05);
        border-color: rgba(120, 217, 244, 0.18);
    }

    .nexus-rich-text :global(.nexus-rich-box-inline) {
        background: rgba(15, 18, 20, 0.58);
        border: 1px solid rgba(255, 255, 255, 0.13);
        color: #c9d0db;
        display: inline-block;
        margin-top: 0.25em;
        padding: 0.35em 0.5em;
    }

    .nexus-rich-text :global(.nexus-rich-media-link) {
        display: inline-flex;
        margin-top: 0.2em;
    }

    .nexus-rich-text :global(.nexus-rich-media-block) {
        align-items: flex-start;
        background: rgba(120, 217, 244, 0.055);
        border: 1px solid rgba(120, 217, 244, 0.18);
        border-left-width: 3px;
        display: flex;
        flex-wrap: wrap;
        gap: 0.25em 0.65em;
        margin: 0.8em 0 0;
        min-width: 0;
        padding: 0.6em 0.7em;
    }

    .nexus-rich-text :global(.nexus-rich-media-block > span) {
        color: #eef0f4;
        flex: 0 0 auto;
        font-size: 12px;
        font-weight: 600;
        text-transform: none;
    }

    .nexus-rich-text :global(.nexus-rich-media-block > a) {
        min-width: 0;
        overflow-wrap: anywhere;
    }

    .nexus-rich-text :global(.nexus-rich-table-wrap) {
        margin: 0.8em 0 0;
        max-width: 100%;
        overflow-x: auto;
    }

    .nexus-rich-text :global(.nexus-rich-table) {
        border-collapse: collapse;
        color: #c6d0d9;
        font-size: 0.95em;
        min-width: min(32em, 100%);
        width: 100%;
    }

    .nexus-rich-text :global(.nexus-rich-table th),
    .nexus-rich-text :global(.nexus-rich-table td) {
        border: 1px solid rgba(255, 255, 255, 0.13);
        overflow-wrap: anywhere;
        padding: 0.45em 0.55em;
        text-align: left;
        vertical-align: top;
        word-break: break-word;
    }

    .nexus-rich-text :global(.nexus-rich-table th) {
        background: rgba(120, 217, 244, 0.08);
        color: #eef0f4;
        font-weight: 600;
    }

    .nexus-rich-text :global(.nexus-rich-table td p),
    .nexus-rich-text :global(.nexus-rich-table th p) {
        margin-top: 0.35em;
    }

    .nexus-rich-text :global(.nexus-rich-definition-list) {
        display: grid;
        gap: 0.55em;
        margin: 0.8em 0 0;
    }

    .nexus-rich-text :global(.nexus-rich-definition-list > div) {
        border-left: 2px solid rgba(120, 217, 244, 0.2);
        display: grid;
        gap: 0.22em;
        min-width: 0;
        padding-left: 0.7em;
    }

    .nexus-rich-text :global(.nexus-rich-definition-list dt) {
        color: #eef0f4;
        font-weight: 600;
    }

    .nexus-rich-text :global(.nexus-rich-definition-list dd) {
        color: #c6d0d9;
        margin: 0;
        min-width: 0;
    }

    .nexus-rich-text :global(.nexus-rich-definition-list dd p:first-child) {
        margin-top: 0;
    }

    @media (max-width: 1080px) {
        .collapsed {
            max-height: 280px;
            overflow: hidden;
        }
    }

    @media (max-width: 860px) {
        .nexus-rich-text :global(.nexus-rich-image-left),
        .nexus-rich-text :global(.nexus-rich-image-right),
        .nexus-rich-text :global(.nexus-rich-float-left),
        .nexus-rich-text :global(.nexus-rich-float-right) {
            float: none;
            margin: 10px 0 0;
            max-width: 100%;
        }
    }
</style>
