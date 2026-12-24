using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows.Forms;

internal sealed class TileOptions {
    public int Zoom=100, Opacity=96, Minutes=25, Style;
    public bool Pin, Twelve, Enabled, Seconds, Locked, Monday=true;
    public string Note="";
    public Color Accent=Color.FromArgb(108,232,208);
    public Point Location;
    public TileOptions Copy(){return (TileOptions)MemberwiseClone();}

    static int Number(string text,int min,int max,int fallback) {
        int v;
        return int.TryParse(text,out v) && v>=min && v<=max?v:fallback;
    }
    // Keep the first ten fields compatible with the original widget files.
    public void Load(string path){
        if(!File.Exists(path))return;
        var a=File.ReadAllLines(path);
        if(a.Length<10)return;
        Location=new Point(Number(a[0],-100000,100000,Location.X),Number(a[1],-100000,100000,Location.Y));
        Zoom=Number(a[2],65,180,Zoom);Opacity=Number(a[3],30,100,Opacity);
        Accent=Color.FromArgb(255,Color.FromArgb(Number(a[4],int.MinValue,int.MaxValue,Accent.ToArgb())));
        Pin=a[5]=="1";Twelve=a[6]=="1";Minutes=Number(a[7],1,180,Minutes);
        Enabled=a[8]=="1";Note=a[9];
        if(a.Length>=14){
            Style=Number(a[10],0,2,0);Seconds=a[11]=="1";Locked=a[12]=="1";Monday=a[13]=="1";
        }
    }
    public void Save(string path){
        File.WriteAllLines(path,new[]{Location.X.ToString(),Location.Y.ToString(),Zoom.ToString(),
            Opacity.ToString(),Accent.ToArgb().ToString(),Pin?"1":"0",Twelve?"1":"0",Minutes.ToString(),
            Enabled?"1":"0",Note,Style.ToString(),Seconds?"1":"0",Locked?"1":"0",Monday?"1":"0"});
    }
}

internal sealed class TileState {
    [DllImport("kernel32.dll")] static extern bool GetSystemTimes(out long idle,out long kernel,out long user);
    [DllImport("kernel32.dll")] static extern bool GlobalMemoryStatusEx(ref Memory m);
    [StructLayout(LayoutKind.Sequential)] struct Memory {
        public uint size,percent;
        public ulong total,free,page,pageFree,virt,virtFree,extra;
    }
    public readonly int Kind;
    public readonly int[] History=new int[30], Values={-1,-1,-1};
    long idle,total;
    public int Count, MonthShift, Minutes=25;
    readonly Stopwatch watch=new Stopwatch();
    public TileState(int kind){Kind=kind;ElapsedSeconds=()=> (int)watch.Elapsed.TotalSeconds;}
    internal Func<int> ElapsedSeconds;
    public int Remaining {get{return Math.Max(0,Minutes*60-ElapsedSeconds());}}
    public bool Running {get{return watch.IsRunning;}}
    public void Toggle(){
        if(watch.IsRunning && Remaining>0)watch.Stop();
        else {if(Remaining==0)watch.Reset();watch.Start();}
    }
    public void Reset(){watch.Reset();}
    public void Sample(){
        long i,k,u;
        if(GetSystemTimes(out i,out k,out u)){
            long sum=k+u;
            if(total>0 && sum>total){
                Values[0]=(int)Math.Max(0,Math.Min(100,100-100*(i-idle)/(sum-total)));
                if(Count==History.Length)Array.Copy(History,1,History,0,Count-1);
                else Count++;
                History[Count-1]=Values[0];
            }
            total=sum;idle=i;
        }
        var m=new Memory{size=(uint)Marshal.SizeOf(typeof(Memory))};
        if(GlobalMemoryStatusEx(ref m))Values[1]=(int)m.percent;
        var ps=SystemInformation.PowerStatus;
        Values[2]=ps.BatteryLifePercent>1 || ps.BatteryLifePercent<0 ||
            (ps.BatteryChargeStatus&BatteryChargeStatus.NoSystemBattery)!=0?-1:(int)Math.Round(100*ps.BatteryLifePercent);
    }
}

