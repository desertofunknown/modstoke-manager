import { get, writable } from "svelte/store";

export { open, save } from "@tauri-apps/plugin-dialog";

export type Kind = "info" | "warning" | "error";
type Options = { title?: string; kind?: Kind; okLabel?: string; cancelLabel?: string };
export type Question = {
    title: string;
    text: string;
    kind: Kind;
    ok: string;
    /** Missing when there is nothing to decide. */
    cancel?: string;
    answer: (accepted: boolean) => void;
};

/** What AskDialog shows; the rest wait their turn. */
export const questions = writable<Question[]>([]);

function show(text: string, options: Options, ok: string, cancel?: string): Promise<boolean> {
    return new Promise(resolve => {
        const question: Question = {
            title: options.title ?? "Modstoke Manager",
            text,
            kind: options.kind ?? "info",
            ok: options.okLabel ?? ok,
            cancel: cancel && (options.cancelLabel ?? cancel),
            answer(accepted) {
                if (!get(questions).includes(question)) return;
                questions.update(waiting => waiting.filter(other => other !== question));
                resolve(accepted);
            }
        };
        questions.update(waiting => [...waiting, question]);
    });
}

export const ask = (text: string, options: Options = {}) => show(text, options, "Yes", "No");
export const confirm = (text: string, options: Options = {}) => show(text, options, "OK", "Cancel");
export const message = async (text: string, options: Options = {}) => void (await show(text, options, "OK"));
