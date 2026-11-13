use crate::packages::{PackageArtifact, PackageStatus};
use reqwest::{StatusCode, blocking::Client, header};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Once,
    time::Duration,
};
use sysinfo::Disks;

const BUFFER_SIZE: usize = 256 * 1024;
const FREE_SPACE_RESERVE: u64 = 64 * 1024 * 1024;

fn ensure_tls_crypto_provider() {
    static INITIALIZE: Once = Once::new();
    INITIALIZE.call_once(|| {
        // reqwest's rustls-no-provider feature lets Beatforge select Ring and
        // avoids an unnecessary native AWS-LC build in the Windows installer
        // toolchain. An already-installed provider is also valid.
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageProgressEvent {
    pub package_id: String,
    pub status: PackageStatus,
    pub progress: u8,
    pub bytes_downloaded: u64,
    pub size_bytes: u64,
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|error| {
        format!(
            "Failed to open {} for verification: {error}",
            path.display()
        )
    })?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; BUFFER_SIZE];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| format!("Failed to verify {}: {error}", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

pub fn verify_artifact(path: &Path, artifact: &PackageArtifact) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("Failed to inspect {}: {error}", path.display()))?;
    if !metadata.file_type().is_file() {
        return Err(format!(
            "Package artifact must be a regular file: {}",
            path.display()
        ));
    }
    let size = metadata.len();
    if size != artifact.size_bytes {
        return Err(format!(
            "Size mismatch for {}: expected {}, received {size}",
            path.display(),
            artifact.size_bytes
        ));
    }
    let actual = sha256_file(path)?;
    if !actual.eq_ignore_ascii_case(&artifact.sha256) {
        return Err(format!(
            "SHA-256 mismatch for {}: expected {}, received {actual}",
            path.display(),
            artifact.sha256
        ));
    }
    Ok(())
}

fn available_space(path: &Path) -> Result<u64, String> {
    let disks = Disks::new_with_refreshed_list();
    disks
        .list()
        .iter()
        .filter(|disk| path.starts_with(disk.mount_point()))
        .max_by_key(|disk| disk.mount_point().components().count())
        .map(|disk| disk.available_space())
        .ok_or_else(|| {
            format!(
                "Could not determine available disk space for {}",
                path.display()
            )
        })
}

fn check_disk_space(destination: &Path, remaining_bytes: u64) -> Result<(), String> {
    let available = available_space(destination)?;
    ensure_disk_space(available, remaining_bytes)
}

fn ensure_disk_space(available: u64, remaining_bytes: u64) -> Result<(), String> {
    let required = remaining_bytes.saturating_add(FREE_SPACE_RESERVE);
    if available < required {
        return Err(format!(
            "Not enough disk space: {} MB required, {} MB available",
            required.div_ceil(1024 * 1024),
            available / 1024 / 1024
        ));
    }
    Ok(())
}

fn progress(downloaded: u64, total: u64) -> u8 {
    if total == 0 {
        return 0;
    }
    ((downloaded.saturating_mul(100) / total).min(100)) as u8
}

pub fn download_artifact<F>(
    package_id: &str,
    artifact: &PackageArtifact,
    destination: &Path,
    mut on_event: F,
) -> Result<PathBuf, String>
where
    F: FnMut(PackageProgressEvent) -> Result<(), String>,
{
    fs::create_dir_all(destination).map_err(|error| {
        format!(
            "Failed to create download directory {}: {error}",
            destination.display()
        )
    })?;
    let final_path = destination.join(&artifact.file_name);
    let part_path = destination.join(format!("{}.part", artifact.file_name));

    if final_path.exists() {
        let metadata = fs::metadata(&final_path).map_err(|error| error.to_string())?;
        if metadata.len() == artifact.size_bytes
            && sha256_file(&final_path)?.eq_ignore_ascii_case(&artifact.sha256)
        {
            on_event(PackageProgressEvent {
                package_id: package_id.into(),
                status: PackageStatus::Verifying,
                progress: 100,
                bytes_downloaded: artifact.size_bytes,
                size_bytes: artifact.size_bytes,
            })?;
            return Ok(final_path);
        }
        fs::remove_file(&final_path).map_err(|error| {
            format!(
                "Failed to remove invalid artifact {}: {error}",
                final_path.display()
            )
        })?;
    }

    let mut downloaded = fs::metadata(&part_path)
        .map(|value| value.len())
        .unwrap_or(0);
    if downloaded > artifact.size_bytes {
        fs::remove_file(&part_path)
            .map_err(|error| format!("Failed to remove oversized partial download: {error}"))?;
        downloaded = 0;
    }
    check_disk_space(destination, artifact.size_bytes.saturating_sub(downloaded))?;

    if downloaded < artifact.size_bytes {
        ensure_tls_crypto_provider();
        let mut client = Client::builder()
            .connect_timeout(Duration::from_secs(30))
            .timeout(Duration::from_secs(6 * 60 * 60));
        if cfg!(test) {
            // Local fixture servers must not be routed through the user's Windows proxy.
            client = client.no_proxy();
        }
        let client = client
            .build()
            .map_err(|error| format!("Failed to initialize downloader: {error}"))?;
        let mut request = client.get(&artifact.url);
        if downloaded > 0 {
            request = request.header(header::RANGE, format!("bytes={downloaded}-"));
        }
        let mut response = request
            .send()
            .map_err(|error| format!("Download request failed: {error}"))?;
        if !cfg!(test) && response.url().scheme() != "https" {
            return Err("Download was redirected to an insecure URL".into());
        }

        let append = downloaded > 0 && response.status() == StatusCode::PARTIAL_CONTENT;
        if append {
            let expected_prefix = format!("bytes {downloaded}-");
            let content_range = response
                .headers()
                .get(header::CONTENT_RANGE)
                .and_then(|value| value.to_str().ok())
                .unwrap_or_default();
            if !content_range.starts_with(&expected_prefix) {
                return Err(format!(
                    "Server returned an invalid Content-Range: {content_range}"
                ));
            }
        } else if response.status().is_success() {
            downloaded = 0;
        } else {
            return Err(format!(
                "Download server returned HTTP {}",
                response.status()
            ));
        }

        let mut file = if append {
            OpenOptions::new().append(true).open(&part_path)
        } else {
            File::create(&part_path)
        }
        .map_err(|error| format!("Failed to open partial download: {error}"))?;

        let mut buffer = vec![0; BUFFER_SIZE];
        let mut last_progress = progress(downloaded, artifact.size_bytes);
        on_event(PackageProgressEvent {
            package_id: package_id.into(),
            status: PackageStatus::Downloading,
            progress: last_progress,
            bytes_downloaded: downloaded,
            size_bytes: artifact.size_bytes,
        })?;
        loop {
            let read = response
                .read(&mut buffer)
                .map_err(|error| format!("Download stream failed: {error:?}"))?;
            if read == 0 {
                break;
            }
            file.write_all(&buffer[..read])
                .map_err(|error| format!("Failed to write partial download: {error}"))?;
            downloaded = downloaded.saturating_add(read as u64);
            if downloaded > artifact.size_bytes {
                return Err("Download exceeded the size declared by the manifest".into());
            }
            let current_progress = progress(downloaded, artifact.size_bytes);
            if current_progress != last_progress {
                last_progress = current_progress;
                on_event(PackageProgressEvent {
                    package_id: package_id.into(),
                    status: PackageStatus::Downloading,
                    progress: current_progress,
                    bytes_downloaded: downloaded,
                    size_bytes: artifact.size_bytes,
                })?;
            }
        }
        file.sync_all()
            .map_err(|error| format!("Failed to flush partial download: {error}"))?;
    }

    if downloaded != artifact.size_bytes {
        return Err(format!(
            "Incomplete download: expected {} bytes, received {downloaded}",
            artifact.size_bytes
        ));
    }
    on_event(PackageProgressEvent {
        package_id: package_id.into(),
        status: PackageStatus::Verifying,
        progress: 100,
        bytes_downloaded: downloaded,
        size_bytes: artifact.size_bytes,
    })?;
    let actual_hash = sha256_file(&part_path)?;
    if !actual_hash.eq_ignore_ascii_case(&artifact.sha256) {
        fs::remove_file(&part_path).map_err(|error| {
            format!("Checksum failed and the partial file could not be removed: {error}")
        })?;
        return Err(format!(
            "SHA-256 mismatch: expected {}, received {actual_hash}",
            artifact.sha256
        ));
    }
    fs::rename(&part_path, &final_path)
        .map_err(|error| format!("Failed to finalize verified download: {error}"))?;
    Ok(final_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        net::TcpListener,
        sync::mpsc,
        thread,
        time::{Instant, SystemTime, UNIX_EPOCH},
    };

    fn temp_directory(name: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("beatforge-{name}-{}-{unique}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn hash(data: &[u8]) -> String {
        Sha256::digest(data)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    fn server(data: Vec<u8>) -> (String, mpsc::Receiver<Option<u64>>, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let (sender, receiver) = mpsc::channel();
        let handle = thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(10);
            let (mut stream, range_start) = loop {
                let (mut stream, _) = match listener.accept() {
                    Ok(connection) => connection,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(
                            Instant::now() < deadline,
                            "local fixture server received no request"
                        );
                        thread::sleep(Duration::from_millis(10));
                        continue;
                    }
                    Err(error) => panic!("local fixture server accept failed: {error}"),
                };
                stream.set_nonblocking(false).unwrap();
                let mut request_line = String::new();
                let mut range_start = None;
                {
                    let mut reader = BufReader::new(&mut stream);
                    loop {
                        let mut line = String::new();
                        reader.read_line(&mut line).unwrap();
                        if request_line.is_empty() {
                            request_line.clone_from(&line);
                        }
                        if line == "\r\n" || line.is_empty() {
                            break;
                        }
                        if let Some(value) = line
                            .strip_prefix("range: bytes=")
                            .or_else(|| line.strip_prefix("Range: bytes="))
                        {
                            range_start = value.trim().trim_end_matches('-').parse().ok();
                        }
                    }
                }
                if request_line.starts_with("GET /artifact ") {
                    break (stream, range_start);
                }
            };
            let _ = sender.send(range_start);
            let start = range_start.unwrap_or(0) as usize;
            let body = &data[start..];
            let header = if range_start.is_some() {
                format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\n\r\n",
                    body.len(),
                    start,
                    data.len() - 1,
                    data.len()
                )
            } else {
                format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len())
            };
            stream.write_all(header.as_bytes()).unwrap();
            stream.write_all(body).unwrap();
            stream.flush().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(1)))
                .unwrap();
            let mut buffer = [0_u8; 512];
            while matches!(stream.read(&mut buffer), Ok(bytes_read) if bytes_read > 0) {}
        });
        (format!("http://{address}/artifact"), receiver, handle)
    }

    #[test]
    fn resumes_and_verifies_a_partial_download() {
        let data = vec![0x5a; 32 * 1024];
        let directory = temp_directory("resume");
        fs::write(directory.join("model.bin.part"), &data[..8 * 1024]).unwrap();
        let (url, received_range, server) = server(data.clone());
        let artifact = PackageArtifact {
            url,
            size_bytes: data.len() as u64,
            sha256: hash(&data),
            file_name: "model.bin".into(),
        };
        let mut events = Vec::new();
        let result = download_artifact("test-model", &artifact, &directory, |event| {
            events.push(event);
            Ok(())
        });
        server.join().unwrap();
        let result = result.unwrap();

        assert_eq!(received_range.recv().unwrap(), Some(8 * 1024));
        assert_eq!(fs::read(result).unwrap(), data);
        assert_eq!(events.last().unwrap().status, PackageStatus::Verifying);
        assert!(!directory.join("model.bin.part").exists());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn checksum_failure_does_not_finalize_the_artifact() {
        let data = b"corrupted artifact".to_vec();
        let directory = temp_directory("checksum");
        let (url, _, server) = server(data.clone());
        let artifact = PackageArtifact {
            url,
            size_bytes: data.len() as u64,
            sha256: "0".repeat(64),
            file_name: "model.bin".into(),
        };
        let error = download_artifact("test-model", &artifact, &directory, |_| Ok(())).unwrap_err();
        server.join().unwrap();

        assert!(error.contains("SHA-256 mismatch"), "{error}");
        assert!(!directory.join("model.bin").exists());
        assert!(!directory.join("model.bin.part").exists());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn verified_cached_artifact_is_available_without_network() {
        let data = b"offline cached artifact".to_vec();
        let directory = temp_directory("offline-cache");
        fs::write(directory.join("model.bin"), &data).unwrap();
        let artifact = PackageArtifact {
            url: "https://offline.invalid/model.bin".into(),
            size_bytes: data.len() as u64,
            sha256: hash(&data),
            file_name: "model.bin".into(),
        };
        let mut events = Vec::new();
        let result = download_artifact("test-model", &artifact, &directory, |event| {
            events.push(event);
            Ok(())
        })
        .unwrap();

        assert_eq!(fs::read(result).unwrap(), data);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].status, PackageStatus::Verifying);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn disk_check_keeps_a_safety_reserve() {
        let one_megabyte = 1024 * 1024;
        let error =
            ensure_disk_space(FREE_SPACE_RESERVE + one_megabyte - 1, one_megabyte).unwrap_err();
        assert!(error.contains("Not enough disk space"));
        ensure_disk_space(FREE_SPACE_RESERVE + one_megabyte, one_megabyte).unwrap();
    }
}
