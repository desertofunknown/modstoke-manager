use crate::mod_profile::store::{MAX_INDEX_BYTES, STORE_URL};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{ipc::Channel, Manager};

const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;
// The SOTF Mods catalog, modstoke.com's release manifests, Loader packages and store, the Loader's and
// UnityExplorer's GitHub releases, and the storage both redirect to.
const SOURCES: [&str; 9] = [
    "https://sotf-mods.com/mods/",
    "https://r2.sotf-mods.com/",
    "https://modstoke.com/releases/",
    "https://modstoke.com/downloads/loader/",
    STORE_URL,
    "https://github.com/desertofunknown/",
    "https://github.com/ToniMacaroni/UnityExplorer_Sons/releases/",
    "https://release-assets.githubusercontent.com/",
    "https://objects.githubusercontent.com/",
];

// Where store files are looked for before STORE_URL. Only files named by their hash come from here, never an index.
// A build made for a local mirror has nothing but the mirror.
const FILES_URL: Option<&str> = match option_env!("MODSTOKE_STORE_URL") {
    Some(_) => None,
    None => Some("https://files.modstoke.com/store/"),
};
// How long a source that can't be reached is left out, unless it names a time itself.
const REST: Duration = Duration::from_secs(300);
const MAX_REST: Duration = Duration::from_secs(1800);
static RESTING: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());

#[derive(Clone, Serialize)]
pub struct DownloadProgress {
    pub(crate) received: u64,
    pub(crate) total: Option<u64>,
}

// On Windows the app cache is also where the webview keeps its profile, so the webview only gets this
// one subfolder of it.
pub fn folder(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    Ok(app
        .path()
        .app_cache_dir()
        .map_err(|error| error.to_string())?
        .join("downloads"))
}

// The URL crate has already resolved dot segments and lowercased the host, so a prefix check holds.
fn trusted(url: &reqwest::Url) -> bool {
    SOURCES
        .iter()
        .any(|source| url.as_str().starts_with(source))
}

fn too_large() -> String {
    "The download is larger than the Manager accepts.".into()
}

// One client for everything, so the hundreds of small files of an install share a few connections.
fn client() -> Result<&'static reqwest::Client, String> {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    if let Some(client) = CLIENT.get() {
        return Ok(client);
    }
    let client = reqwest::Client::builder()
        .user_agent(concat!("Modstoke-Manager/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(60))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 10 {
                attempt.error("too many redirects")
            } else if trusted(attempt.url()) {
                attempt.follow()
            } else {
                let host = attempt
                    .url()
                    .host_str()
                    .unwrap_or("an unknown address")
                    .to_owned();
                attempt.error(format!(
                    "redirected to {host}, which is not an allowed download source"
                ))
            }
        }))
        .build()
        .map_err(|error| error.to_string())?;
    Ok(CLIENT.get_or_init(|| client))
}

/// A store channel's index.json, fetched past any cache.
pub(crate) async fn fetch_store_index(channel: &str) -> Result<Vec<u8>, String> {
    fetch_store_file(channel, "index.json", MAX_INDEX_BYTES)
        .await?
        .ok_or_else(|| format!("The {channel} channel has nothing for Sons of the Forest yet."))
}

