$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
# Only path evidence leaves this helper. Never serialize process arguments,
# the environment block, authentication files, or other environment variables.
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Security.Principal;
using System.Text;

public static class SoloCodexLocation {
    public sealed class Match {
        public int pid;
        public string directory;
        public string source;
        public string secondDirectory;
    }
    public sealed class Result {
        public bool supported;
        public int unreadable;
        public int engines;
        public int otherEngines;
        public string blocked;
        public List<Match> matches = new List<Match>();
    }
    [StructLayout(LayoutKind.Sequential)]
    struct BasicInformation {
        public IntPtr exitStatus, peb, affinity, priority, pid, parent;
    }
    [UnmanagedFunctionPointer(CallingConvention.Winapi)]
    delegate int QueryProcess(IntPtr process, int kind, ref BasicInformation data, int length, out int returned);
    [DllImport("kernel32.dll")] static extern IntPtr GetModuleHandle(string module);
    [DllImport("kernel32.dll", CharSet=CharSet.Ansi)] static extern IntPtr GetProcAddress(IntPtr module, string name);
    [DllImport("kernel32.dll", SetLastError=true)] static extern IntPtr OpenProcess(uint access, bool inherit, int pid);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll")] static extern bool IsWow64Process2(IntPtr handle, out ushort process, out ushort native);
    [DllImport("kernel32.dll")] static extern bool ReadProcessMemory(IntPtr process, IntPtr address, byte[] buffer, IntPtr size, out IntPtr read);
    [DllImport("kernel32.dll")] static extern bool GetExitCodeProcess(IntPtr process, out uint code);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode)] static extern bool QueryFullProcessImageName(IntPtr process, uint flags, StringBuilder path, ref uint length);
    [DllImport("advapi32.dll", SetLastError=true)] static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("userenv.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool GetUserProfileDirectory(IntPtr token, StringBuilder path, ref uint length);
    [DllImport("shell32.dll", CharSet=CharSet.Unicode)] static extern IntPtr CommandLineToArgvW(string text, out int count);
    [DllImport("kernel32.dll")] static extern IntPtr LocalFree(IntPtr memory);

    static byte[] Read(IntPtr handle, long address, int size) {
        if (address < 65536 || address > 0x00007fffffffffffL || size < 1 || size > 262144) throw new InvalidOperationException();
        byte[] bytes = new byte[size];
        IntPtr read;
        if (!ReadProcessMemory(handle, new IntPtr(address), bytes, new IntPtr(size), out read) || read.ToInt64() != size) {
            Array.Clear(bytes, 0, bytes.Length);
            throw new InvalidOperationException();
        }
        return bytes;
    }
    static long Pointer(IntPtr handle, long address) {
        byte[] bytes = Read(handle, address, 8);
        try { return BitConverter.ToInt64(bytes, 0); }
        finally { Array.Clear(bytes, 0, bytes.Length); }
    }
    static bool IsEngine(IntPtr handle, long parameters) {
        byte[] descriptor = Read(handle, parameters + 0x70, 16);
        byte[] bytes = null;
        IntPtr arguments = IntPtr.Zero;
        try {
            int length = BitConverter.ToUInt16(descriptor, 0);
            int capacity = BitConverter.ToUInt16(descriptor, 2);
            if (length == 0 || length % 2 != 0 || length > capacity) throw new InvalidOperationException();
            bytes = Read(handle, BitConverter.ToInt64(descriptor, 8), length);
            int count;
            arguments = CommandLineToArgvW(Encoding.Unicode.GetString(bytes), out count);
            if (arguments == IntPtr.Zero || count < 2 || count > 1024) return false;
            // Desktop builds can put global -c options before the subcommand.
            // Skip their values, so a config value "app-server" is not evidence.
            for (int i = 1; i < count; i++) {
                string arg = Marshal.PtrToStringUni(Marshal.ReadIntPtr(arguments, i * IntPtr.Size));
                if (arg == "app-server") return true;
                if (arg == "-c" || arg == "--config" || arg == "--profile" || arg == "-p" || arg == "--enable" || arg == "--disable") { i++; continue; }
                if (arg.StartsWith("--config=", StringComparison.Ordinal) || arg.StartsWith("--profile=", StringComparison.Ordinal)) continue;
                if (arg == "--analytics-default-enabled") continue;
                return false;
            }
            return false;
        } finally {
            if (arguments != IntPtr.Zero) LocalFree(arguments);
            Array.Clear(descriptor, 0, descriptor.Length);
            if (bytes != null) Array.Clear(bytes, 0, bytes.Length);
        }
    }
    static string EnvironmentValue(IntPtr handle, long environment, string name) {
        // x64 Windows process parameters are internal. Every pointer/read is
        // checked and unsupported layouts fail closed. Never request elevation.
        List<char> entry = new List<char>();
        string home = null;
        bool previousNull = false;
        int total = 0;
        try {
            while (total < 262144) {
                long current = environment + total;
                int size = (int)Math.Min(4096 - (current & 4095), 262144 - total);
                if (size % 2 != 0) throw new InvalidOperationException();
                byte[] bytes = Read(handle, current, size);
                try {
                    for (int offset = 0; offset < size; offset += 2) {
                        char value = (char)(bytes[offset] | bytes[offset + 1] << 8);
                        if (value == '\0') {
                            if (previousNull) return home;
                            string prefix = name + "=";
                            if (entry.Count >= prefix.Length) {
                                bool matches = true;
                                for (int i = 0; i < prefix.Length; i++)
                                    if (Char.ToUpperInvariant(entry[i]) != prefix[i]) matches = false;
                                if (matches) {
                                    string found = new string(entry.GetRange(prefix.Length, entry.Count - prefix.Length).ToArray());
                                    if (home != null && !String.Equals(home, found, StringComparison.Ordinal)) throw new InvalidOperationException();
                                    home = found;
                                }
                            }
                            for (int i = 0; i < entry.Count; i++) entry[i] = '\0';
                            entry.Clear();
                            previousNull = true;
                        } else {
                            previousNull = false;
                            entry.Add(value);
                            if (entry.Count > 65535) throw new InvalidOperationException();
                        }
                    }
                } finally { Array.Clear(bytes, 0, bytes.Length); }
                total += size;
            }
            throw new InvalidOperationException();
        } finally {
            for (int i = 0; i < entry.Count; i++) entry[i] = '\0';
            entry.Clear();
        }
    }
    static bool DesktopAncestor(QueryProcess query, long parent) {
        HashSet<long> seen = new HashSet<long>();
        // Only direct desktop children count. A user's script or another tool
        // launched from a Codex terminal must not inherit desktop authority.
        for (int depth = 0; parent > 0 && depth < 1 && seen.Add(parent); depth++) {
            IntPtr handle = OpenProcess(0x400, false, checked((int)parent));
            if (handle == IntPtr.Zero) throw new InvalidOperationException();
            try {
                StringBuilder image = new StringBuilder(32768);
                uint length = (uint)image.Capacity;
                if (!QueryFullProcessImageName(handle, 0, image, ref length)) throw new InvalidOperationException();
                string path = image.ToString();
                string leaf = System.IO.Path.GetFileName(path);
                if (String.Equals(leaf, "ChatGPT.exe", StringComparison.OrdinalIgnoreCase) || String.Equals(leaf, "Codex.exe", StringComparison.OrdinalIgnoreCase)) {
                    if (path.IndexOf("\\WindowsApps\\OpenAI.Codex_", StringComparison.OrdinalIgnoreCase) >= 0) return true;
                    FileVersionInfo version = FileVersionInfo.GetVersionInfo(path);
                    if (String.Equals(version.CompanyName, "OpenAI", StringComparison.OrdinalIgnoreCase) &&
                        (String.Equals(version.ProductName, "ChatGPT", StringComparison.OrdinalIgnoreCase) || String.Equals(version.ProductName, "Codex", StringComparison.OrdinalIgnoreCase))) return true;
                }
                BasicInformation information = new BasicInformation();
                int returned;
                if (query(handle, 0, ref information, Marshal.SizeOf(typeof(BasicInformation)), out returned) < 0) throw new InvalidOperationException();
                parent = information.parent.ToInt64();
            } finally { CloseHandle(handle); }
        }
        return false;
    }
    public static Result Scan(int onlyPid) {
        Result result = new Result();
        if (!Environment.Is64BitProcess) return result;
        IntPtr queryAddress = GetProcAddress(GetModuleHandle("ntdll.dll"), "NtQueryInformationProcess");
        if (queryAddress == IntPtr.Zero) return result;
        QueryProcess query = (QueryProcess)Marshal.GetDelegateForFunctionPointer(queryAddress, typeof(QueryProcess));
        result.supported = true;
        string user;
        using (WindowsIdentity current = WindowsIdentity.GetCurrent()) user = current.User.Value;
        int session = Process.GetCurrentProcess().SessionId;
        Process[] processes = onlyPid == 0 ? Process.GetProcessesByName("codex") : new Process[] { Process.GetProcessById(onlyPid) };
        if (processes.Length > 64) { result.unreadable = processes.Length; foreach (Process process in processes) process.Dispose(); return result; }
        foreach (Process process in processes) {
            IntPtr handle = IntPtr.Zero, token = IntPtr.Zero;
            bool sameUser = false;
            try {
                if (process.SessionId != session || !String.Equals(process.ProcessName, "codex", StringComparison.OrdinalIgnoreCase)) continue;
                // Query-only handle first excludes other users before reading memory.
                handle = OpenProcess(0x1000, false, process.Id);
                if (handle == IntPtr.Zero || !OpenProcessToken(handle, 8, out token)) throw new InvalidOperationException();
                using (WindowsIdentity identity = new WindowsIdentity(token)) sameUser = identity.User.Value == user;
                if (!sameUser) continue;
                CloseHandle(handle);
                handle = OpenProcess(0x410, false, process.Id);
                if (handle == IntPtr.Zero) throw new InvalidOperationException();
                ushort target, native;
                if (!IsWow64Process2(handle, out target, out native) || target != 0 || native != 0x8664) throw new InvalidOperationException();
                BasicInformation information = new BasicInformation();
                int returned;
                if (query(handle, 0, ref information, Marshal.SizeOf(typeof(BasicInformation)), out returned) < 0 || information.pid.ToInt64() != process.Id) throw new InvalidOperationException();
                long parameters = Pointer(handle, information.peb.ToInt64() + 0x20);
                if (!IsEngine(handle, parameters)) continue;
                if (onlyPid == 0 && !DesktopAncestor(query, information.parent.ToInt64())) { result.otherEngines++; continue; }
                result.engines++;
                long environment = Pointer(handle, parameters + 0x80);
                string home = EnvironmentValue(handle, environment, "CODEX_HOME");
                if (Pointer(handle, parameters + 0x80) != environment) throw new InvalidOperationException();
                string source = "CODEX_HOME";
                if (String.IsNullOrWhiteSpace(home)) {
                    StringBuilder profile = new StringBuilder(32768);
                    uint length = (uint)profile.Capacity;
                    if (!GetUserProfileDirectory(token, profile, ref length)) throw new InvalidOperationException();
                    home = System.IO.Path.Combine(profile.ToString(), ".codex");
                    source = "user-profile";
                }
                uint exit;
                if (!GetExitCodeProcess(handle, out exit) || exit != 259) throw new InvalidOperationException();
                result.matches.Add(new Match { pid = process.Id, directory = home, source = source });
            } catch {
                // Ignore a process that exited during enumeration. Unknown state
                // of a live, same-session process blocks automatic selection.
                try { if (!process.HasExited) result.unreadable++; } catch { result.unreadable++; }
            } finally {
                if (token != IntPtr.Zero) CloseHandle(token);
                if (handle != IntPtr.Zero) CloseHandle(handle);
                process.Dispose();
            }
        }
        return result;
    }
    static List<string> Arguments(IntPtr handle, long parameters) {
        byte[] descriptor = Read(handle, parameters + 0x70, 16);
        byte[] bytes = null;
        IntPtr arguments = IntPtr.Zero;
        try {
            int length = BitConverter.ToUInt16(descriptor, 0), capacity = BitConverter.ToUInt16(descriptor, 2);
            if (length == 0 || length % 2 != 0 || length > capacity) throw new InvalidOperationException();
            bytes = Read(handle, BitConverter.ToInt64(descriptor, 8), length);
            int count;
            arguments = CommandLineToArgvW(Encoding.Unicode.GetString(bytes), out count);
            if (arguments == IntPtr.Zero || count < 1 || count > 1024) throw new InvalidOperationException();
            List<string> result = new List<string>();
            for (int i=0; i<count; i++) result.Add(Marshal.PtrToStringUni(Marshal.ReadIntPtr(arguments, i * IntPtr.Size)));
            return result;
        } finally {
            if (arguments != IntPtr.Zero) LocalFree(arguments);
            Array.Clear(descriptor, 0, descriptor.Length);
            if (bytes != null) Array.Clear(bytes, 0, bytes.Length);
        }
    }
    static string Profile(IntPtr token) {
        StringBuilder path = new StringBuilder(32768); uint size = (uint)path.Capacity;
        if (!GetUserProfileDirectory(token, path, ref size)) throw new InvalidOperationException();
        return path.ToString();
    }
    static string Image(IntPtr handle) {
        StringBuilder path = new StringBuilder(32768); uint size = (uint)path.Capacity;
        if (!QueryFullProcessImageName(handle, 0, path, ref size)) throw new InvalidOperationException();
        return path.ToString();
    }
    static bool HasFlag(List<string> arguments, string flag) {
        for (int i=1; i<arguments.Count; i++) if (arguments[i] == flag || arguments[i].StartsWith(flag + "=", StringComparison.Ordinal)) return true;
        return false;
    }
    static bool NodeClaudeCode(List<string> arguments) {
        for (int i=1; i<arguments.Count; i++) {
            string value = arguments[i];
            if (value == "--require" || value == "-r" || value == "--import" || value == "--loader") {i++;continue;}
            if (value.StartsWith("-", StringComparison.Ordinal)) continue;
            string path = value.Replace('/', '\\');
            return path.EndsWith("\\@anthropic-ai\\claude-code\\cli.js", StringComparison.OrdinalIgnoreCase) && System.IO.File.Exists(value);
        }
        return false;
    }
    static bool ManagedDesktopRoute() {
        foreach (Microsoft.Win32.RegistryKey root in new Microsoft.Win32.RegistryKey[] {Microsoft.Win32.Registry.LocalMachine, Microsoft.Win32.Registry.CurrentUser}) {
            using (Microsoft.Win32.RegistryKey key = root.OpenSubKey("SOFTWARE\\Policies\\Claude", false)) {
                if (key == null) continue;
                foreach (string name in key.GetValueNames()) {
                    // Value names only: never return or decode managed secrets.
                    if (name.Equals("inferenceProvider", StringComparison.OrdinalIgnoreCase) || name.Equals("bootstrapUrl", StringComparison.OrdinalIgnoreCase)) return true;
                }
            }
        }
        return false;
    }
    public static Result ScanClaude(bool desktop, int onlyPid) {
        return ScanClaude(desktop,onlyPid,new int[0]);
    }
    public static Result ScanClaude(bool desktop, int onlyPid, int[] nodeCandidates) {
        Result result = new Result();
        if (!Environment.Is64BitProcess) return result;
        IntPtr address = GetProcAddress(GetModuleHandle("ntdll.dll"), "NtQueryInformationProcess");
        if (address == IntPtr.Zero) return result;
        QueryProcess query = (QueryProcess)Marshal.GetDelegateForFunctionPointer(address, typeof(QueryProcess));
        result.supported=true;
        if (desktop && ManagedDesktopRoute()) {result.unreadable=1;result.blocked="managed-route";return result;}
        string user; using (WindowsIdentity identity = WindowsIdentity.GetCurrent()) user=identity.User.Value;
        int session = Process.GetCurrentProcess().SessionId;
        List<Process> processes = new List<Process>();
        if (onlyPid != 0) processes.Add(Process.GetProcessById(onlyPid));
        else { processes.AddRange(Process.GetProcessesByName("claude")); if (!desktop) {HashSet<int> ids=new HashSet<int>(nodeCandidates);foreach(Process candidate in Process.GetProcessesByName("node")) {if(ids.Contains(candidate.Id))processes.Add(candidate);else candidate.Dispose();}} }
        if (processes.Count > 128) {result.unreadable=processes.Count;foreach (Process process in processes) process.Dispose();return result;}
        foreach (Process process in processes) {
            IntPtr handle=IntPtr.Zero, token=IntPtr.Zero;
            try {
                if (process.SessionId != session) continue;
                handle=OpenProcess(0x1000,false,process.Id);
                if (handle == IntPtr.Zero || !OpenProcessToken(handle,8,out token)) throw new InvalidOperationException();
                using (WindowsIdentity identity = new WindowsIdentity(token)) if (identity.User.Value != user) continue;
                string image=Image(handle);
                bool node=String.Equals(process.ProcessName,"node",StringComparison.OrdinalIgnoreCase);
                bool nativeCode=false, nativeDesktop=false;
                if (!node) {
                    FileVersionInfo version=FileVersionInfo.GetVersionInfo(image);
                    bool anthropic=(version.CompanyName ?? "").IndexOf("Anthropic",StringComparison.OrdinalIgnoreCase)>=0;
                    nativeCode=anthropic && String.Equals(version.ProductName,"Claude Code",StringComparison.OrdinalIgnoreCase);
                    nativeDesktop=(anthropic && (String.Equals(version.ProductName,"Claude",StringComparison.OrdinalIgnoreCase) || String.Equals(version.ProductName,"Claude Desktop",StringComparison.OrdinalIgnoreCase))) || image.IndexOf("\\WindowsApps\\Claude_",StringComparison.OrdinalIgnoreCase)>=0;
                    if (desktop ? !nativeDesktop : !nativeCode) {result.otherEngines++;continue;}
                } else if (desktop) continue;
                CloseHandle(handle);handle=OpenProcess(0x410,false,process.Id);
                if (handle == IntPtr.Zero) throw new InvalidOperationException();
                ushort target,native;
                if (!IsWow64Process2(handle,out target,out native) || target != 0 || native != 0x8664) throw new InvalidOperationException();
                BasicInformation information=new BasicInformation();int returned;
                if (query(handle,0,ref information,Marshal.SizeOf(typeof(BasicInformation)),out returned)<0 || information.pid.ToInt64()!=process.Id) throw new InvalidOperationException();
                long parameters=Pointer(handle,information.peb.ToInt64()+0x20);
                List<string> arguments=Arguments(handle,parameters);
                if (node && !NodeClaudeCode(arguments)) continue;
                if (desktop && HasFlag(arguments,"--type")) continue;
                long environment=Pointer(handle,parameters+0x80);
                if (!desktop && !String.IsNullOrEmpty(EnvironmentValue(handle,environment,"CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST"))) {result.otherEngines++;continue;}
                // A dedicated settings file/source override can mask user settings.
                // Ask the user to open the standard client rather than claim success.
                if (!desktop && (HasFlag(arguments,"--settings") || HasFlag(arguments,"--setting-sources") || HasFlag(arguments,"--settings-sources"))) {result.blocked="settings-override";throw new InvalidOperationException();}
                string directory, second=null, source;
                if (desktop) {
                    if (!String.IsNullOrEmpty(EnvironmentValue(handle,environment,"CLAUDE_USER_DATA_DIR"))) {result.blocked="custom-desktop";throw new InvalidOperationException();}
                    string root=EnvironmentValue(handle,environment,"LOCALAPPDATA");
                    if (String.IsNullOrWhiteSpace(root)) {
                        root=EnvironmentValue(handle,environment,"APPDATA");
                        if (String.IsNullOrWhiteSpace(root)) root=System.IO.Path.Combine(Profile(token),"AppData","Roaming");
                    }
                    directory=System.IO.Path.Combine(root,"Claude");second=System.IO.Path.Combine(root,"Claude-3p");source="desktop-local-configLibrary";
                } else {
                    directory=EnvironmentValue(handle,environment,"CLAUDE_CONFIG_DIR");source="CLAUDE_CONFIG_DIR";
                    if (String.IsNullOrWhiteSpace(directory)) {
                        string profile=EnvironmentValue(handle,environment,"USERPROFILE");
                        if (String.IsNullOrWhiteSpace(profile)) profile=Profile(token);
                        directory=System.IO.Path.Combine(profile,".claude");source="user-profile";
                    }
                }
                if (Pointer(handle,parameters+0x80)!=environment) throw new InvalidOperationException();
                uint exit;if(!GetExitCodeProcess(handle,out exit) || exit!=259) throw new InvalidOperationException();
                result.engines++;result.matches.Add(new Match {pid=process.Id,directory=directory,secondDirectory=second,source=source});
            } catch {
                try {if(!process.HasExited)result.unreadable++;} catch {result.unreadable++;}
            } finally {
                if(token!=IntPtr.Zero)CloseHandle(token);if(handle!=IntPtr.Zero)CloseHandle(handle);process.Dispose();
            }
        }
        return result;
    }

    public sealed class WBMatch {
        public int pid;
        public long parentPid;
        public string role, executable, configDirectory, source, userDataDirectory, tokenProfile;
        public bool configExists, modelsExists;
    }
    static bool SameImageParent(long parent, string executable) {
        if(parent<=0 || parent>Int32.MaxValue)return false;
        IntPtr handle=OpenProcess(0x1000,false,(int)parent);
        if(handle==IntPtr.Zero)return false;
        try{return String.Equals(Image(handle),executable,StringComparison.OrdinalIgnoreCase);}
        catch(InvalidOperationException){return false;}
        finally{CloseHandle(handle);}
    }
    public static List<WBMatch> ScanWorkBuddy() {
        if (!Environment.Is64BitProcess) throw new InvalidOperationException("x64 host required");
        List<WBMatch> result = new List<WBMatch>();
        QueryProcess query=(QueryProcess)Marshal.GetDelegateForFunctionPointer(GetProcAddress(GetModuleHandle("ntdll.dll"),"NtQueryInformationProcess"),typeof(QueryProcess));
        string caller;
        using(WindowsIdentity current=WindowsIdentity.GetCurrent()) caller=current.User.Value;
        int session=Process.GetCurrentProcess().SessionId;
        foreach(Process process in Process.GetProcessesByName("WorkBuddy")) {
            IntPtr handle=IntPtr.Zero,token=IntPtr.Zero;
            try {
                if(process.SessionId!=session) continue;
                handle=OpenProcess(0x1000,false,process.Id);
                if(handle==IntPtr.Zero || !OpenProcessToken(handle,8,out token)) throw new InvalidOperationException("process token unreadable");
                using(WindowsIdentity identity=new WindowsIdentity(token)) if(identity.User.Value!=caller) continue;
                StringBuilder executable=new StringBuilder(32768);uint len=(uint)executable.Capacity;
                if(!QueryFullProcessImageName(handle,0,executable,ref len)) throw new InvalidOperationException("image unreadable");
                var version=FileVersionInfo.GetVersionInfo(executable.ToString());
                if(!String.Equals(version.ProductName,"WorkBuddy",StringComparison.OrdinalIgnoreCase)) continue;
                CloseHandle(handle);handle=OpenProcess(0x410,false,process.Id);
                ushort target,native;
                if(handle==IntPtr.Zero || !IsWow64Process2(handle,out target,out native) || target!=0 || native!=0x8664) throw new InvalidOperationException("unsupported process architecture");
                BasicInformation info=new BasicInformation();int returned;
                if(query(handle,0,ref info,Marshal.SizeOf(typeof(BasicInformation)),out returned)<0 || info.pid.ToInt64()!=process.Id) throw new InvalidOperationException("process changed");
                // Only the desktop main owns path evidence. Electron/CLI children
                // can have large or scrubbed environments; keep them in the exit
                // gate without reading their environment as a directory source.
                if(SameImageParent(info.parent.ToInt64(),executable.ToString())) {
                    result.Add(new WBMatch{pid=process.Id,parentPid=info.parent.ToInt64(),role="node-worker",executable=executable.ToString()});
                    continue;
                }
                long parameters=Pointer(handle,info.peb.ToInt64()+0x20);
                long env=Pointer(handle,parameters+0x80);
                var args=Arguments(handle,parameters);
                string role="desktop-main";
                foreach(string arg in args) if(arg.StartsWith("--type=")) role=arg.Substring(7);
                if(role!="desktop-main") {
                    result.Add(new WBMatch{pid=process.Id,parentPid=info.parent.ToInt64(),role=role,executable=executable.ToString()});
                    continue;
                }
                if(EnvironmentValue(handle,env,"ELECTRON_RUN_AS_NODE")=="1") role="node-worker";
                string wb=EnvironmentValue(handle,env,"WORKBUDDY_CONFIG_DIR");
                string cb=EnvironmentValue(handle,env,"CODEBUDDY_CONFIG_DIR");
                string ud=EnvironmentValue(handle,env,"WORKBUDDY_USER_DATA_DIR");
                string folder=EnvironmentValue(handle,env,"WORKBUDDY_DATA_FOLDER_NAME");
                StringBuilder profile=new StringBuilder(32768);len=(uint)profile.Capacity;
                if(!GetUserProfileDirectory(token,profile,ref len)) throw new InvalidOperationException("profile unreadable");
                string config=!String.IsNullOrWhiteSpace(wb)?wb.Trim():!String.IsNullOrWhiteSpace(cb)?cb.Trim():System.IO.Path.Combine(profile.ToString(),String.IsNullOrWhiteSpace(folder)?".workbuddy":folder.Trim());
                string evidence=!String.IsNullOrWhiteSpace(wb)?"WORKBUDDY_CONFIG_DIR":!String.IsNullOrWhiteSpace(cb)?"CODEBUDDY_CONFIG_DIR":"process-token-profile + data-folder";
                if(!System.IO.Path.IsPathRooted(config)) throw new InvalidOperationException("relative config path unsupported");
                config=System.IO.Path.GetFullPath(config);
                uint exit;if(Pointer(handle,parameters+0x80)!=env || !GetExitCodeProcess(handle,out exit) || exit!=259) throw new InvalidOperationException("process changed during read");
                result.Add(new WBMatch{pid=process.Id,parentPid=info.parent.ToInt64(),role=role,executable=executable.ToString(),configDirectory=config,source=evidence,userDataDirectory=ud,tokenProfile=profile.ToString(),configExists=System.IO.Directory.Exists(config),modelsExists=System.IO.File.Exists(System.IO.Path.Combine(config,"models.json"))});
            } catch(Exception e) {
                try { if(!process.HasExited) throw new InvalidOperationException("WorkBuddy runtime read failed for pid "+process.Id+": "+e.Message); } catch(InvalidOperationException) { throw; }
            } finally {
                if(token!=IntPtr.Zero) CloseHandle(token);
                if(handle!=IntPtr.Zero) CloseHandle(handle);
                process.Dispose();
            }
        }
        return result;
    }


    public sealed class DSHMatch {
        public int pid;
        public long parentPid;
        public string role, executable, homeDirectory, source, profileDirectory, profileArgument, workingDirectory;
        public bool patchExists;
        public bool managedCredentialOverride;
    }
    static string ReadTextDescriptor(IntPtr handle,long pointer) {
        byte[] descriptor=Read(handle,pointer,16);byte[] text=null;
        try {
            int length=BitConverter.ToUInt16(descriptor,0),capacity=BitConverter.ToUInt16(descriptor,2);
            if(length==0)return "";
            if(length%2!=0 || length>capacity)throw new InvalidOperationException("invalid string");
            text=Read(handle,BitConverter.ToInt64(descriptor,8),length);
            return Encoding.Unicode.GetString(text);
        }finally{Array.Clear(descriptor,0,descriptor.Length);if(text!=null)Array.Clear(text,0,text.Length);}
    }
    public static List<DSHMatch> ScanDSH(string processName) {
        if(!Environment.Is64BitProcess)throw new InvalidOperationException("x64 required");
        var result=new List<DSHMatch>();
        QueryProcess query=(QueryProcess)Marshal.GetDelegateForFunctionPointer(GetProcAddress(GetModuleHandle("ntdll.dll"),"NtQueryInformationProcess"),typeof(QueryProcess));
        string caller;using(WindowsIdentity identity=WindowsIdentity.GetCurrent())caller=identity.User.Value;
        int session=Process.GetCurrentProcess().SessionId;
        foreach(Process process in Process.GetProcessesByName(processName)) {
            IntPtr handle=IntPtr.Zero,token=IntPtr.Zero;
            try {
                if(process.SessionId!=session)continue;
                handle=OpenProcess(0x1000,false,process.Id);
                if(handle==IntPtr.Zero || !OpenProcessToken(handle,8,out token))throw new InvalidOperationException("process unreadable");
                using(WindowsIdentity identity=new WindowsIdentity(token))if(identity.User.Value!=caller)continue;
                var exe=new StringBuilder(32768);uint len=(uint)exe.Capacity;
                if(!QueryFullProcessImageName(handle,0,exe,ref len))throw new InvalidOperationException("image unreadable");
                var version=FileVersionInfo.GetVersionInfo(exe.ToString());
                if(version.ProductName==null || version.ProductName.IndexOf("DeepSeek",StringComparison.OrdinalIgnoreCase)<0)continue;
                CloseHandle(handle);handle=OpenProcess(0x410,false,process.Id);
                ushort target,native;
                if(handle==IntPtr.Zero || !IsWow64Process2(handle,out target,out native)||target!=0||native!=0x8664)throw new InvalidOperationException("unsupported architecture");
                BasicInformation info=new BasicInformation();int returned;
                if(query(handle,0,ref info,Marshal.SizeOf(typeof(BasicInformation)),out returned)<0||info.pid.ToInt64()!=process.Id)throw new InvalidOperationException("process changed");
                long parameters=Pointer(handle,info.peb.ToInt64()+0x20),env=Pointer(handle,parameters+0x80);
                var args=Arguments(handle,parameters);string role="desktop-main",profileArg=null;
                for(int i=0;i<args.Count;i++) {
                    if(args[i].StartsWith("--type="))role=args[i].Substring(7);
                    if(args[i]=="--profile" && i+1<args.Count)profileArg=args[i+1];
                    if(args[i].StartsWith("--profile="))profileArg=args[i].Substring(10);
                }
                if(EnvironmentValue(handle,env,"ELECTRON_RUN_AS_NODE")=="1")role="node-host";
                string home=EnvironmentValue(handle,env,"DSH_HOME"),evidence="DSH_HOME";
                if(String.IsNullOrWhiteSpace(home)) {
                    var profile=new StringBuilder(32768);len=(uint)profile.Capacity;
                    if(!GetUserProfileDirectory(token,profile,ref len))throw new InvalidOperationException("profile unreadable");
                    home=System.IO.Path.Combine(profile.ToString(),".dsh");evidence="process-token-profile";
                }
                if(!System.IO.Path.IsPathRooted(home))throw new InvalidOperationException("relative home unsupported");
                home=System.IO.Path.GetFullPath(home);
                string profileDir=System.IO.Path.Combine(home,"profiles","desktop");
                uint exit;if(Pointer(handle,parameters+0x80)!=env || !GetExitCodeProcess(handle,out exit)||exit!=259)throw new InvalidOperationException("process exited");
                result.Add(new DSHMatch{pid=process.Id,parentPid=info.parent.ToInt64(),role=role,executable=exe.ToString(),homeDirectory=home,source=evidence,profileDirectory=profileDir,profileArgument=profileArg,workingDirectory=ReadTextDescriptor(handle,parameters+0x38),managedCredentialOverride=!String.IsNullOrWhiteSpace(EnvironmentValue(handle,env,"SOLOAPI_CONNECT_DSH_KEY")),patchExists=System.IO.File.Exists(System.IO.Path.Combine(profileDir,"cordis.patch.yml"))});
            }finally{if(token!=IntPtr.Zero)CloseHandle(token);if(handle!=IntPtr.Zero)CloseHandle(handle);process.Dispose();}
        }
        return result;
    }

}
'@
# SOLOAPI_PROBE_ENTRY
switch ($SoloClient) {
    {$_ -in 'workbuddy','dsh'} {
        $raw=if($SoloClient -eq 'workbuddy'){@([SoloCodexLocation]::ScanWorkBuddy())}else{@([SoloCodexLocation]::ScanDSH('DeepSeek Harness'))}
        $mains=@($raw | Where-Object {$_.role -eq 'desktop-main'})
        $workers=@($raw | Where-Object {$_.role -in 'node-host','node-worker'})
        $desktopMatches=@();$blocked=$null
        foreach($main in $mains){
            $exe=$main.executable
            $signature=Get-AuthenticodeSignature -LiteralPath $exe
            $wanted=if($SoloClient -eq 'workbuddy'){'Tencent'}else{'Hangzhou DeepSeek'}
            if($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch $wanted){$blocked='unverified-product';continue}
            $version=(Get-Item -LiteralPath $exe).VersionInfo.ProductVersion
            $directory=if($SoloClient -eq 'workbuddy'){$main.configDirectory}else{$main.homeDirectory}
            if($SoloClient -eq 'dsh'){
                $hosts=@($workers|Where-Object {$_.parentPid -eq $main.pid -and $_.role -eq 'node-host'})
                if($hosts.Count -eq 1 -and $hosts[0].managedCredentialOverride){$blocked='credential-override';continue}
                if($hosts.Count -ne 1 -or $hosts[0].homeDirectory -ne $directory -or $hosts[0].workingDirectory.TrimEnd('\') -ne (Join-Path $directory 'profiles/desktop').TrimEnd('\')){$blocked='host-mismatch';continue}
            }
            $desktopMatches+=@{directory=$directory;executable=$exe;version=$version;source=$main.source}
        }
        if($mains.Count -eq 0 -and $workers.Count -gt 0){$blocked='orphan-host'}
        @{supported=$true;unreadable=0;engines=$raw.Count;matches=@($desktopMatches);blocked=$blocked}|ConvertTo-Json -Depth 5 -Compress
    }

    'claude' {
        [int[]]$nodeCandidates=@(Get-CimInstance Win32_Process -Filter "Name='node.exe'" | Where-Object {$_.CommandLine -match '@anthropic-ai[\\/]claude-code[\\/].*cli\.js'} | ForEach-Object {$_.ProcessId})
        [SoloCodexLocation]::ScanClaude($false,0,$nodeCandidates) | ConvertTo-Json -Depth 4 -Compress
    }
    'claude-desktop' { [SoloCodexLocation]::ScanClaude($true,0) | ConvertTo-Json -Depth 4 -Compress }
    default { [SoloCodexLocation]::Scan(0) | ConvertTo-Json -Depth 4 -Compress }
}
