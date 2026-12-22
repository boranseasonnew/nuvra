<p align="center">
  <img src="assets/nuvra.png" width="108" height="108" alt="Nuvra pixel fox">
</p>
<h1 align="center">Nuvra</h1>
<p align="center"><strong>Copy. Sketch. Convert.</strong><br>
A local desktop toolkit for your clipboard, sketches, images, text and files.</p>
<p align="center">
  <a href="#inside-nuvra">Features</a> · <a href="#privacy">Privacy</a> · <a href="#build">Build</a> · <a href="docs/ROADMAP.md">Roadmap</a>
</p>

> **0.2.0 preview** · Rust + Slint · Windows first · English interface

![Nuvra on Windows](docs/media/home.png)

## Inside Nuvra

| Workspace | What you can do |
| --- | --- |
| **Clipboard** | Capture a snippet, search recent copies and pin the ones you want to keep. Send a clip straight to Text for editing. |
| **Canvas** | Sketch with a pen, shapes and handwriting. Move objects, zoom and pan, then save an editable project. |
| **Images** | Preview an image, resize it proportionally and export a new PNG, JPEG or WebP file. |
| **Text** | Format JSON, change letter case, tidy whitespace or remove common tracking parameters from a URL. |
| **Stash** | Drop files from several folders into Nuvra. Copy the files or their paths together without moving the originals. |

Use **Ctrl + K** inside Nuvra to switch workspaces. **Ctrl + 1–5** jumps directly to a tool and **Ctrl + 0** returns home.

<details>
<summary>See Canvas and Text tools</summary>

![A diagram made in Canvas](docs/media/canvas.png)
![Cleaning a link in Text](docs/media/text.png)

</details>

## Windows shortcuts and theme

Open **Settings** to switch between light and dark mode. Enable **Ctrl + Alt + N** to bring up the quick panel from another app. Use **Hide to tray** to keep Nuvra running. Click the tray icon to restore the window. Closing the window exits the app.

![Dark mode settings](docs/media/settings.png)

## What gets saved?

Canvas **Save** creates a new `.nuvra` file with the current drawing and viewport. **Open** restores it. **PNG** exports the visible area at 1280 × 720. Click the zoom percentage to reset the view. The Hand style uses an installed Windows font and falls back to the system font when unavailable.

Save before quitting. There is no automatic project recovery. The eraser paints over strokes, so editable projects can still contain covered content. Never use it to redact private information.

Theme and global shortcut preferences persist in the user configuration directory. Stash holds up to 256 file references for the current session. Image conversion writes a new file and exports only the first frame of animated files.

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
