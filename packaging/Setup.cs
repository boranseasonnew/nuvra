// Per-user bootstrapper. Compile with .NET Framework csc and embed the portable ZIP as "payload".
using System;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Windows.Forms;
[assembly: AssemblyVersion("0.6.0.0")]
[assembly: AssemblyProduct("Nuvra")]
internal static class Setup {
    const string App = "Nuvra 0.6.0";
    static void Extract(string target) {
        if (Directory.Exists(target)) throw new IOException("The installation folder already exists. " + target);
        using (var stream = Assembly.GetExecutingAssembly().GetManifestResourceStream("payload"))
        using (var zip = new ZipArchive(stream, ZipArchiveMode.Read)) {
            Directory.CreateDirectory(target);
            foreach (var item in zip.Entries) {
                string name = item.Name;
                if (name.Length == 0) continue;
                if (name != "Nuvra.exe" && !name.EndsWith(".txt", StringComparison.OrdinalIgnoreCase))
                    throw new InvalidDataException(name);
                if (name.IndexOfAny(Path.GetInvalidFileNameChars()) >= 0) throw new InvalidDataException(name);
                using (var output = new FileStream(Path.Combine(target, name), FileMode.CreateNew))
                using (var input = item.Open()) input.CopyTo(output);
            }
            if (!File.Exists(Path.Combine(target, "Nuvra.exe"))) throw new InvalidDataException("Missing executable.");
        }
    }
    [STAThread]
    static int Main(string[] args) {
        bool extract = args.Length == 2 && args[0] == "--extract";
        try {
            if (extract) { Extract(args[1]); return 0; }
            string baseDir = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
            string menu = Environment.GetFolderPath(Environment.SpecialFolder.Programs);
            if (baseDir.Length == 0 || menu.Length == 0) throw new IOException("Profile unavailable.");
            string target = Path.Combine(baseDir, "Programs", "Nuvra", "0.6.0");
            string shortcut = Path.Combine(menu, App + ".lnk");
            if (MessageBox.Show("Install for this account and add a Start menu shortcut?\n\n" + target +
                "\n\nTo uninstall, remove this folder and the shortcut. Turn off Launch at login first.",
                App, MessageBoxButtons.OKCancel, MessageBoxIcon.Question) != DialogResult.OK) return 0;
            if (File.Exists(shortcut)) throw new IOException("Shortcut already exists. " + shortcut);
            Extract(target);
            dynamic shell = Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell"));
            dynamic link = shell.CreateShortcut(shortcut);
            link.TargetPath = Path.Combine(target, "Nuvra.exe");
            link.WorkingDirectory = target;
            link.Save();
            MessageBox.Show("Open Nuvra from the Start menu.", App);
            return 0;
        } catch (Exception error) {
            if (!extract) MessageBox.Show(error.Message, App, MessageBoxButtons.OK, MessageBoxIcon.Error);
            return 1;
        }
    }
}
