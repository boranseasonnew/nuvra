// Per-user .NET Framework installer and uninstaller. windows.ps1 supplies Build metadata.
using System;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Windows.Forms;
using System.Diagnostics;
using System.Security.Cryptography;
using Microsoft.Win32;

internal static class Setup {
    const string App = "Nuvra " + Build.Version;
    const string Key = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\Nuvra-" + Build.Version;
    static string target, exe, uninstall, shortcut, removeShortcut;

    static string Quote(string path) { return "\"" + path + "\""; }
    static bool Same(string a, string b) { return String.Equals(a, b, StringComparison.OrdinalIgnoreCase); }
    static void CheckFolder(string dir) {
        if (Directory.Exists(dir) && (File.GetAttributes(dir) & FileAttributes.ReparsePoint) != 0)
            throw new IOException("Refusing to use a redirected folder: " + dir);
    }
    static void Link(string path, string program, bool remove) {
        if (remove && !File.Exists(path)) return;
        if (!remove && File.Exists(path)) throw new IOException("Shortcut already exists: " + path);
        dynamic shell = Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell"));
        dynamic link = shell.CreateShortcut(path);
        if (remove) {
            if (Same((string)link.TargetPath, program) && String.IsNullOrEmpty((string)link.Arguments))
                File.Delete(path);
        } else {
            link.TargetPath = program;
            link.WorkingDirectory = target;
            link.Save();
        }
    }
#if UNINSTALL
    static string Digest(string path) {
        using (var hash = SHA256.Create())
        using (var input = File.OpenRead(path))
            return BitConverter.ToString(hash.ComputeHash(input)).Replace("-", "");
    }
    static void Remove() {
        string current = Assembly.GetExecutingAssembly().Location;
        if (Same(current, uninstall)) {
            // Release the installed executable before removing it. The small helper
            // runs in the per-user temporary directory, outside the installation.
            string helper = Path.Combine(Path.GetTempPath(), "Nuvra-" + Guid.NewGuid() + ".exe");
            File.Copy(current, helper, false);
            Process.Start(new ProcessStartInfo(helper) {
                WorkingDirectory = Path.GetTempPath(), UseShellExecute = false
            });
            return;
        }
        if (!File.Exists(uninstall) || Digest(current) != Digest(uninstall))
            throw new IOException("This uninstaller does not match the installed version.");
        using (var key = Registry.CurrentUser.OpenSubKey(Key)) {
            if (key == null || !Same(key.GetValue("UninstallString") as string, Quote(uninstall)))
                throw new IOException("No matching installation found.");
        }
        if (MessageBox.Show("Exit Nuvra from the system tray first. Remove this installation?\n\n" +
            target + "\n\nPreferences, projects, backups and modified documents will be kept.",
            App, MessageBoxButtons.YesNo, MessageBoxIcon.Question, MessageBoxDefaultButton.Button2)
            != DialogResult.Yes) return;

        CheckFolder(Path.GetDirectoryName(target));
        CheckFolder(target);
        File.Delete(exe);
        foreach (var doc in Build.Docs) {
            string path = Path.Combine(target, doc.Key);
            if (File.Exists(path) && (File.GetAttributes(path) & FileAttributes.ReparsePoint) == 0 &&
                Digest(path) == doc.Value) File.Delete(path);
        }
        using (var run = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Run", true)) {
            if (run != null && Same(run.GetValue("Nuvra") as string, Quote(exe)))
                run.DeleteValue("Nuvra", false);
        }
        Link(shortcut, exe, true);
        Link(removeShortcut, uninstall, true);
        File.Delete(uninstall);
        Registry.CurrentUser.DeleteSubKey(Key, false);
        if (Directory.GetFileSystemEntries(target).Length == 0) Directory.Delete(target, false);
        MessageBox.Show("Nuvra was removed for this account.", App);
    }
#else
    static void Extract(string folder) {
        if (String.IsNullOrWhiteSpace(folder) || Directory.Exists(folder) || File.Exists(folder))
            throw new IOException("Choose a new folder: " + folder);
        using (var stream = Assembly.GetExecutingAssembly().GetManifestResourceStream("payload"))
        using (var zip = new ZipArchive(stream, ZipArchiveMode.Read)) {
            Directory.CreateDirectory(folder);
            CheckFolder(folder);
            foreach (var item in zip.Entries) {
                string name = item.Name;
                if (name.Length == 0) continue;
                if (name != "Nuvra.exe" && !Build.Docs.ContainsKey(name))
                    throw new InvalidDataException(name);
                using (var output = new FileStream(Path.Combine(folder, name), FileMode.CreateNew))
                using (var input = item.Open()) input.CopyTo(output);
            }
            if (!File.Exists(Path.Combine(folder, "Nuvra.exe"))) throw new InvalidDataException("Missing executable.");
        }
    }
    static void Install() {
        if (MessageBox.Show("Install for this account and add Start menu shortcuts?\n\n" + target +
            "\n\nYou can remove Nuvra from Windows Settings or the Start menu.",
            App, MessageBoxButtons.OKCancel, MessageBoxIcon.Question) != DialogResult.OK) return;
        using (var old = Registry.CurrentUser.OpenSubKey(Key)) {
            if (old != null || File.Exists(shortcut) || File.Exists(removeShortcut))
                throw new IOException("This version or one of its shortcuts is already present.");
        }
        Extract(target);
        using (var input = Assembly.GetExecutingAssembly().GetManifestResourceStream("uninstaller"))
        using (var output = new FileStream(uninstall, FileMode.CreateNew)) input.CopyTo(output);
        using (var key = Registry.CurrentUser.CreateSubKey(Key)) {
            key.SetValue("DisplayName", App);
            key.SetValue("DisplayVersion", Build.Version);
            key.SetValue("InstallLocation", target);
            key.SetValue("DisplayIcon", Quote(exe) + ",0");
            key.SetValue("UninstallString", Quote(uninstall));
            key.SetValue("NoModify", 1);
            key.SetValue("NoRepair", 1);
        }
        Link(shortcut, exe, false);
        Link(removeShortcut, uninstall, false);
        MessageBox.Show("Open Nuvra from the Start menu.", App);
    }
#endif
    [STAThread]
    static int Main(string[] args) {
        try {
#if !UNINSTALL
            if (args.Length == 2 && args[0] == "--extract") { Extract(args[1]); return 0; }
#endif
            if (args.Length != 0) return 2;
            string baseDir = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
            string menu = Environment.GetFolderPath(Environment.SpecialFolder.Programs);
            if (baseDir.Length == 0 || menu.Length == 0) throw new IOException("Profile unavailable.");
            string root = Path.Combine(baseDir, "Programs", "Nuvra");
            CheckFolder(root);
            target = Path.Combine(root, Build.Version);
            CheckFolder(target);
            exe = Path.Combine(target, "Nuvra.exe");
            uninstall = Path.Combine(target, "Uninstall.exe");
            shortcut = Path.Combine(menu, App + ".lnk");
            removeShortcut = Path.Combine(menu, "Uninstall " + App + ".lnk");
#if UNINSTALL
            Remove();
#else
            Install();
#endif
            return 0;
        } catch (Exception error) {
            if (args.Length == 0) MessageBox.Show(error.Message, App, MessageBoxButtons.OK, MessageBoxIcon.Error);
            return 1;
        }
    }
}
