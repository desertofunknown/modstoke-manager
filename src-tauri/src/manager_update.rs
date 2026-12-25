//! The Manager updates itself from its store channel. Beside the channel's index, `<channel>/manager.json` names the
//! newest Manager's setup and portable exe, each a store blob. An update is downloaded and checked before anything
//! changes: its SHA-256, OpenACAI's Authenticode signature, and the version the file itself carries. An installed copy
//! then hands over to the new setup, which closes it, installs and starts the new Manager. A portable copy puts the new
//! exe in its own place and starts it, and puts the old one back if the new one doesn't come up.
//!
//! Every Manager released from now on reads manager.json to update itself, so its fields keep their meaning. Older
//! copies ignore fields they don't know.
use crate::downloads::{self, DownloadProgress};
use crate::hashing::{is_sha256_hex, sha256_reader};
use crate::mod_profile::store::validate_channel;
use serde::{Deserialize, Serialize};
use std::ffi::{c_void, OsStr};
use std::fs::{self, File};
use std::io::ErrorKind;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::Manager;
use windows::core::{GUID, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows::Win32::Security::Cryptography::{
    CertGetNameStringW, CERT_CONTEXT, CERT_NAME_ATTR_TYPE,
};
use windows::Win32::Security::WinTrust::{
    WTHelperGetProvCertFromChain, WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData,
    WinVerifyTrust, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO, WTD_CHOICE_FILE,
    WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
};
use windows::Win32::System::Threading::{
    CreateEventW, OpenEventW, OpenProcess, SetEvent, WaitForMultipleObjects, WaitForSingleObject,
    PROCESS_SYNCHRONIZE, WAIT_OBJECT_0,
};

const SCHEMA: &str = "modstoke.manager/1";
const MAX_RELEASE_BYTES: u64 = 64 * 1024;
// Our Azure Artifact Signing profile's subject. Its certificates last a few days, so the name is what's pinned, and
// revocation isn't checked: the SHA-256 the file must match comes from our own store.
const SIGNER: &str = "OpenACAI Inc";
// WINTRUST_ACTION_GENERIC_VERIFY_V2: Authenticode's policy, a chain to a trusted root and a timestamped signature.
const VERIFY_V2: GUID = GUID::from_u128(0x00aac56b_cd44_11d0_8cc2_00c04fc295ee);
const COMMON_NAME: &[u8] = b"2.5.4.3\0";
const ORGANIZATION: &[u8] = b"2.5.4.10\0";
const EVENT_MODIFY_STATE: u32 = 0x0002;
// A new portable exe is started with this and the old one's process ID. It tells the old one it is running, then waits
// for the old one to close, before the single-instance check would hand it over to the old one.
const AFTER_UPDATE: &str = "--after-update";
const START_WAIT_MS: u32 = 30_000;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReleaseFile {
    path: String,
    sha256: String,
    size: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Release {
    schema: String,
    channel: String,
    version: String,
    published: String,
    #[serde(default)]
    notes: String,
    setup: ReleaseFile,
    portable: ReleaseFile,
    #[serde(skip)]
    numbers: [u16; 3],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagerUpdate {
    version: String,
    published: String,
    notes: String,
    // setup for an installed copy, portable for one run from wherever it was saved.
    kind: &'static str,
    size: u64,
    sha256: String,
}

// Windows file versions hold four 16-bit numbers, so a Manager version is major.minor.patch in digits.
fn version_numbers(version: &str) -> Option<[u16; 3]> {
    let parts: Vec<&str> = version.split('.').collect();
    let number = |part: &str| {
        (!part.is_empty() && part.len() <= 5 && part.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| part.parse().ok())
            .flatten()
    };
    match parts[..] {
        [major, minor, patch] => Some([number(major)?, number(minor)?, number(patch)?]),
        _ => None,
    }
}

fn parse_release(bytes: &[u8], channel: &str) -> Result<Release, String> {
    let text = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    let mut release: Release = serde_json::from_slice(text)
        .map_err(|error| format!("The store's Manager release is not readable: {error}"))?;
    if release.schema != SCHEMA {
        return Err(format!(
            "The store's Manager release uses {}; this Manager reads {SCHEMA}.",
            release.schema
        ));
    }
    if release.channel != channel {
        return Err(format!(
            "The Manager release for the {channel} channel names the {} channel.",
            release.channel
        ));
    }
    release.numbers = version_numbers(&release.version).ok_or_else(|| {
        format!(
            "The store's Manager version {} is not major.minor.patch.",
            release.version
        )
    })?;
    if release.published.trim().is_empty()
        || release.published.len() > 64
        || release.published.chars().any(char::is_control)
    {
        return Err("The store's Manager release has no readable publish time.".into());
    }
    if release.notes.chars().count() > 4096
        || release
            .notes
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(
            "The Manager release notes must be plain text of at most 4096 characters.".into(),
        );
    }
    for file in [&release.setup, &release.portable] {
        // Saved and started under this name, so it is a plain exe name.
        if file.path.len() > 128
            || file.path.starts_with('.')
            || !file.path.to_ascii_lowercase().ends_with(".exe")
            || !file
                .path
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
        {
            return Err(format!(
                "The store's Manager release names an unsafe file: {}",
                file.path
            ));
        }
        if !is_sha256_hex(&file.sha256) || file.size == 0 {
            return Err(format!(
                "The store's Manager release lists {} without a lowercase SHA-256 and a size.",
                file.path
            ));
        }
    }
    Ok(release)
}

fn offer(release: &Release, current: [u64; 3], installed: bool) -> Option<ManagerUpdate> {
    if release.numbers.map(u64::from) <= current {
        return None;
    }
    let (kind, file) = if installed {
        ("setup", &release.setup)
    } else {
        ("portable", &release.portable)
    };
    Some(ManagerUpdate {
        version: release.version.clone(),
        published: release.published.clone(),
        notes: release.notes.clone(),
        kind,
        size: file.size,
        sha256: file.sha256.clone(),
    })
}

fn current(app: &tauri::AppHandle) -> [u64; 3] {
    let version = &app.package_info().version;
    [version.major, version.minor, version.patch]
}

// The setup's own copy: Tauri marks the exe it packs into the setup, and the setup puts its uninstaller beside it. That
// exe copied anywhere else updates as a portable one.
fn installed() -> bool {
    matches!(
        tauri::utils::platform::bundle_type(),
        Some(tauri::utils::config::BundleType::Nsis)
    ) && std::env::current_exe().is_ok_and(|exe| exe.with_file_name("uninstall.exe").is_file())
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain(Some(0)).collect()
}

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

// The release's bytes, signed by OpenACAI through a trusted chain, and carrying the release's version, so an older
// signed build can't be passed off as the new one.
fn verify(path: &Path, file: &ReleaseFile, version: [u16; 3]) -> Result<(), String> {
    let unreadable =
        |error: std::io::Error| format!("Could not read the downloaded Manager: {error}");
    let mut opened = File::open(path).map_err(unreadable)?;
    let size = opened.metadata().map_err(unreadable)?.len();
    let sha256 = sha256_reader(&mut opened).map_err(unreadable)?;
    drop(opened);
    if size != file.size || sha256 != file.sha256 {
        return Err("The downloaded Manager does not match its SHA-256.".into());
    }
    let [name, organization] = signer(path)?;
    if name != SIGNER || organization != SIGNER {
        return Err(format!(
            "The downloaded Manager is signed by {name} ({organization}), not {SIGNER}."
        ));
    }
    match file_version(path) {
        Some(found) if found == version => Ok(()),
        _ => Err("The downloaded Manager is not the version the store lists.".into()),
    }
}

// The signing certificate's common and organization names, once Windows accepts the signature.
fn signer(path: &Path) -> Result<[String; 2], String> {
    let path = wide(path.as_os_str());
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(path.as_ptr()),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
        dwStateAction: WTD_STATEACTION_VERIFY,
        ..Default::default()
    };
    let mut action = VERIFY_V2;
    let status = unsafe {
        WinVerifyTrust(
            HWND(0),
            &mut action,
            &mut data as *mut WINTRUST_DATA as *mut c_void,
        )
    };
    let names = (status == 0)
        .then(|| unsafe {
            let provider = WTHelperProvDataFromStateData(data.hWVTStateData);
            let signer = WTHelperGetProvSignerFromChain(provider, 0, false, 0);
            let certificate = if signer.is_null() {
                std::ptr::null_mut()
            } else {
                WTHelperGetProvCertFromChain(signer, 0)
            };
            (!certificate.is_null()).then(|| {
                let context = (*certificate).pCert;
                [name(context, COMMON_NAME), name(context, ORGANIZATION)]
            })
        })
        .flatten();
    data.dwStateAction = WTD_STATEACTION_CLOSE;
    unsafe {
        WinVerifyTrust(
            HWND(0),
            &mut action,
            &mut data as *mut WINTRUST_DATA as *mut c_void,
        );
    }
    names.ok_or_else(|| {
        let reason = std::io::Error::from_raw_os_error(status).to_string();
        let reason = reason.split(" (os error").next().unwrap_or_default();
        format!("The downloaded Manager's signature is not valid ({status:#010x}): {reason}")
    })
}

fn name(certificate: *const CERT_CONTEXT, oid: &[u8]) -> String {
    let mut buffer = [0u16; 256];
    let length = unsafe {
        CertGetNameStringW(
            certificate,
            CERT_NAME_ATTR_TYPE,
            0,
            oid.as_ptr() as *const c_void,
            PWSTR(buffer.as_mut_ptr()),
            buffer.len() as u32,
        )
    };
    // The length counts the terminating null; a missing attribute is just that null.
    String::from_utf16_lossy(&buffer[..(length as usize).saturating_sub(1)])
}

pub(crate) fn file_version(path: &Path) -> Option<[u16; 3]> {
    let path = wide(path.as_os_str());
    let size = unsafe { GetFileVersionInfoSizeW(PCWSTR(path.as_ptr()), std::ptr::null_mut()) };
    if size == 0 {
        return None;
    }
    let mut block = vec![0u8; size as usize];
    let root = wide(OsStr::new("\\"));
    let mut info = std::ptr::null_mut();
    let mut length = 0u32;
    let found = unsafe {
        GetFileVersionInfoW(PCWSTR(path.as_ptr()), 0, size, block.as_mut_ptr().cast()).as_bool()
            && VerQueryValueW(
                block.as_ptr().cast(),
                PCWSTR(root.as_ptr()),
                &mut info,
                &mut length,
            )
            .as_bool()
    };
    if !found || (length as usize) < std::mem::size_of::<VS_FIXEDFILEINFO>() {
        return None;
    }
    let info = unsafe { &*(info as *const VS_FIXEDFILEINFO) };
    Some([
        (info.dwFileVersionMS >> 16) as u16,
        info.dwFileVersionMS as u16,
        (info.dwFileVersionLS >> 16) as u16,
    ])
}

fn beside(exe: &Path, suffix: &str) -> PathBuf {
    let mut name = exe.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

// An exe stays locked for a moment after its process ends.
fn remove_when_free(path: &Path) -> bool {
    for _ in 0..25 {
        match fs::remove_file(path) {
            Ok(()) => return true,
            Err(error) if error.kind() == ErrorKind::NotFound => return true,
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    }
    false
}

fn started_event(process_id: u32) -> Vec<u16> {
    wide(OsStr::new(&format!(
        "Local\\ModstokeManagerUpdate.{process_id}"
    )))
}

/// First thing at startup. After a portable update, tells the old Manager this one is running and waits for it to
/// close; then removes what an update left beside the exe.
pub fn finish_update() {
    let args: Vec<_> = std::env::args_os().collect();
    let old_process = args
        .iter()
        .position(|arg| arg.to_str() == Some(AFTER_UPDATE))
        .and_then(|at| args.get(at + 1))
        .and_then(|id| id.to_str()?.parse::<u32>().ok());
    if let Some(id) = old_process {
        // The process is opened before the old Manager hears from us and closes, so its ID can't be reused meanwhile.
        let process = Handle(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, id) });
        let name = started_event(id);
        let event = Handle(unsafe { OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(name.as_ptr())) });
        unsafe {
            if !event.0.is_invalid() {
                SetEvent(event.0);
            }
            if !process.0.is_invalid() {
                WaitForSingleObject(process.0, START_WAIT_MS);
            }
        }
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let _ = fs::remove_file(beside(&exe, ".update"));
    if old_process.is_some() {
        remove_when_free(&beside(&exe, ".old"));
    } else {
        let _ = fs::remove_file(beside(&exe, ".old"));
    }
}

// Starts the new exe and waits until it says it is running.
fn start_new(exe: &Path) -> Result<(), String> {
    let id = std::process::id();
    let name = started_event(id);
    let event =
        Handle(unsafe { CreateEventW(std::ptr::null(), true, false, PCWSTR(name.as_ptr())) });
    if event.0.is_invalid() {
        return Err(format!(
            "Could not prepare the restart: {}",
            std::io::Error::last_os_error()
        ));
    }
    let mut child = Command::new(exe)
        .arg(AFTER_UPDATE)
        .arg(id.to_string())
        .spawn()
        .map_err(|error| format!("The new Manager could not start: {error}"))?;
    let handles = [event.0, HANDLE(child.as_raw_handle() as isize)];
    let woke = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), false, START_WAIT_MS) };
    if woke == WAIT_OBJECT_0 {
        return Ok(());
    }
    let _ = child.kill();
    let _ = child.wait();
    Err(if woke == WAIT_OBJECT_0 + 1 {
        "The new Manager closed as it started.".into()
    } else {
        "The new Manager did not start within 30 seconds.".into()
    })
}

