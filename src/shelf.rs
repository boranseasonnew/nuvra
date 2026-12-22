use crate::FileRow;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::Path,
};

#[derive(Default)]
struct Shelf {
    paths: Vec<PathBuf>,
    selected: HashSet<PathBuf>,
    thumbs: HashMap<PathBuf, Image>,
    pending: HashSet<PathBuf>,
}
impl Shelf {
    fn picked(&self) -> Vec<PathBuf> {
        self.paths
            .iter()
            .filter(|p| self.selected.is_empty() || self.selected.contains(*p))
            .cloned()
            .collect()
    }
    fn render(&self, ui: &AppWindow) {
        let rows: Vec<_> = self
            .paths
            .iter()
            .map(|p| {
                let meta = p.metadata().ok();
                let folder = meta.as_ref().is_some_and(|m| m.is_dir());
                let description = match meta {
                    None => "—".into(),
                    Some(_) if folder => "↳".into(),
                    Some(m) => format!(
                        "{}   ·   {} KB",
                        p.extension()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_uppercase(),
                        m.len().div_ceil(1024)
                    ),
                };
                FileRow {
                    path: p.to_string_lossy().as_ref().into(),
                    name: p
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .as_ref()
                        .into(),
                    description: description.into(),
                    folder,
                    checked: self.selected.contains(p),
                    thumbnail: self.thumbs.get(p).cloned().unwrap_or_default(),
                }
            })
            .collect();
        ui.set_file_count(self.selected.len() as i32);
        ui.set_files(Rc::new(VecModel::from(rows)).into());
    }
}
type Shelves = Rc<RefCell<[Shelf; 3]>>;
fn refresh(all: &Shelves, ui: &AppWindow) {
    let i = ui.get_shelf() as usize;
    let shelf = &mut all.borrow_mut()[i];
    shelf.selected.retain(|p| shelf.paths.contains(p));
    shelf.thumbs.retain(|p, _| shelf.paths.contains(p));
    shelf.render(ui);
    let todo: Vec<_> = shelf
        .paths
        .iter()
        .filter(|p| {
            matches!(
                p.extension()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .as_str(),
                "png" | "jpg" | "jpeg" | "webp"
            ) && !shelf.thumbs.contains_key(*p)
                && shelf.pending.insert((*p).clone())
        })
        .cloned()
        .collect();
    if todo.is_empty() {
        return;
    }
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        for p in todo {
            let thumb = (|| {
                let reader = image::ImageReader::open(&p)
                    .ok()?
                    .with_guessed_format()
                    .ok()?;
                let (w, h) = reader.into_dimensions().ok()?;
                if u64::from(w) * u64::from(h) > 16_000_000 {
                    return None;
                }
                let im = image::open(&p).ok()?.thumbnail(80, 80).to_rgba8();
                Some(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
                    im.as_raw(),
                    im.width(),
                    im.height(),
                ))
            })();
            if weak
                .upgrade_in_event_loop(move |ui| {
                    ui.invoke_thumbnail(
                        i as i32,
                        p.to_string_lossy().as_ref().into(),
                        thumb.map(Image::from_rgba8).unwrap_or_default(),
                    )
                })
                .is_err()
            {
                break;
            }
        }
    });
}

fn archive(paths: &[PathBuf], out: &Path) -> io::Result<()> {
    use zip::{ZipWriter, write::SimpleFileOptions};
    let file = fs::File::create_new(out)?;
    let write = || -> io::Result<()> {
        let mut zip = ZipWriter::new(file);
        let dest = out.canonicalize()?;
        let mut stack = Vec::new();
        let mut names = HashSet::new();
        for (i, p) in paths.iter().enumerate() {
            let mut name = p
                .file_name()
                .ok_or(io::ErrorKind::InvalidInput)?
                .to_string_lossy()
                .into_owned();
            while !names.insert(name.to_lowercase()) {
                name = format!("{}-{name}", i + 1);
            }
            stack.push((p.clone(), name));
        }
        let mut count = 0;
        let mut written = false;
        while let Some((p, name)) = stack.pop() {
            count += 1;
            if count + stack.len() > 10000 || name.contains('\\') || name.contains(':') {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            let meta = p.symlink_metadata()?;
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if meta.file_attributes() & 0x400 != 0 {
                    continue;
                }
            }
            if meta.is_symlink() || p.canonicalize()? == dest {
                continue;
            }
            let opts = SimpleFileOptions::default().large_file(meta.len() > u32::MAX as u64);
            written = true;
            if meta.is_dir() {
                zip.add_directory(format!("{name}/"), opts)?;
                for entry in p.read_dir()? {
                    let entry = entry?;
                    if stack.len() + count >= 10000 {
                        return Err(io::ErrorKind::InvalidInput.into());
                    }
                    stack.push((
                        entry.path(),
                        format!("{name}/{}", entry.file_name().to_string_lossy()),
                    ));
                }
            } else if meta.is_file() {
                zip.start_file(name, opts)?;
                io::copy(&mut fs::File::open(p)?, &mut zip)?;
            }
        }
        if !written {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        zip.finish()?.sync_all()
    };
    let result = write();
    if result.is_err() {
        let _ = fs::remove_file(out);
    }
    result
}
fn copies(paths: &[PathBuf], out: &Path, prefix: &str) -> io::Result<()> {
    if prefix.trim().is_empty()
        || prefix
            .chars()
            .any(|c| c.is_control() || "\\/:*?\"<>|".contains(c))
        || paths.iter().any(|p| !p.is_file())
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let pairs: Vec<_> = paths
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let mut name = std::ffi::OsString::from(format!("{}-{:03}", prefix.trim(), i + 1));
            if let Some(ext) = p.extension() {
                name.push(".");
                name.push(ext)
            }
            (p, out.join(name))
        })
        .collect();
    if pairs.iter().any(|(_, p)| p.exists()) {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    for (src, dest) in pairs {
        let mut input = fs::File::open(src)?;
        let mut target = fs::File::create_new(&dest)?;
        if let Err(err) = io::copy(&mut input, &mut target).and_then(|_| target.sync_all()) {
            drop(target);
            let _ = fs::remove_file(dest);
            return Err(err);
        }
    }
    Ok(())
}

#[test]
fn file_exports_preserve_originals() {
    let dir = std::env::temp_dir().join(format!("nuvra-zip-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let input = dir.join("one.txt");
    fs::write(&input, b"sample").unwrap();
    let paths = vec![input.clone()];
    copies(&paths, &dir, "set").unwrap();
    assert!(copies(&paths, &dir, "set").is_err());
    assert!(copies(&paths, &dir, "../x").is_err());
    let out = dir.join("test.zip");
    archive(&paths, &out).unwrap();
    assert!(archive(&paths, &out).is_err());
    let mut zip = zip::ZipArchive::new(fs::File::open(&out).unwrap()).unwrap();
    assert_eq!(zip.by_name("one.txt").unwrap().size(), 6);
    drop(zip);
    assert_eq!(fs::read(&input).unwrap(), b"sample");
    for p in [input, out, dir.join("set-001.txt")] {
        fs::remove_file(p).unwrap()
    }
    fs::remove_dir(dir).unwrap();
}
