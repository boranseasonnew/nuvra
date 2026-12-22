use crate::AppWindow;
use slint::{ComponentHandle, VecModel};
use std::{cell::RefCell, path::PathBuf, rc::Rc};

include!("shelf.rs");
fn apply(files: &mut Vec<PathBuf>, op: i32) -> Result<String, &'static str> {
    match op {
        -1 | -2 | -6 => {
            let paths = if op == -6 {
                rfd::FileDialog::new().pick_folder().into_iter().collect()
            } else if op == -1 {
                rfd::FileDialog::new().pick_files().unwrap_or_default()
            } else {
                arboard::Clipboard::new()
                    .and_then(|mut c| c.get().file_list())
                    .map_err(|_| "Copy files from your file manager first.")?
            };
            for p in paths {
                if files.len() == 256 {
                    break;
                }
                if p.exists() && !files.contains(&p) {
                    files.push(p);
                }
            }
        }
        -3 | -4 => {
            if files.is_empty() || files.iter().any(|p| !p.exists()) {
                return Err("Check the list for missing files before copying.");
            }
            let mut c = arboard::Clipboard::new().map_err(|_| "Clipboard unavailable.")?;
            if op == -3 {
                c.set().file_list(files)
            } else {
                c.set_text(
                    files
                        .iter()
                        .map(|p| p.to_string_lossy())
                        .collect::<Vec<_>>()
                        .join("\n"),
                )
            }
            .map_err(|_| "Could not copy this selection.")?;
            return Ok(if op == -3 {
                "Files copied. Paste them into a folder."
            } else {
                "Paths copied."
            }
            .into());
        }
        -5 => files.clear(),
        i if (i as usize) < files.len() => {
            files.remove(i as usize);
        }
        _ => return Err("Select a file first."),
    }
    Ok(format!(
        "{} / 256 files   ·   This session only",
        files.len()
    ))
}
pub fn setup(window: &AppWindow) {
    let weak = window.as_weak();
    let files: Shelves = Default::default();
    let data = files.clone();
    let owner = window.as_weak();
    window.on_thumbnail(move |idx, path, img| {
        let Some(w) = owner.upgrade() else { return };
        let mut all = data.borrow_mut();
        let shelf = &mut all[idx as usize];
        let path = PathBuf::from(path.as_str());
        shelf.pending.remove(&path);
        if shelf.paths.contains(&path) {
            shelf.thumbs.insert(path, img);
            if w.get_shelf() == idx {
                shelf.render(&w)
            }
        }
    });
    let drag = files.clone();
    let owner = window.as_weak();
    window.on_drag_files(move |index| {
        let Some(w) = owner.upgrade() else { return };
        let paths = {
            let all = drag.borrow();
            let shelf = &all[w.get_shelf() as usize];
            if index < 0 {
                shelf.picked()
            } else {
                shelf
                    .paths
                    .get(index as usize)
                    .cloned()
                    .into_iter()
                    .collect()
            }
        };
        if paths.is_empty() {
            return;
        }
        #[cfg(windows)]
        if crate::native::drag(&paths).is_err() {
            w.set_feedback("Could not copy this selection.".into());
            w.react(34);
        }
    });
    let dropped = files.clone();
    let target = window.as_weak();
    window.on_dropped(move |name| {
        let Some(w) = target.upgrade() else { return };
        let path = PathBuf::from(name.as_str());
        let mut all = dropped.borrow_mut();
        let shelf = &mut all[w.get_shelf() as usize];
        let mut added = false;
        let msg = if !path.exists() {
            "Could not open the file.".into()
        } else if shelf.paths.contains(&path) {
            "Already in Stash.".into()
        } else if shelf.paths.len() >= 256 {
            "Stash is full (256 files).".into()
        } else {
            shelf.paths.push(path);
            added = true;
            format!("{} / 256 files", shelf.paths.len())
        };
        drop(all);
        refresh(&dropped, &w);
        w.set_feedback(msg.into());
        w.set_quick(false);
        if !added {
            w.react(34);
        }
        w.invoke_motion_event(if added { 3 } else { 2 });
        if !w.get_compact() {
            w.set_page(5);
        }
    });
    window.on_stash(move |op| {
        let Some(w) = weak.upgrade() else { return };
        let idx = w.get_shelf() as usize;
        if matches!(op, -7 | -8) {
            if w.get_packing() {
                return;
            }
            let paths = files.borrow()[idx].picked();
            if paths.is_empty() {
                return;
            }
            let prefix = w.get_prefix().to_string();
            let Some(mut dest) = (if op == -7 {
                rfd::FileDialog::new()
                    .set_file_name("Stash.zip")
                    .save_file()
            } else {
                rfd::FileDialog::new().pick_folder()
            }) else {
                return;
            };
            if op == -7 {
                dest.set_extension("zip");
            }
            w.set_packing(true);
            let handle = w.as_weak();
            std::thread::spawn(move || {
                let result = if op == -7 {
                    archive(&paths, &dest)
                } else {
                    copies(&paths, &dest, &prefix)
                };
                let _ = handle.upgrade_in_event_loop(move |w| {
                    w.set_packing(false);
                    w.react(if result.is_ok() { 33 } else { 34 });
                    w.set_feedback(
                        match result {
                            Ok(()) => format!("Saved · {}", dest.display()),
                            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                                "File already exists".into()
                            }
                            Err(e) => e.to_string(),
                        }
                        .into(),
                    );
                });
            });
            return;
        }
        let mut all = files.borrow_mut();
        let shelf = &mut all[idx];
        let before = shelf.paths.len();
        let result = match op {
            -9 => {
                shelf.selected.clear();
                Ok(String::new())
            }
            -10 => {
                shelf.paths.retain(|p| !shelf.selected.contains(p));
                Ok(String::new())
            }
            -11 => Ok(String::new()),
            -3 | -4 => apply(&mut shelf.picked(), op),
            1000.. => {
                if let Some(p) = shelf.paths.get((op - 1000) as usize)
                    && !shelf.selected.remove(p)
                {
                    shelf.selected.insert(p.clone());
                }
                Ok(String::new())
            }
            _ => apply(&mut shelf.paths, op),
        };
        let len = shelf.paths.len();
        drop(all);
        let msg = match result {
            Ok(s) => {
                if len > before {
                    w.invoke_motion_event(3);
                }
                if op == -3 || op == -4 {
                    w.react(29)
                } else if len < before {
                    w.react(14);
                }
                if s.is_empty() {
                    format!("{len} / 256 files")
                } else {
                    s
                }
            }
            Err(e) => {
                w.react(34);
                e.into()
            }
        };
        w.set_feedback(msg.into());
        refresh(&files, &w);
    });
}
#[test]
fn stash_removes_references_only() {
    let mut files = vec![PathBuf::from("Cargo.toml")];
    apply(&mut files, 0).unwrap();
    assert!(files.is_empty() && std::path::Path::new("Cargo.toml").exists());
}
