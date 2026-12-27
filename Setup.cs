using System;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Windows.Forms;
using System.Drawing;
using System.ComponentModel;

[assembly: AssemblyTitle("NitroSense")]
[assembly: AssemblyProduct("NitroSense")]

class Setup {
    static bool Portuguese;

    static string Text(string en, string pt) {
        return Portuguese ? pt : en;
    }

    static string failure;
    static bool unmatchedTasks;
    static bool installed;
    static int Wizard() {
        Application.EnableVisualStyles();
        var npm=Path.Combine(Environment.GetEnvironmentVariable("APPDATA"),"npm");
        installed=File.Exists(Path.Combine(npm,"nitrosense-cli.install.json")) && File.Exists(Path.Combine(npm,"nitrosense.exe"));
        var pref=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"NitroSense-CLI","preferences","language.txt");
        var form=new Form {Text="NitroSense",ClientSize=new Size(536,360),FormBorderStyle=FormBorderStyle.FixedDialog,
            StartPosition=FormStartPosition.CenterScreen, MaximizeBox=false, MinimizeBox=false,
            Font=new Font("Segoe UI",10),Icon=Icon.ExtractAssociatedIcon(Application.ExecutablePath)};
        var icon=new PictureBox {Left=23,Top=28,Width=68,Height=68,SizeMode=PictureBoxSizeMode.Zoom,
            Image=new Icon(form.Icon,64,64).ToBitmap()};
        var heading=new Label {Left=110,Top=25,Width=405,Height=65,Font=new Font("Segoe UI",14,FontStyle.Bold)};
        var description=new Label {Left=112,Top=97,Width=398,Height=67};
        var language=new ComboBox{Left=112,Top=170,Width=260,DropDownStyle=ComboBoxStyle.DropDownList};
        language.Items.AddRange(new object[]{"English","Português (Brasil)"});
        language.SelectedIndex=File.Exists(pref)&&File.ReadAllText(pref).Trim()=="pt-BR"?1:0;
        var desktop=new CheckBox{Left=112,Top=163,Width=398,Height=42,Checked=true};
        var login=new CheckBox{Left=112,Top=207,Width=398,Height=54,Checked=true};
        var update=new RadioButton{Left=112,Top=162,Width=390,Height=32,Checked=true};
        var remove=new RadioButton{Left=112,Top=199,Width=390,Height=32};
        var bar=new ProgressBar{Left=112,Top=178,Width=383,Style=ProgressBarStyle.Marquee};
        var footer=new Panel{Dock=DockStyle.Bottom,Height=64,BackColor=SystemColors.ControlLight};
        var back=new Button{Left=182,Top=15,Width=105,Height=33};
        var next=new Button{Left=294,Top=15,Width=108,Height=33};
        var cancel=new Button{Left=409,Top=15,Width=105,Height=33,DialogResult=DialogResult.Cancel};
        footer.Controls.AddRange(new Control[]{back,next,cancel});
        form.Controls.AddRange(new Control[]{icon,heading,description,language,desktop,login,update,remove,bar,footer});
        form.AcceptButton=next; form.CancelButton=cancel;
        int page=0, result=0;
        Action draw=delegate {
            Portuguese=language.SelectedIndex==1;
            form.Text=Text("NitroSense Setup","Instalação do NitroSense");
            heading.Text=page==0?Text("Welcome to the NitroSense Setup Wizard","Bem-vindo ao assistente de instalação do NitroSense"):
                page==1?Text("Installation options","Opções de instalação"):
                page==2?Text("Please wait","Aguarde"):
                result!=0?Text("Setup failed","Falha na instalação"):Text("Setup complete","Concluído");
            description.Text=page==0?Text("Choose the language for setup, the graphical interface and the terminal dashboard.","Escolha o idioma do instalador, da interface gráfica e do painel no terminal."):
                page==1?(installed?Text("NitroSense is installed. Reinstall to change the language.","O NitroSense já está instalado. Reinstale para alterar o idioma."):
                Text("Install NitroSense for this Windows account.","Instalar o NitroSense para esta conta do Windows.")):
                page==2?Text("Applying changes…","Aplicando alterações…"):
                result!=0?Text("Changes could not be completed.","Não foi possível concluir as alterações."):
                remove.Checked && unmatchedTasks?Text("NitroSense was removed. Preferences and unmatched Acer task records were kept.","NitroSense removido. Preferências e registros de tarefas da Acer sem correspondência foram preservados."):
                remove.Checked?Text("NitroSense was removed. Preferences were kept.","NitroSense removido. Preferências mantidas."):
                Text("NitroSense is ready to use.","O NitroSense está pronto para uso.");
            language.Visible=page==0;
            desktop.Visible=login.Visible=page==1&&!installed;
            update.Visible=remove.Visible=page==1&&installed;
            desktop.Text=Text("Create a desktop shortcut for the GUI","Criar atalho para a interface gráfica na área de trabalho");
            login.Text=Text("Restore preferences at sign-in (may require administrator approval)","Restaurar preferências ao entrar no Windows (pode exigir aprovação de administrador)");
            update.Text=Text("Update or reinstall","Atualizar ou reinstalar");
            remove.Text=Text("Uninstall","Desinstalar");
            bar.Visible=page==2;
            back.Visible=page==1;back.Text=Text("Back","Voltar");
            cancel.Visible=page<2;cancel.Text=Text("Cancel","Cancelar");
            next.Enabled=page!=2;
            next.Text=page==0?Text("Next","Avançar"):page==3?Text("Finish","Concluir"):remove.Checked?remove.Text:Text("Install","Instalar");
        };
        language.SelectedIndexChanged+=delegate{draw();};
        remove.CheckedChanged+=delegate{draw();};
        back.Click+=delegate{page=0;draw();};
        form.FormClosing+=delegate(object sender,FormClosingEventArgs e){e.Cancel=page==2;};
        next.Click+=delegate{
            if(page==3){form.Close();return;}
            if(page==0){page=1;draw();return;}
            if(page!=1)return;
            if(remove.Checked && MessageBox.Show(form,Text("Remove NitroSense and restore matching Acer tasks disabled by NitroSense? Preferences will be kept.","Remover o NitroSense e restaurar as tarefas da Acer que ele desativou e ainda correspondem aos registros? As preferências serão mantidas."),form.Text,MessageBoxButtons.YesNo,MessageBoxIcon.Question,MessageBoxDefaultButton.Button2)!=DialogResult.Yes)return;
            string options=installed?(remove.Checked?" -Remove":" -KeepStartup"):
                (desktop.Checked?" -DesktopShortcut":"")+(login.Checked?"":" -KeepStartup");
            page=2;draw();
            var job=new BackgroundWorker();
            job.DoWork+=delegate(object sender,DoWorkEventArgs e){e.Result=Execute(options,false);};
            job.RunWorkerCompleted+=delegate(object sender,RunWorkerCompletedEventArgs e){
                result=e.Error==null?(int)e.Result:1;
                page=3;draw();next.Focus();
                if(result!=0)MessageBox.Show(form,e.Error!=null?e.Error.Message:failure,form.Text,MessageBoxButtons.OK,MessageBoxIcon.Error);
            };
            job.RunWorkerAsync();
        };
        draw();form.ShowDialog();return result;
    }

    static int Run(string dir, string options, bool verify) {
        var ps = Path.Combine(Environment.SystemDirectory, @"WindowsPowerShell\v1.0\powershell.exe");
        var script = Path.Combine(dir, "install.ps1");
        var info = new ProcessStartInfo(ps, "-NoProfile -NonInteractive -ExecutionPolicy Bypass -File \"" +
            script + "\" -Packaged" + Text("", " -Portuguese") + options);
        info.UseShellExecute = false;
        info.CreateNoWindow=true;
        info.RedirectStandardError=true;
        // A PowerShell 7 parent may export modules incompatible with Windows
        // PowerShell 5.1. Setup uses only the modules shipped beside powershell.exe.
        info.EnvironmentVariables["PSModulePath"] = Path.Combine(Path.GetDirectoryName(ps), "Modules");
        if (verify) {
            info.Arguments += " -DesktopDirectory \"" + dir + "\"";
            info.EnvironmentVariables["APPDATA"] = dir;
            info.EnvironmentVariables["LOCALAPPDATA"] = dir;
            info.EnvironmentVariables["PATH"] = Path.Combine(dir, "npm") + ";" + Environment.GetEnvironmentVariable("PATH");
        }
        using (var process = Process.Start(info)) {
            failure=process.StandardError.ReadToEnd();
            process.WaitForExit();
            return process.ExitCode;
        }
    }

    [STAThread]
    static int Main(string[] args) {
        if(args.Length==1&&args[0]=="--verify")return Execute(" -KeepStartup -DesktopShortcut",true);
        return Wizard();
    }
    static int Execute(string options,bool verify){
        var dir=Path.Combine(Path.GetTempPath(),Guid.NewGuid().ToString());
        try{
            Directory.CreateDirectory(dir);
            foreach (var name in new[] { "nitrosense.exe", "nitrosense-login.exe", "gui.zip", "install.ps1" }) {
                using (var input = Assembly.GetExecutingAssembly().GetManifestResourceStream(name))
                using (var output = File.Open(Path.Combine(dir, name), FileMode.CreateNew))
                    input.CopyTo(output);
            }
            int result = Run(dir, options, verify);
            if (!verify && result == 0 && options == " -Remove") {
                var tasks = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "NitroSense-CLI", "startup");
                unmatchedTasks = Directory.Exists(tasks) && Directory.GetFiles(tasks, "*.disabled").Length > 0;
            }
            if (!verify || result != 0) return result;

            // Exercise upgrade and removal inside the same temporary profile.
            var exe = Path.Combine(dir, "npm", "nitrosense.exe");
            var launcher = Path.Combine(dir, "npm", "nitrosense-login.exe");
            var marker = Path.Combine(dir, "npm", "nitrosense-cli.install.json");
            var link = Path.Combine(dir, "NitroSense.lnk");
            var gui = Path.Combine(dir, "npm", "NitroSense-GUI", "bin", "nitrosense-gui.exe");
            if(File.ReadAllText(Path.Combine(dir,"NitroSense-CLI","preferences","language.txt")).Trim()!="en")return 1;
            Portuguese = true;
            if (Run(dir, " -KeepStartup", true) != 0 ||
                File.ReadAllText(Path.Combine(dir, "NitroSense-CLI", "preferences", "language.txt")).Trim() != "pt-BR" ||
                !File.Exists(gui) || !File.Exists(exe) || !File.Exists(launcher) || !File.Exists(marker) || !File.Exists(link)) return 1;
            // Simulate the official Acer application having already removed its task.
            var records = Directory.CreateDirectory(Path.Combine(dir, "NitroSense-CLI", "startup"));
            var stale = Path.Combine(records.FullName, new string('0', 64) + ".disabled");
            File.WriteAllText(stale, "NitroSense CLI");
            if (Run(dir, " -Remove", true) != 0 || !File.Exists(stale) ||
                File.ReadAllText(Path.Combine(dir, "NitroSense-CLI", "preferences", "language.txt")).Trim() != "pt-BR" ||
                File.Exists(gui) || File.Exists(exe) || File.Exists(launcher) || File.Exists(marker) || File.Exists(link)) return 1;
            return 0;
        } catch (Exception e) {
            failure=e.Message;
            return 1;
        } finally {
            if (Directory.Exists(dir)) Directory.Delete(dir, true);

        }
    }
}