// WinForms Opacity dims text and background together. A layered window also
// supports antialiased shapes and completely transparent space between glyphs.
internal static class Layered {
    [StructLayout(LayoutKind.Sequential,Pack=1)]
    struct Blend { public byte Operation,Flags,Opacity,Format; }
    [DllImport("user32.dll",SetLastError=true)]
    static extern bool UpdateLayeredWindow(IntPtr hwnd,IntPtr dst,ref Point pos,ref Size size,
        IntPtr src,ref Point origin,uint key,ref Blend blend,uint flags);
    [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr dc);
    [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr dc,IntPtr obj);
    [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr obj);
    [DllImport("gdi32.dll")] static extern bool DeleteDC(IntPtr dc);
    public static void Draw(Form form,Bitmap bitmap,int percent){
        var dc=CreateCompatibleDC(IntPtr.Zero);
        IntPtr image=IntPtr.Zero,old=IntPtr.Zero;
        try{
            image=bitmap.GetHbitmap(Color.FromArgb(0));
            old=SelectObject(dc,image);
            Point p=form.Location,origin=Point.Empty;Size size=bitmap.Size;
            var b=new Blend{Opacity=(byte)(percent*255/100),Format=1};
            if(!UpdateLayeredWindow(form.Handle,IntPtr.Zero,ref p,ref size,dc,ref origin,0,ref b,2))
                throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
        }finally{
            if(old!=IntPtr.Zero)SelectObject(dc,old);
            if(image!=IntPtr.Zero)DeleteObject(image);
            DeleteDC(dc);
        }
    }
}

