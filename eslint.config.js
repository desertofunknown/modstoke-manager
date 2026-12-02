import js from "@eslint/js";
import prettier from "eslint-config-prettier";
import svelte from "eslint-plugin-svelte";
import globals from "globals";
import ts from "typescript-eslint";

export default ts.config(
    // Only the app's own source is linted: the rest is build output, notes and local test data.
    { ignores: ["**/*", "!src/", "!src/**"] },
    js.configs.recommended,
    ...ts.configs.recommended,
    ...svelte.configs.recommended,
    prettier,
    ...svelte.configs.prettier,
    {
        languageOptions: { globals: { ...globals.browser } }
    },
    {
        files: ["**/*.svelte", "**/*.svelte.ts"],
        languageOptions: { parserOptions: { parser: ts.parser } }
    },
    {
        files: ["**/*.svelte"],
        rules: {
            // A bare name in a reactive block is how it names what it depends on, and a variable
            // set there is read by the markup, which these two rules don't see.
            "@typescript-eslint/no-unused-expressions": "off",
            "no-useless-assignment": "off",
            // The only HTML inserted is what richText.ts and nexusRichText.ts build, which escape
            // every piece of text they are given.
            "svelte/no-at-html-tags": "off",
            // Worth doing, and safest done page by page with someone watching the lists.
            "svelte/require-each-key": "warn",
            "svelte/infinite-reactive-loop": "warn"
        }
    },
    {
        rules: {
            // File names and pasted text are checked for control characters on purpose.
            "no-control-regex": "off",
            // TypeScript reports names that don't exist, and knows the ones Vite and Svelte add.
            "no-undef": "off",
            "@typescript-eslint/no-unused-vars": ["error", { argsIgnorePattern: "^_", varsIgnorePattern: "^_" }]
        }
    }
);
