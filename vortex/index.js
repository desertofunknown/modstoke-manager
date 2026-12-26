// Geo-Political Simulator 5 and its editions in Vortex. Mods are read by Modstoke Loader, an avicap32.dll beside the
// game: one folder each in gps5_mods, in the order of load_order.txt.
const fs = require("fs");
const path = require("path");
const { fs: vortexFs, selectors, util } = require("vortex-api");

const EXE = "_start.exe";
const MODS = "gps5_mods";
const ORDER = "load_order.txt";
const LOADER = "avicap32.dll";
const LOADER_NAME = "GPS5 loader ";
const LOADER_TYPE = "gps5-loader";
const LOADER_PAGE = "https://modstoke.com/gps5/";
// Folders the loader reads in a mod. One is enough to tell a mod without a mod.json.
const PARTS = ["plugins", "tables", "files", "interface"];

// `tables` is a folder no other edition has. The ids are Modstoke Manager's, and `nexus` takes the game's name in
// nexusmods.com links once it has a page there.
const EDITIONS = [
    { id: "gps5", name: "Geo-Political Simulator 5", steam: "3107770", tables: "dat_9", nexus: undefined },
    {
        id: "gps5-2026",
        name: "Geo-Political Simulator 2026 Edition",
        steam: "4021780",
        tables: "dat_11",
        nexus: undefined
    },
    {
        id: "gps5-2027",
        name: "Geo-Political Simulator 2027 Edition",
        steam: "5218850",
        tables: "dat_12",
        nexus: undefined
    }
];

const isOurs = gameId => EDITIONS.some(edition => edition.id === gameId);
const same = (one, other) => one.toLowerCase() === other.toLowerCase();

function listFolders(folder) {
    try {
        const entries = fs.readdirSync(folder, { withFileTypes: true });
        return entries.filter(entry => entry.isDirectory()).map(entry => entry.name);
    } catch {
        return [];
    }
}

function readText(file) {
    try {
        return fs.readFileSync(file, "utf8").replace(/^\uFEFF/, "");
    } catch {
        return "";
    }
}

function readManifest(folder) {
    try {
        return JSON.parse(readText(path.join(folder, "mod.json"))) ?? {};
    } catch {
        return {};
    }
}

function gameFolder(api, gameId) {
    return selectors.discoveryByGame(api.getState(), gameId)?.path;
}

function hasLoader(folder) {
    try {
        return fs.readFileSync(path.join(folder, LOADER)).includes(LOADER_NAME);
    } catch {
        return false;
    }
}

/** The folder Modstoke Manager moved this game's mods to, if it did. */
function findHome(folder) {
    const homes = path.join(process.env.LOCALAPPDATA ?? "", "Modstoke");
    return listFolders(homes)
        .map(name => path.join(homes, name))
        .find(home => {
            const record = readText(path.join(home, "modstoke-home.txt")).split(/\r?\n/);
            const game = record.find(line => line.startsWith("game\t"))?.slice(5);
            return game && same(path.resolve(game), path.resolve(folder));
        });
}

// Load order

