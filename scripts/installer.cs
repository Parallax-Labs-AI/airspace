using System;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Diagnostics;
using System.Windows.Forms;
using System.Runtime.InteropServices;
using Microsoft.Win32;
using System.Reflection;
using System.Text;

[assembly: AssemblyTitle("Airspace Setup")]
[assembly: AssemblyProduct("Airspace")]
[assembly: AssemblyCompany("Parallax Labs")]
[assembly: AssemblyVersion("0.158.2.0")]
[assembly: AssemblyFileVersion("0.158.2.0")]

static class Setup {
    static readonly string DefaultRoot = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Programs", "Airspace");
    static string Root = DefaultRoot;
    static readonly string StartMenu = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "Airspace");
    static readonly string UninstallKey = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\Airspace";
    const string Marker = "AIRSPACEZIP01";
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool MoveFileEx(string from, string to, int flags);
    [STAThread] static int Main(string[] args) {
        Application.EnableVisualStyles();
        try {
            if (args.Contains("--verify")) { using (var archive = OpenPayload()) { return archive.Entries.Any(e => e.FullName == "airspace.exe") && archive.Entries.Any(e => e.FullName == "libcef.dll") && !archive.Entries.Any(e => e.FullName.StartsWith("llama/") || e.FullName.StartsWith("models/")) ? 0 : 1; } }
            if (args.Contains("--uninstall")) { Root = Path.GetDirectoryName(Assembly.GetExecutingAssembly().Location); return Uninstall(); }
            string existingVersion;
            Root = FindInstallLocation(out existingVersion);
            bool upgrading = File.Exists(Path.Combine(Root,"airspace.exe"));
            string action = upgrading ? "Upgrade the existing Airspace installation" + (String.IsNullOrWhiteSpace(existingVersion) ? "" : " (" + existingVersion + ")") + " to 0.158.2?" : "Install Airspace 0.158.2 for this Windows account?";
            if (MessageBox.Show(action + "\n\nLocation: " + Root + "\n\nAirspace AI is optional and can be downloaded separately during browser setup. Existing browsing data and AI files will be kept.", "Airspace Setup", MessageBoxButtons.OKCancel, MessageBoxIcon.Information) != DialogResult.OK) return 0;
            EnsureClosed();
            using (var progress = new Form { Text="Installing Airspace", Width=460, Height=115, StartPosition=FormStartPosition.CenterScreen, FormBorderStyle=FormBorderStyle.FixedDialog, MaximizeBox=false, MinimizeBox=false, ControlBox=false }) {
                var label = new Label { Text="Installing Airspace. This may take a few minutes…", Left=20, Top=15, Width=400 };
                var bar = new ProgressBar { Left=20, Top=40, Width=400, Style=ProgressBarStyle.Marquee };
                progress.Controls.Add(label); progress.Controls.Add(bar);
                Exception failure=null;
                var worker=new System.ComponentModel.BackgroundWorker();
                worker.DoWork+=(sender,eventArgs)=>Install();
                worker.RunWorkerCompleted+=(sender,eventArgs)=>{ failure=eventArgs.Error; progress.Close(); };
                progress.Shown+=(sender,eventArgs)=>worker.RunWorkerAsync();
                Application.Run(progress);
                if(failure!=null) throw new IOException("Installation failed: "+failure.Message,failure);
            }
            if (MessageBox.Show("Airspace is installed. Open it now?\n\nTo make it your default browser, choose Airspace in Windows Settings > Apps > Default apps.", "Airspace Setup", MessageBoxButtons.YesNo, MessageBoxIcon.Information) == DialogResult.Yes)
                Process.Start(Path.Combine(Root,"airspace.exe"));
            return 0;
        } catch (Exception ex) { MessageBox.Show(ex.Message, "Airspace Setup", MessageBoxButtons.OK, MessageBoxIcon.Error); return 1; }
    }
    static string FindInstallLocation(out string version) {
        version = null;
        using (var key = Registry.CurrentUser.OpenSubKey(UninstallKey)) {
            if (key != null) {
                version = key.GetValue("DisplayVersion") as string;
                string location = key.GetValue("InstallLocation") as string;
                if (!String.IsNullOrWhiteSpace(location) && Path.IsPathRooted(location)) {
                    string full = Path.GetFullPath(location);
                    if (File.Exists(Path.Combine(full, "airspace.exe"))) return full;
                }
            }
        }
        version = null;
        return DefaultRoot;
    }
    static ZipArchive OpenPayload() {
        var file = File.OpenRead(Assembly.GetExecutingAssembly().Location);
        try {
            file.Position = file.Length - (Marker.Length + 8);
            var reader = new BinaryReader(file, Encoding.ASCII, true);
            long offset = reader.ReadInt64(); string marker = Encoding.ASCII.GetString(reader.ReadBytes(Marker.Length));
            if (marker != Marker || offset < 0 || offset >= file.Length - Marker.Length - 8) throw new InvalidDataException("The installer payload is missing or damaged.");
            return new ZipArchive(new SliceStream(file, offset, file.Length-offset-Marker.Length-8), ZipArchiveMode.Read);
        } catch { file.Dispose(); throw; }
    }
    static string SafePath(string name) {
        string basePath = Path.GetFullPath(Root).TrimEnd(Path.DirectorySeparatorChar) + Path.DirectorySeparatorChar;
        string full = Path.GetFullPath(Path.Combine(basePath, name.Replace('/', Path.DirectorySeparatorChar)));
        if (!full.StartsWith(basePath, StringComparison.OrdinalIgnoreCase)) throw new InvalidDataException("Invalid installer file path.");
        return full;
    }
    static void EnsureSafeDirectories(string path) {
        string dir=Path.GetDirectoryName(path), root=Path.GetFullPath(Root).TrimEnd(Path.DirectorySeparatorChar);
        for(string current=dir; current!=null && current.StartsWith(root,StringComparison.OrdinalIgnoreCase); current=Path.GetDirectoryName(current))
            if(Directory.Exists(current) && (File.GetAttributes(current)&FileAttributes.ReparsePoint)!=0) throw new IOException("Airspace's installation directory contains a link. Choose a normal installation directory.");
    }
    static void EnsureClosed() {
        foreach(var process in Process.GetProcessesByName("airspace")) {
            try { if (String.Equals(process.MainModule.FileName, Path.Combine(Root,"airspace.exe"), StringComparison.OrdinalIgnoreCase)) throw new InvalidOperationException("Close all installed Airspace windows before continuing."); }
            catch(System.ComponentModel.Win32Exception) { throw new InvalidOperationException("Close Airspace before continuing."); }
            finally { process.Dispose(); }
        }
    }
    static void Install() {
        Directory.CreateDirectory(Root);
        var installed = new System.Collections.Generic.List<string>();
        string oldManifest = Path.Combine(Root,"installed-files.txt");
        var previouslyInstalled = File.Exists(oldManifest) ? new System.Collections.Generic.HashSet<string>(File.ReadAllLines(oldManifest), StringComparer.OrdinalIgnoreCase) : new System.Collections.Generic.HashSet<string>(StringComparer.OrdinalIgnoreCase);
        using (var archive = OpenPayload()) foreach (var entry in archive.Entries) {
            if (entry.FullName.EndsWith("/")) continue;
            string destination=SafePath(entry.FullName); EnsureSafeDirectories(destination); Directory.CreateDirectory(Path.GetDirectoryName(destination));
            if(File.Exists(destination) && (File.GetAttributes(destination)&FileAttributes.ReparsePoint)!=0) throw new IOException("An installation file is a link: "+destination);
            if(entry.FullName.StartsWith("models/",StringComparison.OrdinalIgnoreCase) && File.Exists(destination)) {
                if(previouslyInstalled.Contains(entry.FullName)) installed.Add(entry.FullName);
                continue;
            }
            using (var input=entry.Open()) using (var output=new FileStream(destination, FileMode.Create, FileAccess.Write, FileShare.None)) input.CopyTo(output, 1024*1024);
            installed.Add(entry.FullName);
        }
        File.WriteAllLines(Path.Combine(Root,"installed-files.txt"), installed.ToArray());
        Directory.CreateDirectory(StartMenu);
        Shortcut(Path.Combine(StartMenu,"Airspace.lnk"), Path.Combine(Root,"airspace.exe"));
        using(var key=Registry.CurrentUser.CreateSubKey(UninstallKey)) {
            key.SetValue("DisplayName","Airspace"); key.SetValue("DisplayVersion","0.158.2"); key.SetValue("Publisher","Parallax Labs");
            key.SetValue("InstallLocation",Root); key.SetValue("DisplayIcon",Path.Combine(Root,"airspace.exe"));
            key.SetValue("UninstallString","\""+Path.Combine(Root,"uninstall.exe")+"\" --uninstall"); key.SetValue("NoModify",1,RegistryValueKind.DWord); key.SetValue("NoRepair",1,RegistryValueKind.DWord);
        }
        using(var p=Process.Start(new ProcessStartInfo(Path.Combine(Root,"airspace.exe"),"--register-browser-only") { UseShellExecute=false, CreateNoWindow=true })) { p.WaitForExit(); if(p.ExitCode!=0) throw new IOException("Windows browser registration failed."); }
    }
    static void Shortcut(string path,string target) {
        Type type=Type.GetTypeFromProgID("WScript.Shell"); dynamic shell=Activator.CreateInstance(type); dynamic link=shell.CreateShortcut(path); link.TargetPath=target; link.WorkingDirectory=Root; link.Save();
    }
    static int Uninstall() {
        if(MessageBox.Show("Uninstall Airspace?\n\nYour browsing data, AI downloads, downloaded files, and other files you added will be kept.","Uninstall Airspace",MessageBoxButtons.YesNo,MessageBoxIcon.Question)!=DialogResult.Yes) return 0;
        EnsureClosed();
        string manifest=Path.Combine(Root,"installed-files.txt");
        if(!File.Exists(manifest)) throw new IOException("The installation manifest is missing; no files were removed.");
        foreach(string relative in File.ReadAllLines(manifest)) {
            string path=SafePath(relative); EnsureSafeDirectories(path);
            if(String.Equals(path,Assembly.GetExecutingAssembly().Location,StringComparison.OrdinalIgnoreCase)) { MoveFileEx(path,null,4); continue; }
            if(File.Exists(path)) File.Delete(path);
        }
        File.Delete(manifest);
        foreach(string dir in new[]{Path.Combine(Root,"locales"),Path.Combine(Root,"models"),Path.Combine(Root,"llama"),Root}) if(Directory.Exists(dir) && !Directory.EnumerateFileSystemEntries(dir).Any()) Directory.Delete(dir);
        string shortcut=Path.Combine(StartMenu,"Airspace.lnk"); if(File.Exists(shortcut)) File.Delete(shortcut);
        if(Directory.Exists(StartMenu) && !Directory.EnumerateFileSystemEntries(StartMenu).Any()) Directory.Delete(StartMenu);
        using(var key=Registry.CurrentUser.OpenSubKey(@"Software\Classes\AirspaceHTML\shell\open\command")) {
            string command=key==null?"":key.GetValue("") as string;
            if(command!=null && command.StartsWith("\""+Path.Combine(Root,"airspace.exe")+"\"",StringComparison.OrdinalIgnoreCase)) {
                Registry.CurrentUser.DeleteSubKeyTree(@"Software\Classes\AirspaceHTML",false);
                Registry.CurrentUser.DeleteSubKeyTree(@"Software\Classes\AirspacePDF",false);
                Registry.CurrentUser.DeleteSubKeyTree(@"Software\Airspace\Capabilities",false);
                using(var registered=Registry.CurrentUser.OpenSubKey(@"Software\RegisteredApplications",true)) if(registered!=null) registered.DeleteValue("Airspace",false);
            }
        }
        Registry.CurrentUser.DeleteSubKeyTree(UninstallKey,false);
        MessageBox.Show("Airspace was uninstalled. Your browsing data was kept.","Airspace",MessageBoxButtons.OK,MessageBoxIcon.Information); return 0;
    }
}
sealed class SliceStream : Stream {
    readonly Stream inner; readonly long start,length; long position;
    public SliceStream(Stream inner,long start,long length) { this.inner=inner;this.start=start;this.length=length; }
    public override bool CanRead {get{return true;}} public override bool CanSeek {get{return true;}} public override bool CanWrite {get{return false;}}
    public override long Length {get{return length;}} public override long Position {get{return position;} set{Seek(value,SeekOrigin.Begin);}}
    public override int Read(byte[] buffer,int offset,int count) { inner.Position=start+position; int n=inner.Read(buffer,offset,(int)Math.Min(count,length-position));position+=n;return n; }
    public override long Seek(long offset,SeekOrigin origin) { long p=(origin==SeekOrigin.Begin?0:origin==SeekOrigin.Current?position:length)+offset;if(p<0||p>length) throw new IOException("Invalid archive offset.");return position=p; }
    protected override void Dispose(bool disposing) {if(disposing)inner.Dispose();base.Dispose(disposing);} public override void Flush() {} public override void SetLength(long value) {throw new NotSupportedException();} public override void Write(byte[] b,int o,int c) {throw new NotSupportedException();}
}