internal sealed class DeskTile:Form {
    public static readonly string[] Names={"Clock","System","Focus","Calendar"};
    readonly TileState state;
    readonly string file;
    TileOptions options=new TileOptions();
    readonly Timer timer=new Timer();
    bool dragging,moved;
    Point origin,mouse;
    DateTime paintTime;
    int lastRemaining;
    public bool ActiveTile {get{return options.Enabled;}}
    protected override bool ShowWithoutActivation {get{return true;}}
    protected override CreateParams CreateParams {
        get {var cp=base.CreateParams;cp.ExStyle|=0x80000|0x80;return cp;}
    }
    public DeskTile(int id){
        state=new TileState(id);
        Text="Lumen "+Names[id];ShowInTaskbar=false;
        FormBorderStyle=FormBorderStyle.None;StartPosition=FormStartPosition.Manual;
        file=Path.Combine(Application.StartupPath,"widget-"+id+".txt");
        options.Location=DefaultPosition(id);
        if(id==2){options.Note="Deep work";options.Accent=Color.FromArgb(255,176,112);}
        if(id==1)options.Accent=Color.FromArgb(142,180,255);
        if(id==3)options.Accent=Color.FromArgb(209,166,255);
        try{options.Load(file);}catch(IOException e){Debug.WriteLine(e.Message);}
        catch(UnauthorizedAccessException e){Debug.WriteLine(e.Message);}
        var menu=new ContextMenuStrip();
        if(id==2){
            menu.Items.Add("Start / Pause",null,(s,e)=>{state.Toggle();Draw();});
            menu.Items.Add("Reset",null,(s,e)=>{state.Reset();Draw();});
        }
        if(id==3)menu.Items.Add("Today",null,(s,e)=>{state.MonthShift=0;Draw();});
        menu.Items.Add("Customize",null,(s,e)=>Edit());
        var locked=new ToolStripMenuItem("Lock position"){CheckOnClick=true};
        menu.Opening+=(s,e)=>locked.Checked=options.Locked;
        locked.Click+=(s,e)=>{options.Locked=locked.Checked;Save();};
        menu.Items.Add(locked);
        menu.Items.Add("Hide",null,(s,e)=>{options.Enabled=false;Apply();Save();});
        ContextMenuStrip=menu;
        timer.Interval=id==1?2000:1000;
        timer.Tick+=(s,e)=>Tick();
        MouseDown+=(s,e)=>{
            if(e.Button!=MouseButtons.Left)return;
            dragging=true;moved=false;Capture=true;origin=Location;mouse=Cursor.Position;
        };
        MouseMove+=(s,e)=>{
            if(!dragging || options.Locked)return;
            int x=Cursor.Position.X-mouse.X,y=Cursor.Position.Y-mouse.Y;
            if(!moved && Math.Abs(x)+Math.Abs(y)<4)return;
            moved=true;Location=new Point(origin.X+x,origin.Y+y);
        };
        MouseUp+=(s,e)=>{
            if(!dragging)return;
            dragging=false;Capture=false;
            if(moved){Fit();Save();return;}
            int x=e.X*100/options.Zoom,y=e.Y*100/options.Zoom;
            if(id==2 && y>=108 && y<158 && x>=14 && x<=191){
                if(x<115)state.Toggle();else state.Reset();
                Draw();
            }
            if(id==3 && y<48){
                state.MonthShift=x<237?0:Math.Max(-600,Math.Min(600,state.MonthShift+(x<286?-1:1)));
                Draw();
            }
        };
        FormClosing+=(s,e)=>{
            if(e.CloseReason==CloseReason.UserClosing){e.Cancel=true;options.Enabled=false;Apply();Save();}
        };
        Apply();
    }
    protected override void Dispose(bool disposing){
        if(disposing){timer.Dispose();if(ContextMenuStrip!=null)ContextMenuStrip.Dispose();}
        base.Dispose(disposing);
    }
    static Point DefaultPosition(int kind){
        var r=Screen.PrimaryScreen.WorkingArea;
        return new Point(r.Right-362-(kind==3?356:0),r.Top+22+(kind==3?0:kind*184));
    }
    void Fit(){
        var r=Screen.FromRectangle(Bounds).WorkingArea;
        Left=Math.Max(r.Left,Math.Min(Left,r.Right-Width));
        Top=Math.Max(r.Top,Math.Min(Top,r.Bottom-Height));
    }
    void Apply(){
        timer.Stop();
        if(options.Minutes!=state.Minutes){state.Minutes=options.Minutes;state.Reset();}
        if(!options.Enabled){Hide();return;}
        TopMost=options.Pin;
        Size=new Size(WidgetArt.Width*options.Zoom/100,WidgetArt.Height(state.Kind)*options.Zoom/100);
        Location=options.Location;Fit();
        if(state.Kind==1)state.Sample();
        Show();Draw();BringToFront();
        if(options.Enabled)timer.Start();
    }
    void Tick(){
        var now=DateTime.Now;
        if(state.Kind==0 && !options.Seconds && paintTime.Date==now.Date && paintTime.Hour==now.Hour && paintTime.Minute==now.Minute)return;
        if(state.Kind==3 && paintTime.Date==now.Date)return;
        if(state.Kind==2 && state.Remaining==lastRemaining)return;
        if(state.Kind==1)state.Sample();
        Draw();
    }
    void Draw(){
        if(!Visible)return;
        paintTime=DateTime.Now;lastRemaining=state.Remaining;
        try{
            using(var bmp=WidgetArt.Render(options,state,options.Zoom,paintTime))
                Layered.Draw(this,bmp,options.Opacity);
        }catch(System.ComponentModel.Win32Exception ex){
            timer.Stop();Hide();options.Enabled=false;
            MessageBox.Show(ex.Message,"Cannot display "+Text);
        }
    }
    void Save(){
        options.Location=Location;
        try{options.Save(file);}
        catch(IOException e){MessageBox.Show(e.Message,"Widget settings");}
        catch(UnauthorizedAccessException e){MessageBox.Show(e.Message,"Widget settings");}
    }
    public void Edit(){
        using(var editor=new TileEditor(options.Copy(),state)){
            if(editor.ShowDialog()!=DialogResult.OK)return;
            options=editor.Draft;
            if(editor.ResetPosition)options.Location=DefaultPosition(state.Kind);
            Apply();
            if(!options.Enabled)Location=options.Location;
            Save();
        }
    }
}
