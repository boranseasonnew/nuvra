<p align="center">
  <img src="assets/nuvra.png" width="108" height="108" alt="Nuvra pixel fox">
</p>
<h1 align="center">Nuvra</h1>
<p align="center"><strong>Copy. Sketch. Convert.</strong><br>
A local desktop toolkit for your clipboard, sketches, images and text.</p>
<p align="center">
  <a href="#inside-nuvra">Features</a> · <a href="#privacy">Privacy</a> · <a href="#build">Build</a> · <a href="docs/ROADMAP.md">Roadmap</a>
</p>

> **0.1.0 preview** · Rust + Slint · Windows first · Turkish interface

## Inside Nuvra

| Workspace | What you can do |
| --- | --- |
| **Pano** · Clipboard | Capture a snippet, search recent copies and pin the ones you want to keep during the session. |
| **Tuval** · Canvas | Draw a quick diagram with a pen, arrows and shapes, undo a stroke and save a PNG. |
| **Görsel** · Images | Preview an image, resize it proportionally and export a new PNG, JPEG or WebP file. |
| **Metin** · Text | Format JSON, change Turkish letter case, tidy whitespace or remove common tracking parameters from a URL. |

## Privacy

Clipboard monitoring starts **off**. Manual capture works without turning on history. The app keeps its clipboard list in memory, including pinned entries. Closing Nuvra clears that list. Your system clipboard and operating system history are separate.

Keep monitoring paused when copying passwords or private data. Filters cannot recognize every secret. No account or hosted processing service is required.

## Build

Install stable Rust and the native build tools for your platform. Run these commands from the repository root.

~~~sh
cargo test --locked
cargo run --release --locked
~~~

Windows x64 is the first test target. macOS and Linux builds still need native verification. See the [roadmap](docs/ROADMAP.md) for platform work and planned tools.

## Türkçe

Nuvra, kopyaladığın içerikleri düzenlemek, çizim yapmak ve dosyaları dönüştürmek için yerel çalışan bir masaüstü uygulaması. Pano takibi ilk açılışta kapalıdır. Geçmiş yalnızca uygulama açıkken bellekte tutulur.
