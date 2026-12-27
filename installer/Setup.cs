using System;
using System.IO;
using System.Linq;
using System.Drawing;
using System.Diagnostics;
using System.Reflection;
using System.Security.Cryptography;
using System.Threading.Tasks;
using System.Windows.Forms;

[assembly: AssemblyTitle("tranScripX Setup")]
[assembly: AssemblyVersion("0.2.1.0")]

sealed class Setup : Form {
    const string Sherpa = "sherpa-onnx-v2.0.4-win-x64-shared-MT-Release-lib";
    const string Seg = "sherpa-onnx-pyannote-segmentation-3-0";
    const string Embed = "nemo_en_titanet_small.onnx";
    const string Whisper = "ggml-large-v3-turbo-q5_0.bin";
    const string Ffmpeg = "ffmpeg-9.1-essentials_build";
    const string Github = "https://github.com/k2-fsa/sherpa-onnx/releases/download/";
    const string Studio = "transcripx-studio.exe";
    static readonly string SystemDir = Environment.SystemDirectory;
    static readonly string Target = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Programs", "tranScripX Whisper");
    static readonly string Shortcut = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "tranScripX Whisper.lnk");
    Label title, detail, status;
    Button next;
    ProgressBar bar;
    bool working, done;

    Label Line(string text, int y, int height, float size, bool bold) {
        var l = new Label { Text = text, Left=32, Top=y, Width=512, Height=height,
            Font=new Font("Segoe UI",size,bold ? FontStyle.Bold : FontStyle.Regular),
            ForeColor=bold ? Color.Black : Color.FromArgb(68,68,72) };
        Controls.Add(l);
        return l;
    }

    Setup() {
        Text="tranScripX Setup";
        Icon=Icon.ExtractAssociatedIcon(Application.ExecutablePath);
        ClientSize=new Size(576,372);
        FormBorderStyle=FormBorderStyle.FixedDialog;
        StartPosition=FormStartPosition.CenterScreen;
        MaximizeBox=false;
        BackColor=Color.WhiteSmoke;
        Line("tranScripX     /     WINDOWS     0.2.1",28,30,10,true);
        title=Line("Install tranScripX",74,56,24,true);
        detail=Line("Set up local transcription and speaker labels for this Windows account. Setup downloads about 750 MB from GitHub and Hugging Face. Allow 2 GB of free space.",139,85,12,false);
        status=Line("Whisper edition   ·   No administrator rights needed",233,44,10,false);
        bar=new ProgressBar { Left=32,Top=280,Width=510,Height=5,Maximum=100 };
        next=new Button { Left=374,Top=302,Width=168,Height=45,Text="Install",BackColor=Color.FromArgb(25,25,26),
            ForeColor=Color.White,FlatStyle=FlatStyle.Flat,Font=new Font("Segoe UI",11,FontStyle.Bold) };
        Controls.Add(bar);
        Controls.Add(next);
        FormClosing+=(s,e)=>{if(working)e.Cancel=true;};
        next.Click+=async(s,e)=>{
            if(done){ Process.Start(Path.Combine(Target,Studio)); Close(); return; }
            working=true;
            BeginSetup();
            try {
                await Task.Run(()=>Install(Target,Progress));
                try { MakeShortcut(Shortcut,Target); Ready(); }
                catch { Ready(); detail.Text="Open transcripx-studio.exe in "+Target; }
            } catch(Exception ex) {
                title.Text="Setup stopped";
                detail.Text=ex.Message;
                status.Text="Close this window or try again.";
                next.Text="Try again";
            } finally { working=false; next.Enabled=true; next.BackColor=Color.FromArgb(25,25,26); }
        };
    }
    void BeginSetup(){
        next.Enabled=false; next.Text="Installing"; next.BackColor=Color.Gainsboro;
        title.Text="Setting up tranScripX";
        detail.Text="Keep this window open. Each download is checked before installation. Your recordings stay on this computer.";
    }
    void Progress(int percent,string message) {
        if(InvokeRequired){Invoke(new Action<int,string>(Progress),percent,message);return;}
        bar.Value=percent; status.Text=message;
    }
    void Ready(){
        done=true; title.Text="Ready to record";
        detail.Text="Open tranScripX and test your microphone. Ask everyone for permission before you record. Launch it again from Start as tranScripX Whisper.";
        Progress(100,"Installed for this Windows account");
        next.Text="Open tranScripX";
    }

    static void MakeShortcut(string file,string target){
        dynamic shell=Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell"));
        dynamic link=shell.CreateShortcut(file);
        link.TargetPath=Path.Combine(target,Studio);
        link.WorkingDirectory=target;
        link.Save();
    }
    static string Quote(string v){return "\""+v+"\"";}
    static void Run(string tool,string args,string cwd,Action tick=null){
        using(var p=Process.Start(new ProcessStartInfo(Path.Combine(SystemDir,tool),args){
            WorkingDirectory=cwd,UseShellExecute=false,CreateNoWindow=true
        })){
            while(!p.WaitForExit(500))if(tick!=null)tick();
            if(p.ExitCode!=0)throw new IOException(tool+" failed ("+p.ExitCode+"). Check your connection and available disk space.");
        }
    }
    static void Download(string url,string file,string expected,Action<int,string> report=null) {
        Run("curl.exe","-q --fail --location --proto =https --silent --show-error --retry 2 --connect-timeout 20 --speed-time 60 --speed-limit 512 --max-time 1800 -o "+Quote(file)+" "+Quote(url),Path.GetDirectoryName(file),()=>{
            if(report==null || !File.Exists(file))return;
            int mb=(int)Math.Min(new FileInfo(file).Length/1000000,574);
            report(40+54*mb/574,"Downloading Whisper   "+mb+" / 574 MB");
        });
        using(var sha=SHA256.Create())
        using(var data=File.OpenRead(file)){
            if(BitConverter.ToString(sha.ComputeHash(data)).Replace("-","")!=expected)
                throw new IOException("File verification failed for "+Path.GetFileName(file)+". No changes were installed.");
        }
    }
    static void WriteResource(string name,string destination){
        using(var src=Assembly.GetExecutingAssembly().GetManifestResourceStream(name))
        using(var dst=File.Create(destination))src.CopyTo(dst);
    }
    static void Install(string target,Action<int,string> report) {
        if(Directory.Exists(target))throw new IOException("Already installed. Open tranScripX Whisper from Start. To reinstall, see the removal steps in the README.");
        foreach(var file in new[]{"tar.exe","curl.exe","msvcp140.dll","vcruntime140.dll","vcruntime140_1.dll"})
            if(!File.Exists(Path.Combine(SystemDir,file)))throw new IOException("Missing "+file+". Check Windows updates and the Microsoft Visual C++ x64 runtime.");
        string edge=@"Microsoft\EdgeWebView\Application";
        if(!new[]{Environment.SpecialFolder.ProgramFilesX86,Environment.SpecialFolder.ProgramFiles,Environment.SpecialFolder.LocalApplicationData}
            .Any(dir=>Directory.Exists(Path.Combine(Environment.GetFolderPath(dir),edge))))
            throw new IOException("Install Microsoft Edge WebView2 Runtime, then retry.");
        if(new DriveInfo(Path.GetPathRoot(target)).AvailableFreeSpace<2000000000L)throw new IOException("Free 2 GB and try again.");
        string temp=target+".install-"+Guid.NewGuid().ToString("N");
        string app=Path.Combine(temp,"app"), res=Path.Combine(app,"resources"), gpu=Path.Combine(res,"cuda");
        string models=Path.Combine(res,"models"), diar=Path.Combine(models,"diarization"), whisper=Path.Combine(models,"whisper");
        Directory.CreateDirectory(temp);
        try{
            report(3,"Installing desktop and transcription engine");
            Directory.CreateDirectory(diar);Directory.CreateDirectory(whisper);
            WriteResource(Studio,Path.Combine(app,Studio));
            WriteResource("engine",Path.Combine(res,"transcripx-engine.exe"));
            WriteResource("LICENSE",Path.Combine(app,"LICENSE.txt"));
            WriteResource("NOTICES",Path.Combine(app,"Third-party notices.txt"));
            File.WriteAllText(Path.Combine(res,"whisper-only"),"0.2.1");
            report(8,"Downloading the speaker engine");
            Download(Github+"v2.0.4/"+Sherpa+".tar.bz2",Path.Combine(temp,"engine.tar.bz2"),"895A0160132486804490370626028FC97EAC9C2FA3FCF6284B838EBBE4D15050");
            Run("tar.exe","-xf engine.tar.bz2 "+Sherpa+"/lib",temp);
            foreach(string name in new[]{"onnxruntime.dll","onnxruntime_providers_shared.dll","sherpa-onnx-c-api.dll","sherpa-onnx-cxx-api.dll"})
                File.Copy(Path.Combine(temp,Sherpa,"lib",name),Path.Combine(res,name));
            report(13,"Downloading speaker models");
            Download(Github+"speaker-segmentation-models/"+Seg+".tar.bz2",Path.Combine(temp,"seg.tar.bz2"),"24615EE884C897D9D2BA09BB4D30DA6BB1B15E685065962DB5B02E76E4996488");
            Run("tar.exe","-xf seg.tar.bz2 "+Seg+"/model.onnx "+Seg+"/LICENSE",temp);
            Directory.Move(Path.Combine(temp,Seg),Path.Combine(diar,Seg));
            Download(Github+"speaker-recongition-models/"+Embed,Path.Combine(diar,Embed),"AD4A1802485D8B34C722D2A9D04249662F2ECE5D28A7A039063CA22F515A789E");
            report(21,"Downloading FFmpeg for recording and playback");
            Download("https://github.com/GyanD/codexffmpeg/releases/download/9.1/"+Ffmpeg+".zip",Path.Combine(temp,"ffmpeg.zip"),"B9BBBB3ACECE000CBEEC994F856649354E52C773807841E78908374B24D658FD");
            Run("tar.exe","-xf ffmpeg.zip "+Ffmpeg+"/bin/ffmpeg.exe "+Ffmpeg+"/LICENSE",temp);
            File.Move(Path.Combine(temp,Ffmpeg,"bin","ffmpeg.exe"),Path.Combine(res,"ffmpeg.exe"));
            File.Move(Path.Combine(temp,Ffmpeg,"LICENSE"),Path.Combine(res,"FFmpeg-LICENSE.txt"));
            report(40,"Downloading Whisper (574 MB). This is the largest file.");
            Download("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/"+Whisper,Path.Combine(whisper,Whisper),"394221709CD5AD1F40C46E6031CA61BCE88931E6E088C188294C6D5A55FFA7E2",report);
            report(95,"Checking for NVIDIA CUDA support");
            string cuda=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),@"NVIDIA GPU Computing Toolkit\CUDA\v13.4\bin\x64");
            var libraries=new[]{"cudart64_13.dll","cublas64_13.dll","cublasLt64_13.dll"};
            if(File.Exists(Path.Combine(SystemDir,"nvcuda.dll")) && libraries.All(d=>File.Exists(Path.Combine(cuda,d)))){
                Directory.CreateDirectory(gpu);
                WriteResource("worker",Path.Combine(gpu,"transcripx.exe"));
                foreach(var dll in Directory.GetFiles(res,"*.dll"))
                    File.Copy(dll,Path.Combine(gpu,Path.GetFileName(dll)));
                foreach(var dll in libraries)File.Copy(Path.Combine(cuda,dll),Path.Combine(gpu,dll));
            }
            Directory.Move(app,target);
        } finally {
            try { Directory.Delete(temp,true); } catch(IOException) { } catch(UnauthorizedAccessException) { }
        }
    }
    void Snapshot(string path){
        ShowInTaskbar=false; Opacity=0; Show(); PerformLayout(); Update();
        System.Threading.Thread.Sleep(350);
        Update();
        using(var bmp=new Bitmap(Width,Height)){
            DrawToBitmap(bmp,new Rectangle(0,0,Width,Height));
            bmp.Save(path,System.Drawing.Imaging.ImageFormat.Png);
        }
        Hide();
    }
    [STAThread]
    static int Main(string[] args){
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        using(var f=new Setup()){
            if(args.Length==2 && args[0]=="--test-install"){
                string target=Path.GetFullPath(args[1]);
                try{
                    if(Directory.Exists(target))throw new IOException("Test target already exists");
                    var shots=Path.GetDirectoryName(Assembly.GetExecutingAssembly().Location);
                    f.Snapshot(Path.Combine(shots,"setup.png"));
                    f.BeginSetup();
                    Install(target,(n,s)=>{
                        Console.WriteLine(n+"% "+s);
                        f.Progress(n,s);
                        if(n==40 && s.Contains("largest"))f.Snapshot(Path.Combine(shots,"progress.png"));
                    });
                    MakeShortcut(Path.Combine(target,"test.lnk"),target);
                    f.next.Enabled=true;f.next.BackColor=Color.FromArgb(25,25,26);
                    f.Ready();f.Snapshot(Path.Combine(shots,"ready.png"));
                    return 0;
                }catch(Exception e){Console.Error.WriteLine(e);return 1;}
            }
            Application.Run(f);
            return 0;
        }
    }
}
