//! Updates: the newest native-v* release on GitHub, and swapping this app for it.
//!
//! Checked a few seconds after starting and then every 6 hours. Updating downloads the release
//! file for this computer, puts the new app where this one is and starts it:
//! - Linux AppImage: the AppImage file is replaced ($APPIMAGE).
//! - Linux tar.gz: the binary is replaced (if its folder is writable).
//! - Windows: the .exe is replaced (the running one is renamed out of the way first).
//! - macOS: the "Jace Social.app" bundle is replaced.

use std::io::Read;
use std::path::{Path, PathBuf};

const REPO: &str = "okjace/jace-social";
const PREFIX: &str = "native-v";

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub page: String,
    pub url: Option<String>,
    pub size: u64,
}

/// "1.2.10" > "1.2.9"
pub fn newer(a: &str, b: &str) -> bool {
    let p = |s: &str| s.split(['.', '-']).take(3).map(|x| x.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    p(a) > p(b)
}

/// The file this kind of install updates from.
fn asset_suffix() -> Option<&'static str> {
    if cfg!(target_os = "linux") {
        Some(if std::env::var_os("APPIMAGE").is_some() { "-x86_64.AppImage" } else { "-linux-x86_64.tar.gz" })
    } else if cfg!(windows) {
        Some("-windows-x86_64.zip")
    } else if cfg!(target_os = "macos") {
        Some("-macos-universal.app.zip")
    } else {
        None
    }
}

/// The newest release if it's newer than this app (None: up to date or can't tell).
pub fn check() -> Option<Release> {
    if std::env::var_os("JACE_API_BASE").is_some() && std::env::var_os("JACE_UPDATE_TEST").is_none() {
        return None; // testing against a mock API: no update prompts over the screenshots
    }
    let agent = crate::api::agent();
    let mut resp = agent
        .get(&format!("https://api.github.com/repos/{REPO}/releases?per_page=30"))
        .header("Accept", "application/vnd.github+json")
        .call()
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let v: serde_json::Value = resp.body_mut().with_config().limit(8 << 20).read_json().ok()?;
    let current = env!("CARGO_PKG_VERSION");
    let best = v
        .as_array()?
        .iter()
        .filter(|r| !r["draft"].as_bool().unwrap_or(false) && !r["prerelease"].as_bool().unwrap_or(false))
        .filter_map(|r| Some((r["tag_name"].as_str()?.strip_prefix(PREFIX)?.to_string(), r)))
        .max_by(|a, b| if newer(&a.0, &b.0) { std::cmp::Ordering::Greater } else if newer(&b.0, &a.0) { std::cmp::Ordering::Less } else { std::cmp::Ordering::Equal })?;
    if !newer(&best.0, current) {
        return None;
    }
    let (version, r) = best;
    let asset = asset_suffix().and_then(|suf| r["assets"].as_array()?.iter().find(|a| a["name"].as_str().is_some_and(|n| n.ends_with(suf))));
    Some(Release {
        version,
        notes: r["body"].as_str().unwrap_or("").to_string(),
        page: r["html_url"].as_str().unwrap_or("").to_string(),
        url: asset.and_then(|a| a["browser_download_url"].as_str()).map(str::to_string),
        size: asset.and_then(|a| a["size"].as_u64()).unwrap_or(0),
    })
}

fn download(url: &str, size: u64) -> Result<Vec<u8>, String> {
    let agent = crate::api::agent();
    let mut resp = agent.get(url).call().map_err(|e| format!("download failed ({e})"))?;
    if !resp.status().is_success() {
        return Err(format!("download failed ({})", resp.status()));
    }
    let data = resp.body_mut().with_config().limit(400 << 20).read_to_vec().map_err(|e| format!("download failed ({e})"))?;
    if size > 0 && data.len() as u64 != size {
        return Err("the download was incomplete".into());
    }
    Ok(data)
}