// Moves the running exe aside, puts `staged` in its place and starts it. If any step fails, the old exe goes back.
fn swap(
    exe: &Path,
    staged: &Path,
    start: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let old = beside(exe, ".old");
    let _ = fs::remove_file(&old);
    if let Err(error) = fs::rename(exe, &old) {
        let _ = fs::remove_file(staged);
        return Err(format!("Could not move the running Manager aside: {error}"));
    }
    let Err(error) = fs::rename(staged, exe)
        .map_err(|error| format!("Could not put the new Manager in place: {error}"))
        .and_then(|()| start(exe))
    else {
        return Ok(());
    };
    remove_when_free(exe);
    let _ = fs::remove_file(staged);
    match fs::rename(&old, exe) {
        Ok(()) => Err(format!("{error} This Manager is unchanged.")),
        Err(restore) => Err(format!(
            "{error} The old Manager could not be put back ({restore}): rename {} to {}.",
            old.display(),
            exe.display()
        )),
    }
}

fn replace_portable(download: &Path, file: &ReleaseFile, version: [u16; 3]) -> Result<(), String> {
    let exe = std::env::current_exe()
        .map_err(|error| format!("Could not find the running Manager: {error}"))?;
    let staged = beside(&exe, ".update");
    fs::copy(download, &staged).map_err(|error| {
        format!(
            "The Manager can't write beside itself in {}: {error}. Move it to a folder you can write to, or download the new one from modstoke.com.",
            exe.parent().unwrap_or(&exe).display()
        )
    })?;
    if let Err(error) = verify(&staged, file, version) {
        let _ = fs::remove_file(&staged);
        return Err(error);
    }
    swap(&exe, &staged, start_new)
}