/// One of a store channel's own files, fetched past any cache; none when the channel doesn't have it.
pub(crate) async fn fetch_store_file(
    channel: &str,
    name: &str,
    limit: u64,
) -> Result<Option<Vec<u8>>, String> {
    let mut response = client()?
        .get(format!("{STORE_URL}{channel}/{name}"))
        .header(reqwest::header::CACHE_CONTROL, "no-cache")
        .send()
        .await
        .map_err(|error| format!("The Modstoke store could not be reached: {error}"))?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !response.status().is_success() {
        return Err(format!(
            "The Modstoke store answered {}.",
            response.status()
        ));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("The store's {name} could not be read: {error}"))?
    {
        if (bytes.len() + chunk.len()) as u64 > limit {
            return Err(format!(
                "The store's {name} is larger than the Manager accepts."
            ));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(Some(bytes))
}

/// Saves the store blob named `sha256` in `folder` under that name, and only once its bytes have that hash. A partial
/// copy an earlier attempt left is continued where the server allows it. `progress` hears the bytes saved so far.
pub(crate) async fn download_store_blob(
    sha256: &str,
    size: u64,
    folder: &Path,
    progress: impl FnMut(u64) + Send,
) -> Result<(), String> {
    let addresses: Vec<_> = FILES_URL
        .into_iter()
        .chain([STORE_URL])
        .map(|source| format!("{source}blobs/{sha256}"))
        .collect();
    download_verified(&addresses, sha256, size, folder, progress).await
}

fn host(address: &str) -> String {
    reqwest::Url::parse(address)
        .ok()
        .and_then(|url| {
            Some(format!(
                "{}:{}",
                url.host_str()?,
                url.port_or_known_default()?
            ))
        })
        .unwrap_or_default()
}

fn is_resting(host: &str) -> bool {
    let mut resting = RESTING.lock().unwrap_or_else(|error| error.into_inner());
    resting.retain(|(_, until)| *until > Instant::now());
    resting.iter().any(|(known, _)| known == host)
}

fn rest(host: String, pause: Duration) {
    let mut resting = RESTING.lock().unwrap_or_else(|error| error.into_inner());
    resting.push((host, Instant::now() + pause.min(MAX_REST)));
}

/// Like download_store_blob, from the first of `addresses` that has the file. One whose server can't be reached or has
/// too much to do is left out for a while when there is another.
pub(crate) async fn download_verified(
    addresses: &[String],
    sha256: &str,
    size: u64,
    folder: &Path,
    mut progress: impl FnMut(u64) + Send,
) -> Result<(), String> {
    if size > MAX_DOWNLOAD_BYTES {
        return Err(too_large());
    }
    let mut failure = String::new();
    for (at, address) in addresses.iter().enumerate() {
        let is_last = at + 1 == addresses.len();
        if !is_last && is_resting(&host(address)) {
            continue;
        }
        match fetch(address, sha256, size, folder, &mut progress).await {
            Ok(()) => return Ok(()),
            Err(failed) => {
                if let Some(pause) = failed.rest.filter(|_| !is_last) {
                    rest(host(address), pause);
                }
                failure = failed.message;
            }
        }
    }
    Err(failure)
}

struct Failed {
    message: String,
    /// The server itself is the trouble, and how long to leave it alone.
    rest: Option<Duration>,
}

impl From<String> for Failed {
    fn from(message: String) -> Self {
        Failed {
            message,
            rest: None,
        }
    }
}

fn unreachable(error: reqwest::Error) -> Failed {
    Failed {
        message: format!("The download failed: {error}"),
        rest: Some(REST),
    }
}

async fn fetch(
    address: &str,
    sha256: &str,
    size: u64,
    folder: &Path,
    progress: &mut (dyn FnMut(u64) + Send),
) -> Result<(), Failed> {
    let partial = folder.join(format!("{sha256}.part"));
    let mut hasher = Sha256::new();
    let mut received = 0u64;
    if let Ok(mut file) = File::open(&partial) {
        let mut buffer = vec![0u8; 1024 * 1024];
        loop {
            let count = file.read(&mut buffer).map_err(|error| error.to_string())?;
            if count == 0 {
                break;
            }
            hasher.update(&buffer[..count]);
            received += count as u64;
        }
    }
    if received > size {
        hasher = Sha256::new();
        received = 0;
    }
    let mut request = client()?.get(address);
    if received > 0 && received < size {
        request = request.header(reqwest::header::RANGE, format!("bytes={received}-"));
    }
    // An empty file needs no download.
    if size == 0 {
        File::create(&partial).map_err(|error| format!("Could not save the download: {error}"))?;
    }
    let mut response = if received == size {
        None
    } else {
        Some(request.send().await.map_err(unreachable)?)
    };
    let resumed = response.as_ref().is_some_and(|response| {
        response.status() == reqwest::StatusCode::PARTIAL_CONTENT
            && response
                .headers()
                .get(reqwest::header::CONTENT_RANGE)
                .and_then(|value| value.to_str().ok())
                .is_some_and(|value| value.starts_with(&format!("bytes {received}-")))
    });
    if let Some(response) = response.as_mut() {
        let status = response.status();
        if !status.is_success() {
            let named = response
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|value| value.to_str().ok()?.parse().ok())
                .map(Duration::from_secs);
            // A 403 is the network in front of the files turning the Manager away, whichever file it asks for.
            let is_refusing = matches!(
                status,
                reqwest::StatusCode::TOO_MANY_REQUESTS | reqwest::StatusCode::FORBIDDEN
            );
            return Err(Failed {
                message: format!("The download failed: {status}"),
                rest: (is_refusing || status.is_server_error()).then(|| named.unwrap_or(REST)),
            });
        }
        let mut file = if resumed {
            OpenOptions::new().append(true).open(&partial)
        } else {
            hasher = Sha256::new();
            received = 0;
            File::create(&partial)
        }
        .map_err(|error| format!("Could not save the download: {error}"))?;
        let mut reported = received;
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| format!("The download failed: {error}"))?
        {
            received += chunk.len() as u64;
            if received > size {
                let _ = fs::remove_file(&partial);
                return Err("The store sent more bytes than its index lists."
                    .to_owned()
                    .into());
            }
            hasher.update(&chunk);
            file.write_all(&chunk)
                .map_err(|error| format!("Could not save the download: {error}"))?;
            if received - reported >= 256 * 1024 {
                reported = received;
                progress(received);
            }
        }
        file.sync_all()
            .map_err(|error| format!("Could not save the download: {error}"))?;
    }
    progress(received);
    if received != size || format!("{:x}", hasher.finalize()) != sha256 {
        let _ = fs::remove_file(&partial);
        return Err(format!(
            "The store's copy of {sha256} does not match its SHA-256 and was discarded. Check again and retry."
        )
        .into());
    }
    fs::rename(&partial, folder.join(sha256))
        .map_err(|error| format!("Could not save the download: {error}").into())
}