/// Download and install the release, then start the new version. Ok: quit now.
pub fn apply(r: &Release) -> Result<(), String> {
    let url = r.url.as_deref().ok_or("there's no download for this computer - get it from the release page")?;
    let data = download(url, r.size)?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let started = if cfg!(target_os = "linux") {
        if let Some(app) = std::env::var_os("APPIMAGE").map(PathBuf::from) {
            replace_file(&app, &data, true)?;
            app
        } else {
            let bin = extract_tar_gz(&data, "jace-social")?;
            replace_file(&exe, &bin, true)?;
            exe
        }
    } else if cfg!(windows) {
        let bin = extract_zip(&data, ".exe")?;
        let old = exe.with_extension("old.exe");
        let _ = std::fs::remove_file(&old);
        std::fs::rename(&exe, &old).map_err(|e| format!("can't replace the app ({e})"))?;
        if let Err(e) = std::fs::write(&exe, &bin) {
            let _ = std::fs::rename(&old, &exe);
            return Err(format!("can't write the new app ({e})"));
        }
        exe
    } else {
        // macOS: …/Jace Social.app/Contents/MacOS/jace-social -> the bundle
        let bundle = exe.ancestors().nth(3).ok_or("not inside an app bundle")?.to_path_buf();
        let tmp = std::env::temp_dir().join(format!("jace-social-update-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        let zip = tmp.join("update.zip");
        std::fs::write(&zip, &data).map_err(|e| e.to_string())?;
        let ok = std::process::Command::new("ditto").arg("-x").arg("-k").arg(&zip).arg(&tmp).status().map_err(|e| e.to_string())?;
        if !ok.success() {
            return Err("couldn't unpack the update".into());
        }
        let new = std::fs::read_dir(&tmp).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "app")).ok_or("the update has no app in it")?;
        let old = tmp.join("old.app");
        std::fs::rename(&bundle, &old).map_err(|e| format!("can't replace the app ({e})"))?;
        if let Err(e) = std::fs::rename(&new, &bundle) {
            let _ = std::fs::rename(&old, &bundle);
            return Err(format!("can't move the new app in ({e})"));
        }
        let _ = std::process::Command::new("open").arg("-n").arg(&bundle).spawn();
        return Ok(());
    };
    std::process::Command::new(&started).spawn().map_err(|e| format!("installed, but couldn't start it ({e})"))?;
    Ok(())
}

/// Write next to the old file, then rename over it (the running program keeps its old copy open).
fn replace_file(path: &Path, data: &[u8], exec: bool) -> Result<(), String> {
    let tmp = path.with_extension("new");
    std::fs::write(&tmp, data).map_err(|e| format!("can't write next to the app ({e}) - download it from the release page"))?;
    #[cfg(unix)]
    if exec {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755));
    }
    let _ = exec;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("can't replace the app ({e})")
    })
}

/// Windows: remove the copy left by the last update.
pub fn clean_up() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(exe.with_extension("old.exe"));
    }
}

fn extract_tar_gz(data: &[u8], name: &str) -> Result<Vec<u8>, String> {
    let gz = flate2::read::GzDecoder::new(data);
    let mut ar = tar::Archive::new(gz);
    for e in ar.entries().map_err(|e| e.to_string())? {
        let mut e = e.map_err(|e| e.to_string())?;
        let p = e.path().map_err(|e| e.to_string())?.to_path_buf();
        if p.file_name().is_some_and(|f| f == name) {
            let mut out = Vec::new();
            e.read_to_end(&mut out).map_err(|e| e.to_string())?;
            return Ok(out);
        }
    }
    Err("the update has no app in it".into())
}

fn extract_zip(data: &[u8], suffix: &str) -> Result<Vec<u8>, String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(data)).map_err(|e| e.to_string())?;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        if f.name().to_lowercase().ends_with(suffix) {
            let mut out = Vec::new();
            f.read_to_end(&mut out).map_err(|e| e.to_string())?;
            return Ok(out);
        }
    }
    Err("the update has no app in it".into())
}

#[cfg(test)]
mod tests {
    #[test]
    fn versions() {
        assert!(super::newer("0.2.0", "0.1.9"));
        assert!(super::newer("1.0.10", "1.0.9"));
        assert!(!super::newer("0.1.0", "0.1.0"));
        assert!(!super::newer("0.1.0", "0.2.0"));
    }
}
