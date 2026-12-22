use crate::{AppWindow, signature};
use reqwest::blocking::{Client, Response};
use slint::ComponentHandle;
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
    time::Duration,
};

// Serialize shutdown with the two same-volume renames, without waiting on network I/O.
pub static INSTALLING: std::sync::Mutex<bool> = std::sync::Mutex::new(false);
const LATEST: &str = "https://api.github.com/repos/boranseasonnew/nuvra/releases/latest";
const BASE: &str = "https://github.com/boranseasonnew/nuvra/releases/download";
const NAME: &str = "Nuvra-Windows-x64.exe";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const KEY: &[u8; 32] = include_bytes!("../assets/update.pub");
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn version(s: &str) -> Option<[u32; 3]> {
    let mut v = [0; 3];
    let mut parts = s.split('.');
    for n in &mut v {
        let p = parts.next()?;
        *n = p.parse().ok()?;
        if n.to_string() != p {
            return None;
        }
    }
    parts.next().is_none().then_some(v)
}

fn release(info: &serde_json::Value) -> Result<Option<&str>> {
    if info["draft"] != false || info["prerelease"] != false {
        return Err("not stable".into());
    }
    let next = info["tag_name"]
        .as_str()
        .and_then(|t| t.strip_prefix('v'))
        .ok_or("bad tag")?;
    if version(next).ok_or("bad version")? <= version(CURRENT).ok_or("bad local version")? {
        return Ok(None);
    }
    let assets = info["assets"].as_array().ok_or("no assets")?;
    for file in [NAME.to_string(), format!("{NAME}.sig")] {
        if !assets
            .iter()
            .any(|asset| asset["name"] == file && asset["state"] == "uploaded")
        {
            return Err("incomplete release".into());
        }
    }
    Ok(Some(next))
}

