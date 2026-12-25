# Manager updates

The Manager updates itself from the Modstoke store on modstoke.com, from the channel its store card uses (`stable` by default). Manager 0.3.1 and earlier can't do this, so the first version that can is installed by hand once.

## What the player sees

When the Manager starts, and when the store channel changes, it reads `https://modstoke.com/store/<channel>/manager.json`. If that names a newer Manager, the title bar shows "Manager x.y.z is ready" in every workspace with an Update button. Nothing updates on its own: Update asks first, and it can't be pressed while the Manager is busy with an install or anything else. The Manager then downloads the new version, closes, and opens again updated.

If anything goes wrong, the Manager says what and keeps running as it was.

## Checks before anything changes

The file comes from `https://files.modstoke.com/store/blobs/<sha256>`, or from `https://modstoke.com/store/blobs/<sha256>` when that can't be reached, like every store file. It must:

- match the SHA-256 and size `manager.json` lists;
- carry a valid Authenticode signature that Windows chains to a trusted root, with OpenACAI Inc as both the certificate's common name and organization;
- carry the version `manager.json` names in its own file version, so an older signed build can't be passed off as the new one.

Revocation isn't checked: Azure Artifact Signing certificates last a few days, and the hash comes from our own store.

## Installed and portable copies

The installed copy is the one the setup put in place: Tauri marks the exe it packs into the setup, and the setup puts `uninstall.exe` beside it. It downloads the new setup and runs it with `/P /UPDATE /R`, then closes. The setup shows only its progress, keeps the install folder and shortcuts, and starts the new Manager when it's done.

Any other copy is portable. It downloads the new portable exe and:

1. copies it beside itself as `<name>.update` and checks it there again;
2. renames itself to `<name>.old`, which Windows allows for a running exe, and renames the new one into its place;
3. starts the new one with `--after-update <process id>`. The new Manager tells the old one it is running, waits for it to close, then deletes `<name>.old`.

If any step fails, or the new Manager doesn't report in within 30 seconds, the new file is removed and the old exe goes back to its name. The portable exe keeps its file name across updates, so shortcuts to it keep working. If it sits in a folder the player can't write to, the update stops before changing anything and says so.

Downloads wait in `manager-update` in the Manager's local app data folder. An interrupted download continues where it stopped, and a check that finds nothing newer removes the folder.

## manager.json

```json
{
    "schema": "modstoke.manager/1",
    "channel": "test",
    "version": "0.3.2",
    "published": "2026-12-18T12:00:00Z",
    "notes": "What changed.",
    "setup": { "path": "Modstoke-Manager-0.3.2-x64-setup.exe", "sha256": "...", "size": 6000000 },
    "portable": { "path": "Modstoke-Manager-0.3.2-x64-portable.exe", "sha256": "...", "size": 25000000 }
}
```

- `version` is `major.minor.patch` in digits, because Windows file versions hold numbers only.
- `path` is the plain file name the setup is saved and run under.
- `notes` is plain text, up to 4096 characters, shown when Update asks.
- Every Manager from now on reads this file to update itself. New fields are ignored by older copies, so they can be added, but a field never changes its meaning. A change older copies can't read needs a new file name, with this one kept for them.

A release uploads both files as blobs first and replaces `manager.json` last, so the file never names a blob that isn't there yet.

## Test builds

A build compiled with `MODSTOKE_STORE_URL` set, such as `http://127.0.0.1:8765/store/`, reads the store and its own updates from that address instead of modstoke.com. It's for trying an update against a local copy of the store before it's published, and must never be published itself. Debug builds never offer an update.
