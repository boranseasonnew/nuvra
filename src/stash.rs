use crate::AppWindow;
use slint::{ComponentHandle, VecModel};
use std::{cell::RefCell, path::PathBuf, rc::Rc};

fn apply(files: &mut Vec<PathBuf>, op: i32) -> Result<String, &'static str> {
    match op {
        -1 | -2 => {
            let paths = if op == -1 {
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
                if p.is_file() && !files.contains(&p) {
                    files.push(p);
                }
            }
        }
        -3 | -4 => {
            if files.is_empty() || files.iter().any(|p| !p.is_file()) {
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
    let files = Rc::new(RefCell::new(Vec::<PathBuf>::new()));
    let drag = files.clone();
    let owner = window.as_weak();
    window.on_drag_files(move |index| {
        let paths = drag.borrow().clone();
        if paths.is_empty() {
            return;
        }
        let picked = if index < 0 {
            &paths[..]
        } else if let Some(p) = paths.get(index as usize) {
            std::slice::from_ref(p)
        } else {
            return;
        };
        #[cfg(windows)]
        if let Some(ui) = owner.upgrade() {
            if crate::native::drag(picked).is_err() {
                ui.set_feedback("Could not copy this selection.".into());
                ui.react(34)
            }
        }
    });
    let dropped = files.clone();
    let target = window.as_weak();
    window.on_dropped(move |name| {
        let Some(win) = target.upgrade() else { return };
        let Ok(mut list) = dropped.try_borrow_mut() else {
            return;
        };
        let path = PathBuf::from(name.as_str());
        let mut added = false;
        if !path.is_file() {
            win.set_feedback("Only individual files are supported.".into());
        } else {
            if list.contains(&path) {
                win.set_feedback("Already in Stash.".into());
            } else if list.len() >= 256 {
                win.set_feedback("Stash is full (256 files).".into());
            } else {
                list.push(path);
                added = true;
                win.set_files(
                    Rc::new(VecModel::from(
                        list.iter()
                            .map(|p| p.to_string_lossy().as_ref().into())
                            .collect::<Vec<_>>(),
                    ))
                    .into(),
                );
                win.set_feedback(
                    format!("{} / 256 files   ·   This session only", list.len()).into(),
                );
            }
        }
        win.set_quick(false);
        if !added {
            win.react(34);
        }
        win.invoke_motion_event(if added { 3 } else { 2 });
        if !win.get_compact() {
            win.set_page(5);
        }
    });
    window.on_stash(move |op| {
        let Some(win) = weak.upgrade() else { return };
        let Ok(mut files) = files.try_borrow_mut() else {
            return;
        };
        let before = files.len();
        let msg = match apply(&mut files, op) {
            Ok(s) => {
                if op <= -3 || op >= 0 || files.len() > before {
                    win.react(match op {
                        -3 => 29,
                        -4 => 38,
                        -5 => 14,
                        -1 | -2 => 5,
                        _ => 31,
                    });
                }
                s
            }
            Err(e) => {
                win.react(34);
                e.into()
            }
        };
        win.set_feedback(msg.into());
        if files.len() > before {
            win.invoke_motion_event(3);
        }
        win.set_files(
            Rc::new(VecModel::from(
                files
                    .iter()
                    .map(|p| p.to_string_lossy().as_ref().into())
                    .collect::<Vec<_>>(),
            ))
            .into(),
        );
    });
}
#[test]
fn stash_removes_references_only() {
    let mut files = vec![PathBuf::from("Cargo.toml")];
    apply(&mut files, 0).unwrap();
    assert!(files.is_empty() && std::path::Path::new("Cargo.toml").exists());
}
