use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};

use crate::extension::ExtensionInfo;

/// Chrome version sent to the update service. The endpoint answers with a CRX
/// only for browser-like requests; the value mostly selects the update channel.
const CHROME_VERSION: &str = "140.0.0.0";
const MAX_CRX_BYTES: u64 = 120 * 1024 * 1024;
const MAX_UNPACKED_BYTES: u64 = 400 * 1024 * 1024;

pub enum DownloadMsg {
    Status(String),
    Done(Result<String, String>),
}

/// Accepts a full Chrome Web Store URL or a bare 32-character extension ID.
pub fn parse_extension_id(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if is_extension_id(trimmed) {
        return Some(trimmed.to_ascii_lowercase());
    }

    trimmed
        .split(|character: char| !character.is_ascii_alphanumeric())
        .find(|part| is_extension_id(part))
        .map(str::to_ascii_lowercase)
}

fn is_extension_id(value: &str) -> bool {
    value.len() == 32
        && value
            .chars()
            .all(|character| ('a'..='p').contains(&character))
}

/// Downloads and installs an extension on a worker thread. Progress and the
/// final folder name are reported through `tx`.
pub fn download_and_install(id: &str, extensions_root: &Path, tx: Sender<DownloadMsg>) {
    let result = install(id, extensions_root, &tx);
    let _ = tx.send(DownloadMsg::Done(
        result.map_err(|error| format!("{error:#}")),
    ));
}

fn install(id: &str, extensions_root: &Path, tx: &Sender<DownloadMsg>) -> Result<String> {
    let _ = tx.send(DownloadMsg::Status(
        "Downloading from Chrome Web Store…".to_string(),
    ));
    let crx = fetch_crx(id)?;

    let _ = tx.send(DownloadMsg::Status("Unpacking extension…".to_string()));
    let payload = crx_payload(&crx)?;

    fs::create_dir_all(extensions_root)
        .with_context(|| format!("could not create {}", extensions_root.display()))?;

    let temp = extensions_root.join(format!(".download-{id}"));
    if temp.exists() {
        fs::remove_dir_all(&temp)
            .with_context(|| format!("could not clean up {}", temp.display()))?;
    }

    let result = (|| -> Result<String> {
        extract_zip(&payload, &temp)?;

        if !temp.join("manifest.json").is_file() {
            bail!("the downloaded archive does not contain manifest.json");
        }

        let info = ExtensionInfo::from_directory(&temp)
            .ok_or_else(|| anyhow!("the downloaded manifest.json could not be read"))?;
        let display_name = if info.name.starts_with(".download-") {
            id.to_string()
        } else {
            info.name
        };

        let folder = safe_folder_name(&display_name, id);
        let destination = extensions_root.join(&folder);
        if destination.exists() {
            bail!(
                "an extension named “{folder}” is already installed; remove it first to reinstall"
            );
        }

        fs::rename(&temp, &destination).with_context(|| {
            format!(
                "could not move the extension into {}",
                destination.display()
            )
        })?;
        Ok(folder)
    })();

    if result.is_err() && temp.exists() {
        let _ = fs::remove_dir_all(&temp);
    }
    result
}

fn fetch_crx(id: &str) -> Result<Vec<u8>> {
    let url = format!(
        "https://clients2.google.com/service/update2/crx?response=redirect\
         &os=win&arch=x64&os_arch=x86_64&nacl_arch=x86-64\
         &prod=chromiumcrx&prodchannel=stable&prodversion={CHROME_VERSION}\
         &acceptformat=crx2,crx3&x=id%3D{id}%26uc"
    );
    let user_agent = format!(
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
         (KHTML, like Gecko) Chrome/{CHROME_VERSION} Safari/537.36"
    );
    let agent = ureq::AgentBuilder::new()
        .user_agent(&user_agent)
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(90))
        .build();

    let response = agent.get(&url).call().map_err(|error| match error {
        ureq::Error::Status(204, _) => anyhow!(
            "Chrome Web Store returned no download (204); the extension may be \
             paid, region-locked or unavailable for this platform"
        ),
        ureq::Error::Status(404, _) => {
            anyhow!("extension {id} was not found on Chrome Web Store (404)")
        }
        ureq::Error::Status(code, _) => {
            anyhow!("Chrome Web Store request failed with HTTP {code}")
        }
        other => anyhow!("Chrome Web Store request failed: {other}"),
    })?;

    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_CRX_BYTES + 1)
        .read_to_end(&mut bytes)
        .context("could not read the downloaded CRX")?;
    if bytes.len() as u64 > MAX_CRX_BYTES {
        bail!("the downloaded CRX is larger than 120 MB");
    }
    Ok(bytes)
}

