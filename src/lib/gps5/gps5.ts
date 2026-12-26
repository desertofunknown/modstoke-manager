/** A mod that another one needs, `version` or newer. */
export type Gps5Need = {
    id: string;
    name: string;
    version: string;
    state: "fine" | "off" | "old" | "missing";
};

/** What an archive would bring, and what its mods need that isn't there. */
export type Gps5Contents = { names: string[]; hasLoader: boolean; needs: Gps5Need[] };

export type Gps5Mod = {
    folder: string;
    id: string;
    name: string;
    version: string | null;
    author: string | null;
    description: string | null;
    enabled: boolean;
    problem: string | null;
    needs: Gps5Need[];
    fromVortex: boolean;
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
