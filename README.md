<p align="center">
  <img src="assets/nuvra.png" width="108" height="108" alt="Nuvra pixel fox">
</p>
<h1 align="center">Nuvra</h1>
<p align="center"><strong>Copy. Sketch. Convert.</strong><br>
A local desktop toolkit for your clipboard, sketches, images, text and files.</p>
<p align="center">
  <a href="#inside-nuvra">Features</a> · <a href="#privacy">Privacy</a> · <a href="#build">Build</a> · <a href="docs/ROADMAP.md">Roadmap</a>
</p>

> **0.5.0 preview** · Rust + Slint · Windows first · English by default

![Nuvra on Windows](docs/media/home.png)

## Collect files across windows

Select the **Mini window** icon in the top right to keep a small Stash above other windows. Drop files into it, choose **Copy files**, then paste into the destination folder. **Expand** or **Esc** restores the workspace.

![Mini window on Windows](docs/media/mini.png)

Drag a file over Nuvra to open the fox folder. Move away to cancel. When a new file joins Stash, the sheet folds into the folder. The animation runs on Nuvra’s own timer, including when Windows animations are off. Use **Settings → Animations** to switch to instant feedback. This preference is saved locally.

![File drop animation preview](docs/media/collect.gif)

## Find your tools

Hover over a toolbar icon for its name and shortcut. The gear opens Settings. The fox changes expression and shows a short action badge as you work. The animation switch also controls the fox.

![Fox action previews](docs/media/fox.gif)

In Canvas, select the lined sheet beside **Text**, click an existing text object or note, edit the text and press Enter. Undo and redo include text edits.

## Inside Nuvra

| Workspace | What you can do |
| --- | --- |
| **Clipboard** | Capture a snippet, search recent copies and pin the ones you want to keep. Send a clip straight to Text for editing. |
| **Canvas** | Sketch with a pen, shapes, sticky notes and imported images. Move objects, zoom and pan, then save an editable project. |
| **Images** | Rotate, mirror, crop to a centered square, apply grayscale, resize, adjust JPEG quality or export a new PNG, JPEG or WebP without copying source metadata. |
| **Capture** | Select an area with Windows Snipping Tool, then choose Paste image. Extract text with Windows OCR or use Add to canvas to annotate a scaled copy. |
| **QR** | Generate a PNG from text or a link. Use Images → Read QR to decode a picture locally. Links never open automatically. |
| **Text** | Format JSON, change letter case, tidy whitespace or remove common tracking parameters from a URL. |
| **Stash** | Drop files from several folders into Nuvra. Copy the files or their paths together without moving the originals. |

Use **Ctrl + K** inside Nuvra to open the radial menu. Press a number to switch workspaces or Esc to dismiss it. **Ctrl + 1–6** jumps directly to a tool and **Ctrl + 0** returns home.

![Quick menu](docs/media/wheel.png)

<details>
<summary>See Canvas and Text tools</summary>

![A diagram made in Canvas](docs/media/canvas.png)
![Cleaning a link in Text](docs/media/text.png)

</details>

## Windows shortcuts and theme

Open **Settings** to switch between light and dark mode. Choose N, Q, J, K, V or X with the shortcut switched off. Enable **Ctrl + Alt + N** (default key) to bring up the quick panel from another app. Use **Hide to tray** to keep Nuvra running. Click the tray icon to restore the window. Closing the window exits the app.

![Dark mode settings](docs/media/settings.png)

All 22 bundled catalogs cover the interface labels and localized status vocabulary. Some messages are condensed outside English. Translation quality, installed fonts and bidirectional layout need wider testing. Windows OCR uses installed recognition languages independently of the interface.

## What gets saved?

Canvas embeds scaled copies up to 1080 × 620 pixels. Projects support up to 16 images and a total size of 16 MiB. Use short notes as text outside the note area is clipped. Keep the original file for full-resolution work.

Canvas **Save** creates a new `.nuvra` file with the current drawing and viewport. **Open** restores it. **PNG** exports the visible area at 1280 × 720. Click the zoom percentage to reset the view. The Hand style uses an installed Windows font and falls back to the system font when unavailable.

Save before quitting. There is no automatic project recovery. The eraser paints over strokes, so editable projects can still contain covered content. Never use it to redact private information.

Theme, motion, language and global shortcut preferences persist in the user configuration directory. Stash holds up to 256 file references for the current session. Image conversion writes a new file and exports only the first frame of animated files.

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
