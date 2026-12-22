# Nuvra roadmap

[Back to Nuvra](../README.md)

The first milestone is a Windows x64 build that opens alongside Helium without touching an existing profile. Version numbers below are targets, not release dates.

## First build

### 0.0.1 · Reproduce the baseline

- [ ] Record free SSD space, RAM, Windows version and installed C++ tools. Review the upstream setup script before running it.
- [ ] Pin a [Helium Windows](https://github.com/imputnet/helium-windows) release and its matching Helium and Chromium revisions. Record tool versions, build commands, peak disk use and build time.
- [ ] Build upstream unchanged. Launch with an empty test profile, open a local page, restart and verify a saved bookmark.
- [ ] Inventory upstream licenses, branding, update endpoints and component identifiers. Document which services require replacement or permission.

**Done when** a second clean checkout can reproduce the launch from the recorded instructions.

### 0.1 · Make the build independent

- [ ] Keep Nuvra patches separate from upstream. Start with the application name, executable, Windows app ID, install path, profile directory and update identity.
- [ ] Package the fox icon at Windows icon sizes. Check readability at 16, 32 and 48 pixels.
- [ ] Launch Nuvra and Helium side by side with disposable profiles. Create different bookmarks, restart both and uninstall Nuvra. Verify Helium's data is unchanged.

## Privacy and shortcuts

### 0.2 · Verify protections

- [ ] Capture requests on first launch, after five minutes idle and during update checks. Record destination, trigger, data sent and opt-out behavior using synthetic profiles.
- [ ] Test the inherited blocker against controlled first-party content and third-party trackers. Verify the site panel, exceptions and reset behavior.
- [ ] Compare Canvas, Audio and hardware signals on two test sites across reloads and restarts. Check image exports, audio playback, calls and sign-in flows.
- [ ] Test clean-link copying with tracking parameters, signed links and duplicate query keys. Always preserve the original URL as an option.

### 0.3 · Make keyboard navigation predictable

- [ ] Prototype a searchable command palette for tabs and actions. Check collisions with browser and Windows shortcuts on Turkish Q and US keyboards.
- [ ] Support remapping, conflict warnings and restoring defaults. Verify all three without a mouse.

## Release checks

| Check | Evidence required before public testing |
| --- | --- |
| Performance | Compare against pinned upstream on the same machine with fresh profiles and identical pages. Report medians from five runs for cold launch, idle CPU and total browser memory at 1, 10 and 30 tabs. |
| Security | Keep sandboxing and site isolation enabled. Rehearse an upstream security update, a signed upgrade and rejection of a tampered package. |
| Recovery | Test interrupted updates and recovery without overwriting user profiles. |
| Privacy | Publish the connection inventory, known fingerprinting limits and reproducible test results. |
| Distribution | Verify source availability, required notices, asset permissions and installer signing. |

Sync, mobile ports and a public extension service can wait until the Windows update process is reliable.