// Saves an archive to the downloads folder and returns its path; the caller removes it after installing.
// When the publisher lists a SHA-256, it is checked here against the same bytes that get installed.
#[tauri::command]
pub async fn download_to_cache(
    app: tauri::AppHandle,
    url: String,
    sha256: Option<String>,
    on_progress: Channel<DownloadProgress>,
) -> Result<String, String> {
    let url = reqwest::Url::parse(&url).map_err(|_| "The download link is not valid.")?;
    if !trusted(&url) {
        return Err(format!(
            "Downloads from {} are not allowed.",
            url.host_str().unwrap_or("this address")
        ));
    }
    let mut response = client()?
        .get(url)
        .send()
        .await
        .map_err(|error| format!("The download failed: {error}"))?;
    if !response.status().is_success() {
        return Err(format!("The download failed: {}", response.status()));
    }
    let total = response.content_length();
    if total.is_some_and(|size| size > MAX_DOWNLOAD_BYTES) {
        return Err(too_large());
    }

    let folder = folder(&app)?;
    fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let mut file = tempfile::Builder::new()
        .prefix("download-")
        .suffix(".tmp")
        .tempfile_in(&folder)
        .map_err(|error| format!("Could not create a download file: {error}"))?;
    let mut hasher = Sha256::new();
    let (mut received, mut reported) = (0u64, 0u64);
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("The download failed: {error}"))?
    {
        received += chunk.len() as u64;
        if received > MAX_DOWNLOAD_BYTES {
            return Err(too_large());
        }
        hasher.update(&chunk);
        file.write_all(&chunk)
            .map_err(|error| format!("Could not save the download: {error}"))?;
        if received - reported >= 256 * 1024 {
            reported = received;
            let _ = on_progress.send(DownloadProgress { received, total });
        }
    }
    let _ = on_progress.send(DownloadProgress { received, total });

    if let Some(expected) = sha256 {
        let actual = format!("{:x}", hasher.finalize());
        if !actual.eq_ignore_ascii_case(expected.trim()) {
            return Err(format!("The download does not match its published hash. Expected {expected}, got {actual}."));
        }
    }
    file.as_file()
        .sync_all()
        .map_err(|error| format!("Could not save the download: {error}"))?;
    let (_, path) = file
        .keep()
        .map_err(|error| format!("Could not save the download: {error}"))?;
    Ok(path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashing::sha256_hex;
    use crate::mod_profile::store::{download_all, RETRY_DELAYS};
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    type Answer = fn(from: usize, bytes: &[u8]) -> Vec<u8>;

    fn whole(from: usize, bytes: &[u8]) -> Vec<u8> {
        let mut answer = match from {
            0 => format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", bytes.len()),
            _ => format!(
                "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {from}-{}/{}\r\nContent-Length: {}\r\n\r\n",
                bytes.len() - 1,
                bytes.len(),
                bytes.len() - from
            ),
        }
        .into_bytes();
        answer.extend(&bytes[from..]);
        answer
    }

    /// A server of one file, and the byte each request started from. Every connection takes one request.
    fn serve(bytes: Vec<u8>, answer: Answer) -> (String, Arc<Mutex<Vec<usize>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/file", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let heard = asked.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut from = 0;
                for line in BufReader::new(stream.try_clone().unwrap())
                    .lines()
                    .map_while(Result::ok)
                {
                    if line.is_empty() {
                        break;
                    }
                    if let Some(range) = line.to_lowercase().strip_prefix("range: bytes=") {
                        from = range.trim_end_matches('-').parse().unwrap();
                    }
                }
                heard.lock().unwrap().push(from);
                let _ = stream.write_all(&answer(from, &bytes));
            }
        });
        (address, asked)
    }

    fn download(addresses: &[&str], bytes: &[u8], folder: &Path) -> Result<(), String> {
        let addresses: Vec<_> = addresses
            .iter()
            .map(|address| address.to_string())
            .collect();
        let sha256 = sha256_hex(bytes);
        tauri::async_runtime::block_on(download_verified(
            &addresses,
            &sha256,
            bytes.len() as u64,
            folder,
            |_| {},
        ))?;
        assert_eq!(fs::read(folder.join(sha256)).unwrap(), bytes);
        Ok(())
    }

    fn sample() -> Vec<u8> {
        (0..300_000u32)
            .flat_map(|number| number.to_le_bytes())
            .collect()
    }

    #[test]
    fn the_second_source_carries_on_where_the_first_broke_off() {
        let folder = tempfile::tempdir().unwrap();
        let bytes = sample();
        let (first, _) = serve(bytes.clone(), |from, bytes| {
            let mut answer = whole(from, bytes);
            answer.truncate(answer.len() / 2);
            answer
        });
        let (second, asked) = serve(bytes.clone(), whole);
        download(&[&first, &second], &bytes, folder.path()).unwrap();
        let from = asked.lock().unwrap()[0];
        assert!(from > 0 && from < bytes.len(), "started at {from}");
    }

    #[test]
    fn a_wrong_copy_is_thrown_away_and_the_next_source_asked() {
        let folder = tempfile::tempdir().unwrap();
        let bytes = sample();
        let (first, _) = serve(vec![7; bytes.len()], whole);
        let (second, asked) = serve(bytes.clone(), whole);
        assert!(download(&[&first], &bytes, folder.path()).is_err());
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
        download(&[&first, &second], &bytes, folder.path()).unwrap();
        assert_eq!(*asked.lock().unwrap(), [0]);
    }

    #[test]
    fn a_source_that_is_down_or_busy_is_left_alone_for_a_while() {
        let folder = tempfile::tempdir().unwrap();
        let bytes = sample();
        let (busy, asked) = serve(Vec::new(), |_, _| {
            b"HTTP/1.1 503 Busy\r\nRetry-After: 60\r\nContent-Length: 0\r\n\r\n".to_vec()
        });
        let gone = format!(
            "http://{}/file",
            TcpListener::bind("127.0.0.1:0")
                .unwrap()
                .local_addr()
                .unwrap()
        );
        let (second, _) = serve(bytes.clone(), whole);
        for other in [bytes.clone(), bytes[4..].to_vec()] {
            let (second, _) = serve(other.clone(), whole);
            download(&[&busy, &gone, &second], &other, folder.path()).unwrap();
        }
        assert_eq!(asked.lock().unwrap().len(), 1);
        assert!(
            is_resting(&host(&busy)) && is_resting(&host(&gone)) && !is_resting(&host(&second))
        );
        // With nowhere else to go, it is asked all the same.
        assert!(download(&[&busy], &bytes[8..], folder.path()).is_err());
        assert_eq!(asked.lock().unwrap().len(), 2);
    }

    #[test]
    fn a_missing_file_says_nothing_about_the_source() {
        let folder = tempfile::tempdir().unwrap();
        let bytes = sample();
        let (first, _) = serve(Vec::new(), |_, _| {
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_vec()
        });
        let (second, _) = serve(bytes.clone(), whole);
        download(&[&first, &second], &bytes, folder.path()).unwrap();
        assert!(!is_resting(&host(&first)));
    }

    #[test]
    #[ignore = "downloads about 190 MB from modstoke.com"]
    fn the_real_store_serves_whole_files_and_the_rest_of_broken_ones() {
        let index = tauri::async_runtime::block_on(fetch_store_index("test")).unwrap();
        let index: serde_json::Value = serde_json::from_slice(&index).unwrap();
        let mut files: Vec<(String, u64)> = std::iter::once(&index["loader"])
            .chain(index["mods"].as_array().unwrap())
            .flat_map(|package| package["files"].as_array().unwrap())
            .map(|file| {
                (
                    file["sha256"].as_str().unwrap().to_owned(),
                    file["size"].as_u64().unwrap(),
                )
            })
            .collect();
        files.sort();
        files.dedup();
        let (small, large): (Vec<_>, Vec<_>) = files
            .into_iter()
            .filter(|(_, size)| *size < 40_000_000)
            .partition(|(_, size)| *size < 20_000_000);
        let files: Vec<_> = small
            .into_iter()
            .take(200)
            .chain(large.into_iter().take(2))
            .collect();
        for source in [FILES_URL.unwrap(), STORE_URL] {
            let folder = tempfile::tempdir().unwrap();
            let started = Instant::now();
            let get = || {
                let fetch = |sha256: &str, size: u64, report: &mut (dyn FnMut(u64) + Send)| {
                    let half = size / 2 * u64::from(folder.path().join(sha256).exists());
                    let address = [format!("{source}blobs/{sha256}")];
                    let heard = |received| {
                        assert!(received >= half, "{sha256} started over");
                        report(received);
                    };
                    let download = download_verified(&address, sha256, size, folder.path(), heard);
                    tauri::async_runtime::block_on(download)
                };
                download_all(&files, &RETRY_DELAYS, &fetch, &mut |_, _, _| {}).unwrap()
            };
            let (_, bytes) = get();
            println!("{source}: {bytes} bytes in {:?}", started.elapsed());
            // Again from the middle of each, as after a dropped connection.
            for (sha256, size) in &files {
                let whole = fs::read(folder.path().join(sha256)).unwrap();
                let part = folder.path().join(format!("{sha256}.part"));
                fs::write(part, &whole[..*size as usize / 2]).unwrap();
            }
            get();
        }
    }
}
