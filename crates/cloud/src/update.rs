//! Release manifest and verified download used by the app's auto-updater.

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
    time::Duration,
};

fn releases() -> String {
    let custom = std::env::var("TELINHA_RELEASES_URL").ok().or_else(|| option_env!("TELINHA_RELEASES_URL").map(str::to_string));
    let custom = custom.map(|url| url.trim().trim_end_matches('/').to_string());
    custom.filter(|url| !url.is_empty()).unwrap_or_else(|| "https://github.com/epitaphwastakenn/Telinha/releases".into())
}

fn public_key() -> &'static str {
    "883e0e53c18488891140c8dc1146aa209f43b656b1abc3a662c70a458fcbf355"
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Android,
}

impl Platform {
    fn manifest(self) -> &'static str {
        match self {
            Platform::Windows => "latest.json",
            Platform::Android => "latest-android.json",
        }
    }

    fn asset(self) -> &'static str {
        match self {
            Platform::Windows => "Telinha.exe",
            Platform::Android => "Telinha.apk",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Platform::Windows => "telinha-release",
            Platform::Android => "telinha-release-android",
        }
    }
}

/// Contents of `latest.json`, published next to the executable in each release.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ReleaseManifest {
    pub version: String,
    pub sha256: String,
    pub size: u64,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub signature: String,
}

/// Parses "1.2.3" or "1.2.3.4" (ignoring any "v" prefix or suffix after "-"). A build
/// number after "+" is the fourth part, so Cargo's "0.9.2+1" reads as "0.9.2.1".
pub fn parse_version(value: &str) -> Option<(u64, u64, u64, u64)> {
    let core = value.trim().trim_start_matches('v');
    let core = core.split('-').next()?;
    let mut parts = core.split(['.', '+']).map(|p| p.parse::<u64>().ok());
    let major = parts.next()??;
    let mut next = || parts.next().unwrap_or(Some(0));
    Some((major, next()?, next()?, next()?))
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    matches!((parse_version(candidate), parse_version(current)), (Some(a), Some(b)) if a > b)
}

fn agent(read_timeout: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(4))
        .timeout_read(read_timeout)
        .build()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let text = text.trim();
    if text.len() % 2 != 0 || !text.is_ascii() {
        return None;
    }
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok()).collect()
}

fn signed_text(manifest: &ReleaseManifest, platform: Platform) -> String {
    format!("{}\n{}\n{}\n{}", platform.label(), manifest.version.trim(), manifest.sha256.trim().to_ascii_lowercase(), manifest.size)
}

fn verify(manifest: &ReleaseManifest, platform: Platform, key: &str) -> Result<()> {
    let plain = manifest.version.chars().all(|c| c.is_ascii_digit() || c == '.');
    ensure!(plain && parse_version(&manifest.version).is_some(), "manifesto de atualização com versão inválida");
    let key = unhex(key).context("chave de atualização inválida")?;
    let signature = unhex(&manifest.signature).context("a atualização não está assinada")?;
    let check = ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key);
    if check.verify(signed_text(manifest, platform).as_bytes(), &signature).is_err() {
        bail!("a assinatura da atualização não confere");
    }
    Ok(())
}

/// Returns the published release, or `None` when nothing is published yet.
pub fn latest_release() -> Result<Option<ReleaseManifest>> {
    latest_for(Platform::Windows)
}