fn run_setup(download: &Path, file: &ReleaseFile, version: [u16; 3]) -> Result<(), String> {
    let setup = download.with_file_name(&file.path);
    fs::rename(download, &setup)
        .map_err(|error| format!("Could not save the Manager's setup: {error}"))?;
    if let Err(error) = verify(&setup, file, version) {
        let _ = fs::remove_file(&setup);
        return Err(error);
    }
    // Passive: the setup shows only its progress, closes this Manager if it is still open, keeps the install folder and
    // shortcuts (/UPDATE), and starts the new Manager when it is done (/R).
    Command::new(&setup)
        .args(["/P", "/UPDATE", "/R"])
        .spawn()
        .map_err(|error| format!("The Manager's setup could not start: {error}"))?;
    Ok(())
}

// Earlier updates' downloads and setups. A partial download of the same file is kept to be continued.
fn clear(folder: &Path, keep: &str) {
    let partial = format!("{keep}.part");
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name();
        if name != keep && name != partial.as_str() {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[tauri::command]
pub async fn check_manager_update(
    app: tauri::AppHandle,
    channel: String,
) -> Result<Option<ManagerUpdate>, String> {
    validate_channel(&channel)?;
    // Development builds run from the build folder and never replace themselves.
    if cfg!(debug_assertions) {
        return Ok(None);
    }
    let Some(bytes) =
        downloads::fetch_store_file(&channel, "manager.json", MAX_RELEASE_BYTES).await?
    else {
        return Ok(None);
    };
    let release = parse_release(&bytes, &channel)?;
    let update = offer(&release, current(&app), installed());
    if update.is_none() {
        // Nothing to install: the last update's setup, or a download that was refused, is no longer needed.
        if let Ok(folder) = download_folder(&app) {
            let _ = fs::remove_dir_all(folder);
        }
    }
    Ok(update)
}

fn download_folder(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map(|folder| folder.join("manager-update"))
        .map_err(|error| error.to_string())
}

/// Downloads and checks the update the player was offered, starts it and closes this Manager. On any failure this
/// Manager stays as it is and keeps running.
#[tauri::command]
pub async fn update_manager(
    app: tauri::AppHandle,
    channel: String,
    sha256: String,
    on_progress: Channel<DownloadProgress>,
) -> Result<(), String> {
    validate_channel(&channel)?;
    let bytes = downloads::fetch_store_file(&channel, "manager.json", MAX_RELEASE_BYTES)
        .await?
        .ok_or("The store no longer offers a Manager update.")?;
    let release = parse_release(&bytes, &channel)?;
    let installed = installed();
    let offered =
        offer(&release, current(&app), installed).ok_or("This Manager is already up to date.")?;
    if cfg!(debug_assertions) || offered.sha256 != sha256 {
        return Err("The Manager update changed since it was checked. Check again.".into());
    }
    let version = release.numbers;
    let file = if installed {
        release.setup
    } else {
        release.portable
    };
    let folder = download_folder(&app)?;
    fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    clear(&folder, &file.sha256);
    let total = Some(file.size);
    downloads::download_store_blob(&file.sha256, file.size, &folder, |received| {
        let _ = on_progress.send(DownloadProgress { received, total });
    })
    .await?;
    let download = folder.join(&file.sha256);
    tauri::async_runtime::spawn_blocking(move || {
        if installed {
            run_setup(&download, &file, version)
        } else {
            replace_portable(&download, &file, version)
        }
    })
    .await
    .map_err(|error| error.to_string())??;
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashing::sha256_hex;
    use serde_json::{json, Value};

    fn release() -> Value {
        json!({
            "schema": SCHEMA,
            "channel": "test",
            "version": "0.3.2",
            "published": "2026-12-18T00:00:00Z",
            "notes": "Updates itself.",
            "setup": { "path": "Modstoke-Manager-0.3.2-x64-setup.exe", "sha256": "a".repeat(64), "size": 6 },
            "portable": { "path": "Modstoke-Manager-0.3.2-x64-portable.exe", "sha256": "b".repeat(64), "size": 25 },
        })
    }

    fn parse(value: &Value) -> Result<Release, String> {
        parse_release(value.to_string().as_bytes(), "test")
    }

    #[test]
    fn offers_the_file_that_fits_the_copy() {
        let release = parse(&release()).unwrap();
        let setup = offer(&release, [0, 3, 1], true).unwrap();
        assert_eq!((setup.kind, setup.size), ("setup", 6));
        let portable = offer(&release, [0, 3, 1], false).unwrap();
        assert_eq!(
            (portable.kind, portable.sha256),
            ("portable", "b".repeat(64))
        );
        assert!(offer(&release, [0, 2, 9], false).is_some());
        assert!(offer(&release, [0, 3, 2], false).is_none());
        assert!(offer(&release, [0, 4, 0], true).is_none());
        assert!(offer(&release, [1, 0, 0], true).is_none());
    }

    #[test]
    fn later_fields_are_ignored() {
        let mut value = release();
        value["minimumWindows"] = json!("10.0.19041");
        value["setup"]["arguments"] = json!(["/P"]);
        assert!(parse(&value).is_ok());
    }

    #[test]
    fn refuses_what_the_format_does_not_allow() {
        let broken = [
            ("schema", json!("modstoke.manager/2")),
            ("channel", json!("stable")),
            ("version", json!("0.3.2-rc1")),
            ("version", json!("0.3")),
            ("version", json!("0.3.70000")),
            ("published", json!(" ")),
            ("notes", json!("bell\u{7}")),
        ];
        for (field, bad) in broken {
            let mut value = release();
            value[field] = bad;
            assert!(parse(&value).is_err(), "{field} {}", value[field]);
        }
        for path in [
            "..\\setup.exe",
            "setup.msi",
            ".exe",
            "sub/setup.exe",
            "set up.exe",
        ] {
            let mut value = release();
            value["setup"]["path"] = json!(path);
            assert!(parse(&value).is_err(), "{path}");
        }
        let mut value = release();
        value["portable"]["sha256"] = json!("B".repeat(64));
        assert!(parse(&value).is_err());
        let mut value = release();
        value["portable"]["size"] = json!(0);
        assert!(parse(&value).is_err());
        assert!(parse_release(b"{", "test").is_err());
    }

    #[test]
    fn verify_refuses_changed_and_unsigned_files() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("Modstoke-Manager.exe");
        let bytes = b"MZ not a signed Manager";
        fs::write(&path, bytes).unwrap();
        let file = |sha256: String| ReleaseFile {
            path: "Modstoke-Manager.exe".into(),
            sha256,
            size: bytes.len() as u64,
        };
        let changed = verify(&path, &file("c".repeat(64)), [0, 3, 2]).unwrap_err();
        assert!(changed.contains("SHA-256"), "{changed}");
        let unsigned = verify(&path, &file(sha256_hex(bytes)), [0, 3, 2]).unwrap_err();
        assert!(unsigned.contains("signature"), "{unsigned}");
    }

    #[test]
    fn swap_puts_the_new_exe_in_place() {
        let folder = tempfile::tempdir().unwrap();
        let exe = folder.path().join("Modstoke Manager.exe");
        let staged = beside(&exe, ".update");
        fs::write(&exe, "old").unwrap();
        fs::write(&staged, "new").unwrap();
        let mut started = None;
        swap(&exe, &staged, |path| {
            started = Some(fs::read_to_string(path).unwrap());
            Ok(())
        })
        .unwrap();
        assert_eq!(started.as_deref(), Some("new"));
        assert_eq!(fs::read_to_string(&exe).unwrap(), "new");
        assert_eq!(fs::read_to_string(beside(&exe, ".old")).unwrap(), "old");
        assert!(!staged.exists());
    }

    #[test]
    fn swap_puts_the_old_exe_back_when_the_new_one_fails() {
        let folder = tempfile::tempdir().unwrap();
        let exe = folder.path().join("Modstoke Manager.exe");
        let staged = beside(&exe, ".update");
        fs::write(&exe, "old").unwrap();
        fs::write(&staged, "new").unwrap();
        let error = swap(&exe, &staged, |_| {
            Err("The new Manager closed as it started.".into())
        })
        .unwrap_err();
        assert!(error.ends_with("This Manager is unchanged."), "{error}");
        assert_eq!(fs::read_to_string(&exe).unwrap(), "old");
        assert!(!staged.exists() && !beside(&exe, ".old").exists());

        // A staged copy that can't be moved in leaves the running exe where it was.
        fs::write(&staged, "new").unwrap();
        fs::create_dir(beside(&exe, ".old")).unwrap();
        let error = swap(&exe, &staged, |_| Ok(())).unwrap_err();
        assert!(
            error.starts_with("Could not move the running Manager aside"),
            "{error}"
        );
        assert_eq!(fs::read_to_string(&exe).unwrap(), "old");
        assert!(!staged.exists());
    }

    #[test]
    fn clear_keeps_only_the_wanted_download() {
        let folder = tempfile::tempdir().unwrap();
        let keep = "d".repeat(64);
        for name in [
            keep.clone(),
            format!("{keep}.part"),
            "e".repeat(64),
            "Modstoke-Manager-0.3.1-x64-setup.exe".into(),
        ] {
            fs::write(folder.path().join(name), "x").unwrap();
        }
        clear(folder.path(), &keep);
        let mut left: Vec<String> = fs::read_dir(folder.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left, [keep.clone(), format!("{keep}.part")]);
    }

    #[test]
    fn reads_versions_windows_can_hold() {
        assert_eq!(version_numbers("0.3.2"), Some([0, 3, 2]));
        assert_eq!(version_numbers("10.20.65535"), Some([10, 20, 65535]));
        for bad in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "1.2.x",
            "1.2.-3",
            "1.2.+3",
            "1.2.3-rc1",
            "01.2.65536",
        ] {
            assert_eq!(version_numbers(bad), None, "{bad}");
        }
    }
}