function readLines(mods) {
    const lines = readText(path.join(mods, ORDER)).split("\n");
    return lines
        .map(line => line.trimEnd())
        .filter(line => line.replace("#", ""))
        .map(line => ({ folder: line.replace(/^#/, ""), enabled: !line.startsWith("#") }));
}

/** The installed mods as the loader reads them: folders the list doesn't name come last. */
function readOrder(mods) {
    const left = listFolders(mods)
        .filter(name => !name.startsWith("_"))
        .sort();
    const ordered = [];
    for (const line of readLines(mods)) {
        const at = left.findIndex(name => same(name, line.folder));
        if (at >= 0) ordered.push({ folder: left.splice(at, 1)[0], enabled: line.enabled });
    }
    return [...ordered, ...left.map(folder => ({ folder, enabled: true }))];
}

/** Which Vortex mod each folder came from. */
function findOwners(api, gameId) {
    const state = api.getState();
    const staging = selectors.installPathForGame(state, gameId);
    const enabled = selectors.activeProfile(state)?.modState ?? {};
    const owners = new Map();
    for (const mod of Object.values(state.persistent.mods[gameId] ?? {})) {
        if (!enabled[mod.id]?.enabled || !mod.installationPath) continue;
        const folder = path.join(staging, mod.installationPath, mod.type === LOADER_TYPE ? MODS : "");
        for (const name of listFolders(folder)) owners.set(name.toLowerCase(), mod.id);
    }
    return owners;
}

async function deserializeLoadOrder(api, gameId) {
    const folder = gameFolder(api, gameId);
    if (!folder) return [];
    const mods = path.join(folder, MODS);
    const owners = findOwners(api, gameId);
    return readOrder(mods).map(({ folder: name, enabled }) => ({
        id: name,
        name: readManifest(path.join(mods, name)).name ?? name,
        enabled,
        modId: owners.get(name.toLowerCase())
    }));
}

async function serializeLoadOrder(api, gameId, order) {
    const folder = gameFolder(api, gameId);
    if (!folder) return;
    const mods = path.join(folder, MODS);
    // A purge takes the mods away for a while. Their places are kept for when they come back.
    const away = readLines(mods).filter(line => !order.some(entry => same(entry.id, line.folder)));
    const lines = [...order.map(entry => ({ folder: entry.id, enabled: entry.enabled })), ...away];
    const text = lines.map(line => `${line.enabled ? "" : "#"}${line.folder}\n`).join("");
    await vortexFs.ensureDirWritableAsync(mods);
    await util.writeFileAtomic(path.join(mods, ORDER), text);
    tellNeeds(api, folder);
}

// What mods need

/** The loader's rule: numbers between dots, and anything after them ends the comparison. */
function isOlder(version, than) {
    const numbers = text => (/^\d+(\.\d+)*/.exec(text)?.[0] ?? "").split(".").map(Number);
    const [have, want] = [numbers(version), numbers(than)];
    for (let at = 0; at < Math.max(have.length, want.length); at++) {
        const difference = (have[at] ?? 0) - (want[at] ?? 0);
        if (difference) return difference < 0;
    }
    return false;
}

function findNeeds(mods) {
    const installed = readOrder(mods).map(({ folder, enabled }) => {
        const { id = folder, name = folder, version = "", dependencies = {} } = readManifest(path.join(mods, folder));
        return { id, name, version, dependencies, enabled };
    });
    const problems = [];
    for (const mod of installed.filter(mod => mod.enabled)) {
        for (const [id, version] of Object.entries(mod.dependencies)) {
            const found = installed.find(other => other.id === id);
            if (!found) problems.push(`${mod.name} needs ${id}${version && ` ${version}`}, which isn't installed.`);
            else if (isOlder(found.version, version))
                problems.push(
                    `${mod.name} needs ${found.name} ${version}. You have ${found.version || "an older one"}.`
                );
            else if (!found.enabled) problems.push(`${mod.name} needs ${found.name}, which is off in the load order.`);
        }
    }
    return problems;
}

function tellNeeds(api, folder) {
    const problems = findNeeds(path.join(folder, MODS));
    if (!problems.length) {
        api.dismissNotification("gps5-needs");
        return;
    }
    const show = () =>
        api.showDialog("info", "Mods that won't load", { text: problems.join("\n") }, [{ label: "Close" }]);
    api.sendNotification({
        id: "gps5-needs",
        type: "warning",
        message: problems.length === 1 ? problems[0] : `${problems.length} mods need something that isn't there.`,
        actions: problems.length === 1 ? [] : [{ title: "Show", action: show }]
    });
}

function tellLoader(api, folder) {
    if (hasLoader(folder)) {
        api.dismissNotification("gps5-loader");
        return;
    }
    const get = () => util.opn(LOADER_PAGE).catch(() => undefined);
    api.sendNotification({
        id: "gps5-loader",
        type: "warning",
        title: "Modstoke Loader is missing",
        message: "Mods don't load without it. Download it and install the ZIP here.",
        actions: [{ title: "Get it", action: get }]
    });
}

function tellHome(api, folder) {
    if (!findHome(folder)) {
        api.dismissNotification("gps5-home");
        return;
    }
    api.sendNotification({
        id: "gps5-home",
        type: "warning",
        title: "Your mods have their own folder",
        message: "Modstoke Manager moved them out of the game. Move them back there before you deploy mods with Vortex."
    });
}

function check(api, gameId) {
    const folder = isOurs(gameId) && gameFolder(api, gameId);
    if (!folder) return;
    tellHome(api, folder);
    if (findHome(folder)) return;
    tellLoader(api, folder);
    tellNeeds(api, folder);
}

// Archives

const isFolder = file => file.endsWith(path.sep);
const isBelow = (file, folder) => !folder || file.startsWith(folder + path.sep);

/** The folders of an archive that are mods: those in gps5_mods, with a mod.json, or with folders the loader reads. */
function findMods(files) {
    const found = new Set();
    const rest = [];
    for (const file of files.filter(file => !isFolder(file))) {
        const parts = file.split(path.sep);
        const at = parts.findIndex(part => same(part, MODS));
        if (at >= 0) {
            if (parts.length > at + 2 && !parts[at + 1].startsWith("_"))
                found.add(parts.slice(0, at + 2).join(path.sep));
        } else if (same(parts.at(-1), "mod.json")) found.add(parts.slice(0, -1).join(path.sep));
        else rest.push(parts);
    }
    // A mod.json among another mod's files doesn't make a second mod.
    const mods = [...found].filter(folder => ![...found].some(other => other !== folder && isBelow(folder, other)));
    for (const parts of rest) {
        const at = parts.slice(0, -1).findIndex(part => PARTS.includes(part.toLowerCase()));
        const folder = parts.slice(0, Math.max(at, 0)).join(path.sep);
        if (at >= 0 && !mods.some(mod => mod === folder || isBelow(parts.join(path.sep), mod))) mods.push(folder);
    }
    return mods;
}

const findLoader = files => files.find(file => same(path.basename(file), LOADER));

async function testLoader(files, gameId) {
    return { supported: isOurs(gameId) && findLoader(files) !== undefined, requiredFiles: [] };
}

/** The loader's package goes into the game folder as it is, with the mods it may bring. */
async function installLoader(files) {
    const loader = findLoader(files);
    const root = path.dirname(loader) === "." ? "" : path.dirname(loader);
    const instructions = [{ type: "setmodtype", value: LOADER_TYPE }];
    for (const file of files.filter(file => !isFolder(file) && isBelow(file, root))) {
        const destination = path.relative(root, file);
        const isPart = same(destination, LOADER) || same(destination.split(path.sep)[0], MODS);
        // The player's own order stays.
        if (isPart && !same(destination, path.join(MODS, ORDER))) {
            instructions.push({ type: "copy", source: file, destination });
        }
    }
    return { instructions };
}

async function testMod(files, gameId) {
    return { supported: isOurs(gameId) && !findLoader(files) && findMods(files).length > 0, requiredFiles: [] };
}

async function installMod(files, destinationPath) {
    const instructions = [];
    const mods = findMods(files);
    for (const mod of mods) {
        const { id, name, version } = readManifest(path.join(destinationPath, mod));
        // An archive that is the mod's folder itself doesn't tell the folder's name.
        const own = typeof id === "string" && /^[\w.-]+$/.test(id) ? id : path.basename(destinationPath, ".installing");
        const folder = mod ? path.basename(mod) : own;
        for (const file of files.filter(file => !isFolder(file) && isBelow(file, mod))) {
            instructions.push({ type: "copy", source: file, destination: path.join(folder, path.relative(mod, file)) });
        }
        if (mods.length > 1) continue;
        if (name) instructions.push({ type: "attribute", key: "customFileName", value: name });
        if (version) instructions.push({ type: "attribute", key: "version", value: version });
    }
    return { instructions };
}

function main(context) {
    const { api } = context;
    for (const edition of EDITIONS) {
        context.registerGame({
            id: edition.id,
            name: edition.name,
            logo: `${edition.id}.jpg`,
            executable: () => EXE,
            requiredFiles: [EXE, edition.tables],
            queryArgs: { steam: [{ id: edition.steam }] },
            queryModPath: () => MODS,
            mergeMods: true,
            // The loader would take an empty folder for a mod.
            requiresCleanup: true,
            requiresLauncher: async (_folder, store) => (store === "steam" ? { launcher: "steam" } : undefined),
            setup: discovery => vortexFs.ensureDirWritableAsync(path.join(discovery.path, MODS)),
            environment: { SteamAPPId: edition.steam },
            details: { steamAppId: Number(edition.steam), nexusPageId: edition.nexus }
        });
        context.registerLoadOrder({
            gameId: edition.id,
            clearStateOnPurge: false,
            toggleableEntries: true,
            usageInstructions:
                "Mods load from top to bottom. Where two change the same thing, the lower one wins. A mod you untick stays installed but doesn't load.",
            deserializeLoadOrder: () => deserializeLoadOrder(api, edition.id),
            serializeLoadOrder: order => serializeLoadOrder(api, edition.id, order),
            validate: async () => undefined
        });
    }
    context.registerModType(
        LOADER_TYPE,
        25,
        isOurs,
        game => gameFolder(api, game.id),
        async () => false,
        { name: "Modstoke Loader", mergeMods: true }
    );
    context.registerInstaller(LOADER_TYPE, 20, testLoader, installLoader);
    context.registerInstaller("gps5-mod", 25, testMod, installMod);
    context.once(() => {
        api.events.on("gamemode-activated", gameId => check(api, gameId));
        api.onAsync("did-deploy", async profileId =>
            check(api, selectors.profileById(api.getState(), profileId)?.gameId)
        );
    });
    return true;
}

module.exports = { default: main };
