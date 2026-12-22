# Windows updates

**Settings → Nuvra → Get update** performs an on-demand check. It contacts the public GitHub REST API for the latest stable release. An optional check runs once at startup and is off by default. You choose when to download and install. In-app updates are for Windows x64. GitHub receives the network request, including the app version and IP address. No clipboard data or local files are sent.

The updater accepts only a newer three-part version tagged `vMAJOR.MINOR.PATCH`. It downloads two assets from the fixed repository over HTTPS. The 64-byte Ed25519 signature covers a versioned Windows x64 identifier and the SHA-256 digest of the executable. A missing asset, invalid signature or unexpected release format stops installation.

After verification the updater stages the new executable beside the running app. It moves the old executable to `Nuvra-backup-<old version>/Nuvra.exe` and installs the new one at the original path. Existing backups block another swap from the same version. Save your work before restarting from the app. If the replacement fails to launch or exits with an error in the first six seconds, Nuvra attempts to restore and launch the previous executable. If necessary, close Nuvra and restore the backup manually. A writable local folder is required. Avoid moving the app during installation.

### Maintainer steps

1. Bump the Cargo package version and update the lock file. Build and test the Windows x64 binary from that revision.
2. Use the original signing account and its DPAPI-protected secret outside the checkout. Never commit the secret or put it into a package. A protected key depends on the original Windows account and its DPAPI profile. Keep a secure backup of both. Losing signing access requires distributing a new trusted build manually.
3. From the repository root, prepare the assets locally.

~~~powershell
cargo build --locked --release
Copy-Item target/release/nuvra.exe Nuvra-Windows-x64.exe
cargo run --locked --example sign -- C:\private\key.dpapi assets/update.pub Nuvra-Windows-x64.exe Nuvra-Windows-x64.exe.sig
~~~

4. When authorized to publish, attach both files under these exact names to the matching stable GitHub Release. A source commit alone does not publish an update. Refresh notices separately when dependencies change. The in-app updater replaces the executable only.

Forks need their own repository URLs and key pair. The signing example with only two arguments initializes a new pair at previously unused paths. The public key is compiled into the app. Do not rotate it casually. This mechanism is separate from Windows Authenticode.

### Local installer

Run `packaging/windows.ps1` with the release EXE, notices text file and a fresh output directory supplied as `-Executable`, `-Notices` and `-Destination`. It uses the .NET Framework compiler on Windows. The setup program extracts the portable bundle into the current user's local Programs folder and adds a Start menu shortcut. To remove a 0.7 installation, quit the app including the tray and use Windows Installed apps or the Start menu uninstall shortcut. Backups and modified files can remain. Preferences are stored separately.
