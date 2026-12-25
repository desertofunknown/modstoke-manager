use crate::hashing::sha256_reader;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Component, Path, PathBuf};

#[cfg(windows)]
pub(crate) const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
#[cfg(windows)]
pub(crate) const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;

pub(crate) fn validate_relative_path(path: &Path) -> Result<(), String> {
    if path.as_os_str().is_empty()
        || path.components().any(|part| {
            let name = part.as_os_str().to_string_lossy();
            !matches!(part, Component::Normal(_))
                || name.contains(':')
                || name.ends_with(['.', ' '])
        })
    {
        return Err(format!("Invalid update path: {}", path.display()));
    }
    Ok(())
}

pub(crate) fn strip_verbatim_prefix(path: &str) -> String {
    if path
        .get(..8)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("\\\\?\\UNC\\"))
    {
        return format!("\\\\{}", &path[8..]);
    }
    path.strip_prefix("\\\\?\\").unwrap_or(path).to_owned()
}

pub(crate) fn is_linked(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

pub(crate) fn reject_linked_path(path: &Path, metadata: &fs::Metadata) -> Result<(), String> {
    if is_linked(metadata) {
        return Err(format!(
            "Refusing to update through a linked path: {}",
            path.display()
        ));
    }
    Ok(())
}

pub(crate) fn exclusive_lock_options() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // An open handle owns the lock; a process exit releases it without
        // leaving a stale lock that would need to be guessed at or deleted.
        options
            .share_mode(0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    options
}

pub(crate) fn validate_directory(path: &Path) -> Result<(), String> {
    // Include the root's ancestry, not just the relative part a caller checked.
    for ancestor in path.ancestors() {
        if ancestor.as_os_str().is_empty() {
            continue;
        }
        let metadata = fs::symlink_metadata(ancestor)
            .map_err(|error| format!("Could not inspect {}: {error}", ancestor.display()))?;
        reject_linked_path(ancestor, &metadata)?;
        if !metadata.is_dir() {
            return Err(format!("Expected a folder at {}", ancestor.display()));
        }
    }
    Ok(())
}

pub(crate) fn validate_target(root: &Path, relative: &Path) -> Result<bool, String> {
    validate_relative_path(relative)?;
    validate_directory(root)?;
    let mut target = root.to_owned();
    let mut parts = relative.components().peekable();
    let mut file_exists = false;
    while let Some(part) = parts.next() {
        target.push(part);
        match fs::symlink_metadata(&target) {
            Ok(metadata) => {
                reject_linked_path(&target, &metadata)?;
                if parts.peek().is_some() {
                    if !metadata.is_dir() {
                        return Err(format!("Expected a folder at {}", target.display()));
                    }
                } else if metadata.is_file() {
                    file_exists = true;
                } else {
                    return Err(format!(
                        "Refusing to replace a folder: {}",
                        target.display()
                    ));
                }
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(format!("Could not inspect {}: {error}", target.display())),
        }
    }
    Ok(file_exists)
}

pub(crate) fn collect_files(folder: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    validate_directory(folder)?;
    for entry in fs::read_dir(folder).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let metadata = fs::symlink_metadata(entry.path()).map_err(|error| error.to_string())?;
        reject_linked_path(&entry.path(), &metadata)?;
        if metadata.is_dir() {
            collect_files(&entry.path(), files)?;
        } else if metadata.is_file() {
            files.push(entry.path());
        } else {
            return Err(format!(
                "Expected an ordinary file at {}",
                entry.path().display()
            ));
        }
    }
    Ok(())
}

pub(crate) fn create_parent_dirs(root: &Path, relative: &Path) -> Result<(), String> {
    validate_target(root, relative)?;
    let mut parent = root.to_owned();
    if let Some(relative_parent) = relative.parent() {
        for part in relative_parent.components() {
            parent.push(part);
            if !parent.exists() {
                fs::create_dir(&parent).map_err(|error| error.to_string())?;
            }
            validate_directory(&parent)?;
        }
    }
    Ok(())
}

pub(crate) fn read_bounded(
    root: &Path,
    relative: &Path,
    limit: usize,
) -> Result<Option<Vec<u8>>, String> {
    if !validate_target(root, relative)? {
        return Ok(None);
    }
    let path = root.join(relative);
    let file =
        File::open(&path).map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    let mut bytes = Vec::new();
    file.take((limit + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    if bytes.len() > limit {
        return Err(format!(
            "{} exceeds the {limit}-byte limit.",
            path.display()
        ));
    }
    Ok(Some(bytes))
}

pub(crate) fn hash_file(path: &Path) -> Result<String, String> {
    validate_directory(path.parent().ok_or("Invalid file path")?)?;
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("Could not inspect {}: {error}", path.display()))?;
    reject_linked_path(path, &metadata)?;
    if !metadata.is_file() {
        return Err(format!("Expected an ordinary file at {}", path.display()));
    }
    let file =
        File::open(path).map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    let before = KNOWN
        .with(|known| known.borrow().is_some())
        .then(|| stamp(&file));
    let hash = sha256_reader(&file)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    if let Some(Some(before)) = before {
        if stamp(&file).as_ref() == Some(&before) {
            KNOWN.with(|known| {
                if let Some(known) = known.borrow_mut().as_mut() {
                    known.insert(before, hash.clone());
                }
            });
        }
    }
    Ok(hash)
}

pub(crate) fn target_hash(root: &Path, relative: &Path) -> Result<Option<String>, String> {
    if validate_target(root, relative)? {
        hash_file(&root.join(relative)).map(Some)
    } else {
        Ok(None)
    }
}

thread_local! {
    static KNOWN: RefCell<Option<HashMap<Stamp, String>>> = const { RefCell::new(None) };
}

// Which file this is, its size and its times, as its open handle reports them: last write and creation on Windows,
// modification and status change elsewhere.
#[derive(PartialEq, Eq, Hash)]
struct Stamp {
    volume: u64,
    file: u64,
    size: u64,
    times: [i64; 4],
}

#[cfg(windows)]
fn stamp(file: &File) -> Option<Stamp> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    };
    let mut information = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle() as isize), &mut information) }
        .as_bool()
        .then(|| {
            let join = |high: u32, low: u32| (u64::from(high) << 32) | u64::from(low);
            let written = &information.ftLastWriteTime;
            let created = &information.ftCreationTime;
            Stamp {
                volume: u64::from(information.dwVolumeSerialNumber),
                file: join(information.nFileIndexHigh, information.nFileIndexLow),
                size: join(information.nFileSizeHigh, information.nFileSizeLow),
                times: [
                    join(written.dwHighDateTime, written.dwLowDateTime) as i64,
                    join(created.dwHighDateTime, created.dwLowDateTime) as i64,
                    0,
                    0,
                ],
            }
        })
}

