export type Gps5Mod = {
    folder: string;
    id: string;
    name: string;
    version: string | null;
    author: string | null;
    description: string | null;
    enabled: boolean;
    problem: string | null;
    needs: string[];
    parts: string[];
    hasSettings: boolean;
    replaces: [file: string, mod: string][];
};

export type Gps5 = {
    folder: string;
    modsFolder: string;
    home: string | null;
    suggestedHome: string | null;
    loader: string | null;
    /** The loader was made for another version of the game. */
    loaderDiffers: boolean;
    loaderMoves: boolean;
    runner: boolean;
    running: boolean;
    mods: Gps5Mod[];
    crashes: { file: string; time: number; size: number }[];
};

export type Gps5Setting = {
    key: string;
    value: string;
    default: string | null;
    about: string;
    kind: "switch" | "choice" | "number" | "text";
    choices: string[];
};