pub fn latest_for(platform: Platform) -> Result<Option<ReleaseManifest>> {
    let manifest: ReleaseManifest = match agent(Duration::from_secs(6)).get(&format!("{}/latest/download/{}", releases(), platform.manifest())).call() {
        Ok(response) => response.into_json().context("manifesto de atualização inválido")?,
        Err(ureq::Error::Status(404, _)) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    verify(&manifest, platform, public_key())?;
    Ok(Some(manifest))
}

/// Streams the latest executable to `path`, reporting progress in 0..=1, and
/// rejects the file unless its size and SHA-256 match the manifest.
pub fn download_release(
    manifest: &ReleaseManifest,
    path: &Path,
    progress: impl FnMut(f32),
) -> Result<()> {
    download_for(Platform::Windows, manifest, path, progress)
}

pub fn download_for(platform: Platform, manifest: &ReleaseManifest, path: &Path, mut progress: impl FnMut(f32)) -> Result<()> {
    verify(manifest, platform, public_key())?;
    let response = agent(Duration::from_secs(30))
        .get(&format!("{}/download/v{}/{}", releases(), manifest.version.trim(), platform.asset()))
        .call()
        .context("falha ao baixar a atualização")?;
    let mut reader = response.into_reader();
    let mut file = File::create(path).context("sem permissão para gravar a atualização")?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    let mut received = 0u64;
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        file.write_all(&buffer[..read])?;
        received += read as u64;
        ensure!(received <= manifest.size, "a atualização é maior do que o esperado");
        progress(received as f32 / manifest.size.max(1) as f32);
    }
    file.sync_all()?;
    ensure!(received == manifest.size, "download da atualização incompleto");
    let digest: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    ensure!(
        digest.eq_ignore_ascii_case(manifest.sha256.trim()),
        "a assinatura SHA-256 da atualização não confere"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_numerically() {
        assert!(is_newer("0.2.0", "0.1.9"));
        assert!(is_newer("v1.10.0", "1.9.3"));
        assert!(is_newer("0.1.1", "0.1"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
        assert!(!is_newer("lixo", "0.1.0"));
        assert_eq!(parse_version("1.2.3-beta"), Some((1, 2, 3, 0)));
        assert!(is_newer("0.9.2.1", "0.9.2"));
        assert!(is_newer("0.9.3", "0.9.2.1"));
        assert!(!is_newer("0.9.2", "0.9.2.1"));
        assert_eq!(parse_version("0.9.2+1"), parse_version("0.9.2.1"));
    }

    fn sample() -> ReleaseManifest {
        ReleaseManifest {
            version: "0.0.1".into(),
            sha256: "ab".repeat(32),
            size: 1,
            notes: String::new(),
            signature: "09c78120aeb200dd5e38c92e5fd8e11de40ab50996f1eeef8f86109b861c3f47de0bab48812d08a2db2dcf7a7e725de5edfb31551d667446fa12de10c5a3630b".into(),
        }
    }

    #[test]
    fn accepts_only_signed_releases() {
        let windows = Platform::Windows;
        assert!(verify(&sample(), windows, public_key()).is_ok());
        assert!(verify(&sample(), Platform::Android, public_key()).is_err());
        assert!(verify(&ReleaseManifest { size: 2, ..sample() }, windows, public_key()).is_err());
        assert!(verify(&ReleaseManifest { version: "0.0.2".into(), ..sample() }, windows, public_key()).is_err());
        assert!(verify(&ReleaseManifest { sha256: "cd".repeat(32), ..sample() }, windows, public_key()).is_err());
        assert!(verify(&ReleaseManifest { signature: String::new(), ..sample() }, windows, public_key()).is_err());
        assert!(verify(&ReleaseManifest { version: "0.0.1/../x".into(), ..sample() }, windows, public_key()).is_err());
        assert!(verify(&sample(), windows, &"00".repeat(32)).is_err());
    }

    #[test]
    #[ignore]
    fn published_releases_verify() {
        for platform in [Platform::Windows, Platform::Android] {
            let manifest = latest_for(platform).unwrap().expect("nenhuma versão publicada");
            let path = std::env::temp_dir().join(format!("telinha-published-{}", platform.asset()));
            download_for(platform, &manifest, &path, |_| {}).unwrap();
            assert_eq!(std::fs::metadata(&path).unwrap().len(), manifest.size);
            let _ = std::fs::remove_file(&path);
            println!("{platform:?} {} ({} bytes)", manifest.version, manifest.size);
        }
    }
}
