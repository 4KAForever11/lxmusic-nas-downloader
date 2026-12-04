using System;
using System.Diagnostics;
using System.IO;
using System.Security.Cryptography;
using System.Threading;
using System.Windows.Forms;

internal static class ApplyUpdate {
    private static void Verify(string file, string expected) {
        using (var stream = File.OpenRead(file))
        using (var sha = SHA256.Create()) {
            string digest = BitConverter.ToString(sha.ComputeHash(stream)).Replace("-", "");
            if (!String.Equals(digest, expected, StringComparison.OrdinalIgnoreCase))
                throw new InvalidDataException("更新包校验失败，请重新下载。");
        }
    }

    private static void WaitForExit(int pid) {
        try {
            using (var parent = Process.GetProcessById(pid)) {
                if (!parent.WaitForExit(60000)) throw new IOException("软件仍在运行。");
            }
        } catch (ArgumentException) { /* Already closed. */ }
    }

    private static Process Start(string exe, string args) {
        return Process.Start(new ProcessStartInfo(exe, args) {
            UseShellExecute = false, WorkingDirectory = Path.GetDirectoryName(exe)
        });
    }

    private static void ReplacePortable(string source, string target, string hash) {
        string next = target + "." + Guid.NewGuid().ToString("N") + ".new";
        string backup = next + ".bak";
        try {
            File.Copy(source, next);
            Verify(next, hash);
            // The portable launcher owns the original EXE until it finishes cleanup.
            for (int attempt = 0; ; attempt++) {
                try { File.Replace(next, target, backup); break; }
                catch (IOException) { if (attempt >= 120) throw; Thread.Sleep(500); }
            }
            try { Start(target, ""); }
            catch { File.Replace(backup, target, null); throw; }
            File.Delete(backup);
        } finally { File.Delete(next); }
    }

    [STAThread]
    private static int Main(string[] args) {
        try {
            if (args.Length != 4) return 2;
            string target = Path.GetFullPath(args[2]);
            string update = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "update.exe");
            if (!File.Exists(target)) throw new FileNotFoundException("原程序已移动。", target);
            WaitForExit(Int32.Parse(args[1]));
            if (args[0] == "Portable") ReplacePortable(update, target, args[3]);
            else if (args[0] == "Setup") {
                Verify(update, args[3]);
                using (var installer = Start(update, "/S --updated --force-run /D=" + Path.GetDirectoryName(target))) {
                    installer.WaitForExit();
                    if (installer.ExitCode != 0) throw new IOException("安装程序退出码 " + installer.ExitCode);
                }
            } else return 2;
            File.Delete(update);
            return 0;
        } catch (Exception error) {
            MessageBox.Show(error.Message, "洛雪音乐下载器 · 更新失败", MessageBoxButtons.OK, MessageBoxIcon.Error);
            return 1;
        }
    }
}
