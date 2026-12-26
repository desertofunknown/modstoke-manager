// node --test vortex/test.cjs
const assert = require("node:assert/strict");
const fs = require("node:fs");
const Module = require("node:module");
const os = require("node:os");
const path = require("node:path");
const { afterEach, beforeEach, test } = require("node:test");

const vortexApi = {
    fs: { ensureDirWritableAsync: async folder => fs.mkdirSync(folder, { recursive: true }) },
    selectors: {
        activeProfile: state => state.profile,
        discoveryByGame: (state, id) => (id === "gps5" ? { path: state.game } : undefined),
        installPathForGame: state => state.staging,
        profileById: state => state.profile
    },
    util: { opn: async () => undefined, writeFileAtomic: async (file, text) => fs.writeFileSync(file, text) }
};
const load = Module._load;
Module._load = (id, ...rest) => (id === "vortex-api" ? vortexApi : load(id, ...rest));
const extension = require("./index.js").default;

let root, state, games, orders, installers, events, shown;

function write(file, text = "") {
    fs.mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    fs.writeFileSync(path.join(root, file), text);
}

function addMod(folder, manifest) {
    write(`game/gps5_mods/${folder}/mod.json`, JSON.stringify(manifest));
}

beforeEach(() => {
    root = fs.mkdtempSync(path.join(os.tmpdir(), "gps5-vortex-"));
    process.env.LOCALAPPDATA = path.join(root, "local");
    state = {
        game: path.join(root, "game"),
        staging: path.join(root, "staging"),
        profile: { gameId: "gps5", modState: {} },
        persistent: { mods: {} }
    };
    [games, orders, installers, events, shown] = [new Map(), new Map(), new Map(), {}, new Map()];
    const api = {
        getState: () => state,
        events: { on: (name, listener) => (events[name] = listener) },
        onAsync: (name, listener) => (events[name] = listener),
        sendNotification: notice => shown.set(notice.id, notice),
        dismissNotification: id => shown.delete(id)
    };
    extension({
        api,
        registerGame: game => games.set(game.id, game),
        registerLoadOrder: order => orders.set(order.gameId, order),
        registerModType: () => {},
        registerInstaller: (id, priority, supports, install) => installers.set(id, { priority, supports, install }),
        once: start => start()
    });
});

afterEach(() => fs.rmSync(root, { recursive: true }));

async function install(files, archive = "Some download", game = "gps5") {
    const list = files.map(file => file.replaceAll("/", path.sep));
    const all = [...installers.values()].sort((one, other) => one.priority - other.priority);
    for (const installer of all) {
        const { supported } = await installer.supports(list, game);
        if (!supported) continue;
        const { instructions } = await installer.install(list, path.join(root, `${archive}.installing`));
        const copies = instructions.filter(step => step.type === "copy");
        const attributes = instructions.filter(step => step.type === "attribute");
        return {
            type: instructions.find(step => step.type === "setmodtype")?.value,
            files: copies.map(step => step.destination.replaceAll(path.sep, "/")).sort(),
            ...Object.fromEntries(attributes.map(step => [step.key, step.value]))
        };
    }
    return undefined;
}

test("knows all three editions, each with an own picture", () => {
    assert.deepEqual([...games.keys()], ["gps5", "gps5-2026", "gps5-2027"]);
    assert.deepEqual([...orders.keys()], [...games.keys()]);
    for (const game of games.values()) assert(fs.existsSync(path.join(__dirname, game.logo)), game.logo);
});

test("puts the loader and the mods it brings into the game folder", async () => {
    const files = ["Pack/", "Pack/avicap32.dll", "Pack/README.txt", "Pack/gps5_mods/load_order.txt"];
    files.push("Pack/gps5_mods/_loader/Gps5.Loader.dll", "Pack/gps5_mods/interface/mod.json", "Notes.txt");
    const found = await install(files);
    assert.equal(found.type, "gps5-loader");
    const wanted = ["avicap32.dll", "gps5_mods/_loader/Gps5.Loader.dll", "gps5_mods/interface/mod.json"];
    assert.deepEqual(found.files, wanted);
});