fn read(response: Response, max: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    response
        .error_for_status()?
        .take(max + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max || bytes.is_empty() {
        return Err("invalid size".into());
    }
    Ok(bytes)
}

// A sibling staging folder keeps all renames on the same volume. Never
// overwrite an existing backup, even if another Nuvra process is updating.
fn install(target: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = target
        .parent()
        .ok_or(io::ErrorKind::InvalidInput)?
        .join(format!("Nuvra-backup-{CURRENT}"));
    fs::create_dir(&dir)?;
    let staged = dir.join("update.part");
    let previous = dir.join("Nuvra.exe");
    let result = (|| {
        let mut file = fs::File::create_new(&staged)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        if fs::read(&staged)? != bytes {
            return Err(io::ErrorKind::InvalidData.into());
        }
        fs::rename(target, &previous)?;
        if let Err(e) = fs::rename(&staged, target) {
            fs::rename(&previous, target)?;
            return Err(e);
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(staged);
        let _ = fs::remove_dir(dir);
    }
    result
}

fn download(mut src: impl Read, total: u64, progress: impl Fn(i32)) -> Result<Vec<u8>> {
    const LIMIT: u64 = 128 * 1024 * 1024;
    if !(1..=LIMIT).contains(&total) {
        return Err("unexpected size".into());
    }
    let mut data = Vec::with_capacity(total as usize);
    let mut chunk = [0u8; 65536];
    let mut last = 0;
    loop {
        let n = src.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        if data.len() + n > total as usize {
            return Err("oversized update".into());
        }
        data.extend_from_slice(&chunk[..n]);
        let percent = (100 * data.len() as u64 / total) as i32;
        if percent > last {
            progress(100 + percent);
            last = percent;
        }
    }
    if data.len() != total as usize {
        return Err("incomplete download".into());
    }
    Ok(data)
}
#[test]
fn measured_download() {
    let status = std::cell::Cell::new(0);
    assert!(download(&b"abc"[..], 4, |_| {}).is_err());
    assert!(download(&b"abc"[..], 2, |_| {}).is_err());
    assert_eq!(download(&b"abc"[..], 3, |n| status.set(n)).unwrap(), b"abc");
    assert_eq!(status.get(), 200);
}
fn update(install_now: bool, progress: impl Fn(i32), notes: impl Fn(String)) -> Result<i32> {
    let client = Client::builder()
        .https_only(true)
        .user_agent(concat!("Nuvra/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(150))
        .referer(false)
        .redirect(reqwest::redirect::Policy::custom(|a| {
            if a.previous().len() >= 4
                || !matches!(
                    a.url().host_str(),
                    Some(
                        "github.com"
                            | "release-assets.githubusercontent.com"
                            | "objects.githubusercontent.com"
                    )
                )
            {
                a.stop()
            } else {
                a.follow()
            }
        }))
        .build()?;
    let res = client.get(LATEST).send()?;
    if res.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(2);
    }
    let info: serde_json::Value = serde_json::from_slice(&read(res, 2_000_000)?)?;
    let Some(next) = release(&info)? else {
        return Ok(2);
    };
    let description = info["body"]
        .as_str()
        .unwrap_or_default()
        .chars()
        .take(8000)
        .collect::<String>();
    notes(format!("v{next}\n{description}"));
    if !install_now {
        return Ok(8);
    }
    progress(3);
    let url = format!("{BASE}/v{next}/{NAME}");
    let sig = read(client.get(format!("{url}.sig")).send()?, 64)?;
    let size = info["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|it| it["name"] == NAME))
        .and_then(|a| a["size"].as_u64())
        .ok_or("missing size")?;
    let bytes = download(client.get(url).send()?.error_for_status()?, size, &progress)?;
    if !bytes.starts_with(b"MZ") || !signature::valid(KEY, next, &bytes, &sig) {
        return Ok(6);
    }
    progress(4);
    let exiting = INSTALLING.lock().map_err(|_| "lock")?;
    if *exiting {
        return Err("closing".into());
    }
    install(&std::env::current_exe()?, &bytes)?;
    Ok(5)
}

pub fn setup(ui: &AppWindow) {
    let weak = ui.as_weak();
    ui.on_update_check(move |install_now| {
        let Some(ui) = weak.upgrade() else { return };
        if !cfg!(target_arch = "x86_64") {
            ui.set_update_state(7);
            return;
        }
        if matches!(ui.get_update_state(), 1 | 3 | 4 | 5) {
            return;
        }
        ui.set_update_percent(0);
        ui.set_update_state(1);
        let weak = weak.clone();
        std::thread::spawn(move || {
            let report = |state| {
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    if state >= 100 {
                        ui.set_update_percent(state - 100);
                    } else {
                        ui.set_update_state(state);
                    }
                });
            };
            let status = update(install_now, report, |s| {
                let _ = weak.upgrade_in_event_loop(move |w| w.set_release_notes(s.into()));
            })
            .unwrap_or(7);
            report(status);
        });
    });
    if ui.get_auto_check() && cfg!(target_arch = "x86_64") {
        let weak = ui.as_weak();
        slint::Timer::single_shot(Duration::from_secs(3), move || {
            if let Some(ui) = weak.upgrade()
                && ui.get_auto_check()
                && ui.get_update_state() == 0
            {
                ui.invoke_update_check(false);
            }
        });
    }
}

// Called only after a verified swap and explicit restart. Retain the currently
// running binary as a rollback source if the replacement fails immediately.
pub fn restart(path: &Path) -> io::Result<()> {
    use std::process::Command;
    let mut failed = false;
    match Command::new(path).spawn() {
        Ok(mut child) => {
            for _ in 0..60 {
                std::thread::sleep(Duration::from_millis(100));
                if let Some(status) = child.try_wait()? {
                    failed = !status.success();
                    break;
                }
            }
        }
        Err(_) => failed = true,
    }
    if failed {
        let backup = path
            .parent()
            .unwrap()
            .join(format!("Nuvra-backup-{CURRENT}"));
        let old = backup.join("Nuvra.exe");
        let broken = backup.join("failed.exe");
        if !old.is_file() || broken.exists() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        fs::rename(path, &broken)?;
        if let Err(err) = fs::rename(&old, path) {
            fs::rename(&broken, path)?;
            return Err(err);
        }
        Command::new(path).spawn()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_only() {
        let mut info = serde_json::json!({"tag_name":"v99.1.0","draft":false,"prerelease":false,
            "assets":[{"name":NAME,"state":"uploaded"},{"name":format!("{NAME}.sig"),"state":"uploaded"}]});
        assert_eq!(release(&info).unwrap(), Some("99.1.0"));
        info["assets"] = serde_json::json!([]);
        assert!(release(&info).is_err());
        info["tag_name"] = "v0.1.0".into();
        assert_eq!(release(&info).unwrap(), None);
        for s in ["1.2", "1.2.3-beta", "1.2.3/../x", "01.2.3", "1.2.3.4"] {
            assert!(version(s).is_none())
        }
    }
    #[test]
    fn child_fixture() {
        if std::env::var_os("NUVRA_RENAME_FIXTURE").is_some() {
            std::thread::sleep(Duration::from_millis(1200));
        }
    }
    #[test]
    fn swap_keeps_backup() {
        let dir = std::env::temp_dir().join(format!("nuvra-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let exe = dir.join("Nuvra.exe");
        let source = std::env::current_exe().unwrap();
        fs::copy(&source, &exe).unwrap();
        let mut running = std::process::Command::new(&exe)
            .args(["--exact", "update::tests::child_fixture"])
            .env("NUVRA_RENAME_FIXTURE", "1")
            .spawn()
            .unwrap();
        assert!(running.try_wait().unwrap().is_none());
        install(&exe, b"new").unwrap();
        assert!(install(&exe, b"third").is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"new");
        let backup = dir.join(format!("Nuvra-backup-{CURRENT}"));
        let old = backup.join("Nuvra.exe");
        assert!(running.wait().unwrap().success());
        assert_eq!(
            fs::metadata(&old).unwrap().len(),
            fs::metadata(source).unwrap().len()
        );
        fs::remove_file(exe).unwrap();
        fs::remove_file(old).unwrap();
        fs::remove_dir(backup).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
