use crate::AppWindow;
use slint::{Model, ModelRc, SharedString, VecModel};

fn normalize(s: &str) -> String {
    s.to_lowercase().replace('\u{307}', "").replace('ı', "i")
}

// These indexes match the localized command list in main.slint.
const ALIASES: &[&str] = &[
    "clipboard clips history pano",
    "canvas draw sketch çizim",
    "images picture fotoğraf",
    "text json base64 url metin",
    "stash files dosya",
    "qr code",
    "settings preferences ayarlar",
    "home ana sayfa",
    "open image",
    "paste image",
    "choose files",
    "add from clipboard",
    "appearance theme language dil tema",
    "keyboard shortcuts kısayol",
    "clipboard settings",
    "canvas settings",
    "mini window",
    "capture screenshot ekran görüntüsü",
];

fn search(labels: impl Iterator<Item = SharedString>, query: &str) -> Vec<i32> {
    let query = normalize(query.trim());
    let mut found = Vec::new();
    for (id, label) in labels.enumerate() {
        let title = normalize(&label);
        let all = format!("{} {}", title, ALIASES.get(id).unwrap_or(&""));
        if query.split_whitespace().all(|part| all.contains(part)) {
            found.push((
                !title.starts_with(&query),
                !title.contains(&query),
                id as i32,
            ));
        }
    }
    found.sort_unstable();
    found.into_iter().map(|(_, _, id)| id).collect()
}

pub fn setup(ui: &AppWindow) {
    ui.on_find_commands(|labels: ModelRc<SharedString>, query, windows| {
        std::rc::Rc::new(VecModel::from(search(
            labels.iter().take(if windows {
                ALIASES.len()
            } else {
                ALIASES.len() - 1
            }),
            &query,
        )))
        .into()
    });
}

#[test]
fn matches_localized_labels_and_aliases() {
    let run = |q: &str| {
        search(
            ["Pano", "Çizim", "Görseller", "Metin"]
                .into_iter()
                .map(Into::into),
            q,
        )
    };
    assert_eq!(run("  ÇİZİM "), [1]);
    assert_eq!(run("JSON metin"), [3]);
    assert_eq!(run("clipboard"), [0]);
    assert!(run("unknown").is_empty());
    assert_eq!(run(""), [0, 1, 2, 3]);
}