test("finds mods however the archive is packed", async () => {
    const deep = await install(["Download/gps5_mods/atlas/tables/a.txt", "Download/readme.txt"]);
    assert.deepEqual(deep.files, ["atlas/tables/a.txt"]);

    const manifest = JSON.stringify({ id: "atlas", name: "World Atlas", version: "1.10" });
    write("Some download.installing/mod.json", `\uFEFF${manifest}`);
    const bare = await install(["mod.json", "plugins/", "plugins/Atlas.dll", "plugins/sub/mod.json"]);
    assert.deepEqual(bare.files, ["atlas/mod.json", "atlas/plugins/Atlas.dll", "atlas/plugins/sub/mod.json"]);
    assert.deepEqual([bare.customFileName, bare.version], ["World Atlas", "1.10"]);

    const plain = await install(["Tables/dat.txt"], "Nice tables");
    assert.deepEqual(plain.files, ["Nice tables/Tables/dat.txt"]);

    const two = await install(["one/mod.json", "two/mod.json", "two/files/x.gp"]);
    assert.deepEqual(two.files, ["one/mod.json", "two/files/x.gp", "two/mod.json"]);
    assert.equal(two.customFileName, undefined);
});

test("leaves other archives and other games alone", async () => {
    assert.equal(await install(["readme.txt"]), undefined);
    assert.equal(await install(["mod/mod.json"], "x", "skyrimse"), undefined);
});

test("reads and writes the loader's order", async () => {
    addMod("atlas", { name: "World Atlas" });
    addMod("tables", {});
    addMod("zebra", {});
    write("game/gps5_mods/_loader/x.dll");
    write("game/gps5_mods/load_order.txt", "Zebra\r\n#ATLAS\r\naway\r\n");
    write("staging/atlas-1/atlas/mod.json", "{}");
    state.persistent.mods.gps5 = { "atlas-1": { id: "atlas-1", installationPath: "atlas-1", type: "" } };
    state.profile.modState["atlas-1"] = { enabled: true };

    const order = await orders.get("gps5").deserializeLoadOrder();
    assert.deepEqual(order, [
        { id: "zebra", name: "zebra", enabled: true, modId: undefined },
        { id: "atlas", name: "World Atlas", enabled: false, modId: "atlas-1" },
        { id: "tables", name: "tables", enabled: true, modId: undefined }
    ]);
    order[0].enabled = false;
    await orders.get("gps5").serializeLoadOrder([order[2], order[1], order[0]]);
    const text = fs.readFileSync(path.join(state.game, "gps5_mods", "load_order.txt"), "utf8");
    assert.equal(text, "tables\n#atlas\n#zebra\naway\n");
    assert.deepEqual(await orders.get("gps5-2026").deserializeLoadOrder(), []);
});

test("tells what is missing", async () => {
    addMod("atlas", { name: "World Atlas", dependencies: { base: "1.10", menu: "" } });
    await events["did-deploy"]("profile");
    assert(shown.has("gps5-loader"));
    assert.equal(shown.get("gps5-needs").message, "2 mods need something that isn't there.");

    write("game/avicap32.dll", "MZ GPS5 loader 0.12.1");
    addMod("base", { name: "Shared Base", version: "1.9" });
    addMod("menu", { name: "Menu" });
    await events["did-deploy"]("profile");
    assert(!shown.has("gps5-loader"));
    assert.equal(shown.get("gps5-needs").message, "World Atlas needs Shared Base 1.10. You have 1.9.");

    addMod("base", { name: "Shared Base", version: "1.10-beta" });
    await events["did-deploy"]("profile");
    assert(!shown.has("gps5-needs"));
});

test("warns when the Manager moved the mods out", () => {
    write("local/Modstoke/GeoPoliticalSimulator5/modstoke-home.txt", `game\t${state.game}\nexe\t_start.exe\n`);
    events["gamemode-activated"]("gps5");
    assert.deepEqual([...shown.keys()], ["gps5-home"]);
    events["gamemode-activated"]("skyrimse");
});