#[cfg(unix)]
fn stamp(file: &File) -> Option<Stamp> {
    use std::os::unix::fs::MetadataExt;
    let metadata = file.metadata().ok()?;
    Some(Stamp {
        volume: metadata.dev(),
        file: metadata.ino(),
        size: metadata.size(),
        times: [
            metadata.mtime(),
            metadata.mtime_nsec(),
            metadata.ctime(),
            metadata.ctime_nsec(),
        ],
    })
}

/// While it lives, files this thread hashes are remembered by identity and last change, and `known_target_hash`
/// reuses a hash when the file hasn't changed since. An install holds the update lock with the game stopped and checks
/// the same installed files again after every package; this keeps that from reading them all again each time.
pub(crate) struct KnownHashes {
    owner: bool,
}

pub(crate) fn remember_hashes() -> KnownHashes {
    KNOWN.with(|known| {
        let mut known = known.borrow_mut();
        let owner = known.is_none();
        known.get_or_insert_with(HashMap::new);
        KnownHashes { owner }
    })
}

impl Drop for KnownHashes {
    fn drop(&mut self) {
        if self.owner {
            KNOWN.with(|known| *known.borrow_mut() = None);
        }
    }
}

/// `target_hash`, reusing the hash of a file read earlier under `remember_hashes` when the file hasn't changed since.
pub(crate) fn known_target_hash(root: &Path, relative: &Path) -> Result<Option<String>, String> {
    if !validate_target(root, relative)? {
        return Ok(None);
    }
    let path = root.join(relative);
    if KNOWN.with(|known| known.borrow().is_some()) {
        let file = File::open(&path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
        if let Some(stamp) = stamp(&file) {
            let found = KNOWN.with(|known| {
                known
                    .borrow()
                    .as_ref()
                    .and_then(|known| known.get(&stamp).cloned())
            });
            if found.is_some() {
                return Ok(found);
            }
        }
    }
    hash_file(&path).map(Some)
}

pub(crate) fn durable_rename(
    source: &Path,
    destination: &Path,
    replace: bool,
) -> Result<(), String> {
    move_durably(source, destination, replace).map_err(|error| {
        format!(
            "Could not move {} to {}: {error}",
            source.display(),
            destination.display()
        )
    })
}

pub(crate) fn move_durably(
    source: &Path,
    destination: &Path,
    replace: bool,
) -> std::io::Result<()> {
    #[cfg(windows)]
    let result = {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::{
            MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
        };
        let from: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
        let to: Vec<u16> = destination
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect();
        let flags = if replace {
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH
        } else {
            MOVEFILE_WRITE_THROUGH
        };
        // Both paths are on the same volume. Write-through makes a published file
        // durable before anything that depends on it changes.
        if unsafe { MoveFileExW(PCWSTR(from.as_ptr()), PCWSTR(to.as_ptr()), flags) }.as_bool() {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error())
        }
    };
    #[cfg(not(windows))]
    let result = (|| {
        if replace {
            fs::rename(source, destination)?;
        } else {
            // Publishing a link fails atomically if another writer created the
            // destination; do not emulate this with an exists-then-rename check.
            fs::hard_link(source, destination)?;
            fs::remove_file(source)?;
        }
        if let Some(parent) = destination.parent() {
            File::open(parent)?.sync_all()?;
        }
        if source.parent() != destination.parent() {
            if let Some(parent) = source.parent() {
                File::open(parent)?.sync_all()?;
            }
        }
        Ok::<(), std::io::Error>(())
    })();
    result
}