/// CRX3 is `Cr24`, a little-endian version, a protobuf header length and then
/// the ZIP payload. CRX2 stores the public-key and signature lengths instead.
fn crx_payload(bytes: &[u8]) -> Result<Vec<u8>> {
    if bytes.len() < 16 || &bytes[0..4] != b"Cr24" {
        bail!("the server did not return a CRX archive");
    }

    let version = u32::from_le_bytes(bytes[4..8].try_into().expect("slice length"));
    let start = match version {
        3 => {
            let header_len =
                u32::from_le_bytes(bytes[8..12].try_into().expect("slice length")) as usize;
            12usize
                .checked_add(header_len)
                .ok_or_else(|| anyhow!("invalid CRX header length"))?
        }
        2 => {
            if bytes.len() < 16 {
                bail!("truncated CRX2 header");
            }
            let public_key_len =
                u32::from_le_bytes(bytes[8..12].try_into().expect("slice length")) as usize;
            let signature_len =
                u32::from_le_bytes(bytes[12..16].try_into().expect("slice length")) as usize;
            16usize
                .checked_add(public_key_len)
                .and_then(|value| value.checked_add(signature_len))
                .ok_or_else(|| anyhow!("invalid CRX2 header length"))?
        }
        other => bail!("unsupported CRX version {other}"),
    };

    if start >= bytes.len() {
        bail!("truncated CRX archive");
    }
    Ok(bytes[start..].to_vec())
}

fn extract_zip(payload: &[u8], destination: &Path) -> Result<()> {
    let mut archive =
        zip::ZipArchive::new(Cursor::new(payload)).context("the CRX payload is not a ZIP")?;
    fs::create_dir_all(destination)
        .with_context(|| format!("could not create {}", destination.display()))?;

    let mut total = 0u64;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .with_context(|| format!("could not read ZIP entry {index}"))?;

        let Some(relative) = entry.enclosed_name() else {
            bail!("the archive contains an unsafe path");
        };
        let output = destination.join(relative);

        if entry.is_dir() {
            fs::create_dir_all(&output)?;
            continue;
        }

        total = total
            .checked_add(entry.size())
            .ok_or_else(|| anyhow!("archive size overflow"))?;
        if total > MAX_UNPACKED_BYTES {
            bail!("the archive expands to more than 400 MB");
        }

        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut file = fs::File::create(&output)
            .with_context(|| format!("could not create {}", output.display()))?;
        std::io::copy(&mut entry, &mut file)
            .with_context(|| format!("could not extract {}", output.display()))?;
    }

    Ok(())
}

/// Turns an extension's display name into a folder name that is valid on
/// Windows. Falls back to the extension id.
fn safe_folder_name(name: &str, fallback: &str) -> String {
    let mut cleaned: String = name
        .chars()
        .map(|character| {
            if character.is_alphanumeric() || matches!(character, '-' | '_' | ' ') {
                character
            } else {
                '_'
            }
        })
        .collect();
    cleaned = cleaned.trim().to_string();
    cleaned = cleaned.chars().take(80).collect();
    cleaned = cleaned.trim_end_matches(['.', ' ']).to_string();

    if cleaned.is_empty() {
        cleaned = fallback.to_string();
    }

    let upper = cleaned.to_ascii_uppercase();
    let reserved = matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (upper.len() == 4
            && (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.as_bytes()[3].is_ascii_digit());
    if reserved {
        cleaned.push_str("-extension");
    }

    cleaned
}

pub fn extensions_root(base_dir: &Path) -> PathBuf {
    base_dir.join("extensions")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_ids_and_store_urls() {
        let id = "gighmmpiobklfepjocnamgkkbiglidom";
        assert_eq!(parse_extension_id(id).as_deref(), Some(id));
        assert_eq!(
            parse_extension_id(&format!(
                "https://chromewebstore.google.com/detail/adblock/{id}?hl=en"
            ))
            .as_deref(),
            Some(id)
        );
        assert_eq!(
            parse_extension_id(&format!("  {id}  ")).as_deref(),
            Some(id)
        );
        assert_eq!(
            parse_extension_id("https://example.com/not-an-extension"),
            None
        );
    }

    #[test]
    fn sanitizes_folder_names() {
        assert_eq!(
            safe_folder_name("uBlock Origin Lite", "fallback"),
            "uBlock Origin Lite"
        );
        assert_eq!(safe_folder_name("a/b:c*?", "fallback"), "a_b_c__");
        assert_eq!(safe_folder_name("   ", "fallback"), "fallback");
        assert_eq!(safe_folder_name("CON", "fallback"), "CON-extension");
    }

    #[test]
    #[ignore = "requires network access to the Chrome Web Store update service"]
    fn downloads_and_unpacks_a_public_extension() {
        let root = std::env::temp_dir().join(format!(
            "rustify-store-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_millis()
        ));
        let (sender, _receiver) = std::sync::mpsc::channel();

        // Google Docs Offline: small, public, Manifest V3.
        let folder = install("ghbmnnjooekpmoecnnnilnnbdlolhkhi", &root, &sender)
            .expect("store download should succeed");
        assert!(root.join(&folder).join("manifest.json").is_file());

        let _ = fs::remove_dir_all(&root);
    }
}