/// Writes a new file and refuses when there is one already.
pub(crate) fn write_durable(folder: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    publish(folder, name, bytes, false)
}

/// Writes a file, or replaces the one that is there in one step.
pub(crate) fn replace_durable(folder: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    publish(folder, name, bytes, true)
}

fn publish(folder: &Path, name: &str, bytes: &[u8], replace: bool) -> Result<(), String> {
    validate_target(folder, Path::new(name))?;
    let mut temporary = tempfile::Builder::new()
        .prefix("pending-")
        .tempfile_in(folder)
        .map_err(|error| error.to_string())?;
    temporary
        .write_all(bytes)
        .and_then(|_| temporary.as_file().sync_all())
        .map_err(|error| error.to_string())?;
    let temporary = temporary.into_temp_path();
    durable_rename(&temporary, &folder.join(name), replace)
}

pub(crate) fn copy_durable(source: &Path, destination: &Path) -> Result<(), String> {
    let folder = destination.parent().ok_or("Invalid backup folder")?;
    validate_directory(folder)?;
    let temporary = tempfile::Builder::new()
        .prefix("pending-")
        .tempfile_in(folder)
        .map_err(|error| error.to_string())?;
    fs::copy(source, temporary.path())
        .map_err(|error| format!("Could not back up {}: {error}", source.display()))?;
    temporary
        .as_file()
        .sync_all()
        .map_err(|error| error.to_string())?;
    let temporary = temporary.into_temp_path();
    durable_rename(&temporary, destination, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashing::sha256_hex;

    #[test]
    fn replaces_a_file_only_when_told_to() {
        let folder = tempfile::tempdir().unwrap();
        replace_durable(folder.path(), "a.txt", b"first").unwrap();
        replace_durable(folder.path(), "a.txt", b"second").unwrap();
        write_durable(folder.path(), "a.txt", b"third").unwrap_err();
        assert_eq!(fs::read(folder.path().join("a.txt")).unwrap(), b"second");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[test]
    fn remembers_a_hash_until_the_file_changes() {
        let folder = tempfile::tempdir().unwrap();
        let (root, name) = (folder.path(), Path::new("a.bin"));
        let path = root.join(name);
        fs::write(&path, b"first").unwrap();
        let known = remember_hashes();
        assert_eq!(
            known_target_hash(root, name).unwrap(),
            Some(sha256_hex(b"first"))
        );
        // A change Windows can't see: same file, size and times. It shows the remembered hash is what comes back.
        #[cfg(windows)]
        {
            let written = fs::metadata(&path).unwrap().modified().unwrap();
            fs::write(&path, b"other").unwrap();
            File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(written)
                .unwrap();
            assert_eq!(
                known_target_hash(root, name).unwrap(),
                Some(sha256_hex(b"first"))
            );
            assert_eq!(target_hash(root, name).unwrap(), Some(sha256_hex(b"other")));
        }
        fs::write(&path, b"longer").unwrap();
        assert_eq!(
            known_target_hash(root, name).unwrap(),
            Some(sha256_hex(b"longer"))
        );
        // A file moved into place keeps the hash it was read with; a new one is read.
        let staged = root.join("staged.bin");
        fs::write(&staged, b"staged").unwrap();
        hash_file(&staged).unwrap();
        fs::rename(&staged, &path).unwrap();
        assert_eq!(
            known_target_hash(root, name).unwrap(),
            Some(sha256_hex(b"staged"))
        );
        drop(known);
        fs::write(&path, b"stage!").unwrap();
        assert_eq!(
            known_target_hash(root, name).unwrap(),
            Some(sha256_hex(b"stage!"))
        );
        assert_eq!(
            known_target_hash(root, Path::new("none.bin")).unwrap(),
            None
        );
    }
}
