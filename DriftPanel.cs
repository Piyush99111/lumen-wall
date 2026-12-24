using System;
using System.Drawing;
using System.Windows.Forms;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.IO;

class Gallery:Form {
 [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr mode);
 [DllImport("user32.dll")] static extern bool PostThreadMessage(uint id,uint m,IntPtr a,IntPtr b);
 static string root=Application.StartupPath, folder=Path.Combine(root,"Wallpapers");
 Process live,preview;
 string applied="", liveError="",previewError="";
 string[] quality={"Eco","Balanced","Original"};
 ListBox list=new ListBox();
 ComboBox mode=new ComboBox();
 Panel screen=new Panel();
 Label title,info,status;
 Button pause,apply,stop;
 Timer debounce=new Timer{Interval=260};
 bool busy,paused;
 string Selected {get{return list.SelectedItem as string;}}
 bool Video {get{return Selected!=null&&Selected.EndsWith(".mp4",StringComparison.OrdinalIgnoreCase);}}
 static bool Running(Process p){return p!=null&&!p.HasExited;}
 static string NameOf(string path){return Path.GetFileNameWithoutExtension(path).Replace('-',' ');}
 string Variant(int i){
  if(i==2||!Video)return Selected;
  string path=Path.Combine(folder,quality[i],Path.GetFileName(Selected));
  return File.Exists(path)&&File.GetLastWriteTimeUtc(path)>=File.GetLastWriteTimeUtc(Selected)?path:Selected;
 }
 static void End(ref Process slot){
  Process p=slot;slot=null;if(p==null)return;
  try{
   if(!p.HasExited){
    if(p.Threads.Count>0)PostThreadMessage((uint)p.Threads[0].Id,18,IntPtr.Zero,IntPtr.Zero);
    if(!p.WaitForExit(500))p.Kill();
   }
  }catch(InvalidOperationException){}finally{p.Dispose();}
 }
 void Launch(bool sample){
  if(Selected==null)return;
  if(sample){End(ref preview);previewError="";}else{End(ref live);liveError="";}
  int i=mode.SelectedIndex;
  string path=Variant(i);
  string args=(Video?"--video ":"--shader ")+(char)34+path+(char)34;
  if(!Video)args+=" "+new[]{"--scale 0.5 --fps 15","--scale 0.75 --fps 24","--scale 1 --fps 30"}[i];
  try{
   var start=new ProcessStartInfo(Path.Combine(root,"lumen-wall.exe"),args);
   start.CreateNoWindow=true;start.UseShellExecute=false;start.RedirectStandardError=true;
   if(sample)start.EnvironmentVariables["LUMEN_PREVIEW"]=screen.Handle.ToInt64().ToString();
   if(Video&&i!=2&&path==Selected)start.EnvironmentVariables["LUMEN_VIDEO_FPS"]=i==0?"15":"24";
   var p=Process.Start(start);
   if(sample)preview=p;else{live=p;applied=NameOf(Selected)+"  /  "+quality[i];}
   p.ErrorDataReceived+=(s,e)=>{
    if(e.Data==null||!e.Data.StartsWith("Error"))return;
    if(preview==p)previewError=e.Data;
    if(live==p)liveError=e.Data;
   };
   p.BeginErrorReadLine();
  }catch(Exception e){if(sample)previewError=e.Message;else liveError=e.Message;}
  UpdateStatus();
 }
 void UpdateStatus(){
  stop.Enabled=Running(live);
  status.Text=Running(live)?"Desktop   /   "+applied:liveError!=""?liveError:"Desktop   /   No wallpaper applied";
  pause.Text=paused?"Play preview":"Pause preview";
  info.Text=paused?"Preview paused":Running(preview)?"Live preview    /    Select Apply to change your desktop":previewError!=""?previewError:debounce.Enabled?"Loading preview...":"Preview unavailable. Try another setting.";
 }
 void Queue(){
  if(busy||Selected==null)return;
  debounce.Stop();
  if(WindowState!=FormWindowState.Minimized&&!paused)debounce.Start();
  UpdateStatus();
 }
 void SelectItem(){
  if(busy||Selected==null)return;
  busy=true;
  title.Text=NameOf(Selected);
  int i=mode.SelectedIndex;
  mode.Items.Clear();
  if(Video)mode.Items.AddRange(new[]{"Eco   /   "+(Variant(0)==Selected?"15 fps presentation cap":"540p at 15 fps"),"Balanced   /   "+(Variant(1)==Selected?"24 fps presentation cap":"720p at 24 fps"),"Original   /   Source resolution and frame rate"});
  else mode.Items.AddRange(new[]{"Eco   /   50% at 15 fps","Balanced   /   75% at 24 fps","Full resolution   /   100% at 30 fps"});
  mode.SelectedIndex=i<0?1:i;busy=false;paused=false;Queue();
 }
 void Scan(){
  busy=true;string prev=Selected;list.Items.Clear();Directory.CreateDirectory(folder);
  foreach(string dir in new[]{folder,root}){
   string[] files=Directory.GetFiles(dir);Array.Sort(files,StringComparer.OrdinalIgnoreCase);
   foreach(string f in files){
    string ext=Path.GetExtension(f).ToLowerInvariant();
    if(ext==".wgsl"||ext==".mp4")list.Items.Add(f);
   }
  }
  if(prev!=null&&list.Items.Contains(prev))list.SelectedItem=prev;
  else if(list.Items.Count>0)list.SelectedIndex=0;
  apply.Enabled=pause.Enabled=Selected!=null;
  busy=false;
  if(Selected==null){End(ref preview);title.Text="Add an MP4 or WGSL file";return;}
  SelectItem();
 }
 Label Caption(string s,int x,int y,int w,int size,Color color){
  var l=new Label{Text=s,Left=x,Top=y,Width=w,Height=30,AutoEllipsis=true,Font=new Font("Segoe UI",size),ForeColor=color};
  Controls.Add(l);return l;
 }
 Button ActionBtn(string s,int x,int y,int w,EventHandler handler){
  var b=new Button{Text=s,Left=x,Top=y,Width=w,Height=37,BackColor=Color.FromArgb(36,59,78),FlatStyle=FlatStyle.Flat,ForeColor=Color.White};
  b.FlatAppearance.BorderSize=0;b.Click+=handler;Controls.Add(b);return b;
 }
 Gallery(){
  Text="Lumen Wall";Font=new Font("Segoe UI",10);AutoScaleMode=AutoScaleMode.Dpi;
  ClientSize=new Size(846,603);BackColor=Color.FromArgb(15,24,38);
  FormBorderStyle=FormBorderStyle.FixedSingle;MaximizeBox=false;StartPosition=FormStartPosition.CenterScreen;
  Caption("L U M E N    /    W A L L",20,20,300,12,Color.Turquoise);
  title=Caption("",346,16,480,15,Color.White);
  list.SetBounds(20,58,306,350);list.IntegralHeight=false;list.ItemHeight=31;
  list.DrawMode=DrawMode.OwnerDrawFixed;list.BorderStyle=BorderStyle.None;list.BackColor=Color.FromArgb(23,38,55);
  list.DrawItem+=(s,e)=>{
   if(e.Index<0)return;
   var path=(string)list.Items[e.Index];var b=e.Bounds;
   using(var brush=new SolidBrush((e.State&DrawItemState.Selected)!=0?Color.FromArgb(20,93,100):list.BackColor))e.Graphics.FillRectangle(brush,b);
   var flags=TextFormatFlags.VerticalCenter|TextFormatFlags.EndEllipsis|TextFormatFlags.SingleLine;
   TextRenderer.DrawText(e.Graphics,NameOf(path),Font,new Rectangle(8,b.Top,b.Width-90,b.Height),Color.White,flags);
   TextRenderer.DrawText(e.Graphics,path.EndsWith(".mp4",StringComparison.OrdinalIgnoreCase)?"VIDEO":"SHADER",Font,new Rectangle(b.Width-80,b.Top,74,b.Height),Color.Turquoise,flags|TextFormatFlags.Right);
  };
  Controls.Add(list);list.SelectedIndexChanged+=(s,e)=>SelectItem();
  screen.SetBounds(346,58,480,270);screen.BackColor=Color.Black;Controls.Add(screen);
  info=Caption("",346,338,480,9,Color.LightSteelBlue);
  mode.SetBounds(346,377,480,28);mode.DropDownStyle=ComboBoxStyle.DropDownList;mode.SelectedIndexChanged+=(s,e)=>Queue();Controls.Add(mode);
  ActionBtn("Open folder",20,424,148,(s,e)=>Process.Start("explorer.exe",folder));
  ActionBtn("Refresh",178,424,148,(s,e)=>Scan());
  pause=ActionBtn("Pause preview",346,424,150,(s,e)=>{paused=!paused;if(paused){debounce.Stop();End(ref preview);}else Queue();UpdateStatus();});
  apply=ActionBtn("Apply wallpaper",508,424,318,(s,e)=>{debounce.Stop();paused=true;End(ref preview);Launch(false);});
  apply.BackColor=Color.Teal;
  status=Caption("",20,490,630,10,Color.LightSteelBlue);
  stop=ActionBtn("Stop wallpaper",666,483,160,(s,e)=>{End(ref live);liveError="";UpdateStatus();});
  var tiles=new DeskTile[4];
  Caption("W I D G E T S",20,552,140,10,Color.Turquoise);
  var names=new[]{"Clock + date","System monitor","Focus timer","Calendar"};
  for(int n=0;n<tiles.Length;n++){
   int index=n;
   tiles[index]=new DeskTile(index);
   var edit=ActionBtn(names[index],146+index*172,542,164,(s,e)=>tiles[index].Edit());
   EventHandler showState=(s,e)=>edit.BackColor=tiles[index].ActiveTile?
       Color.FromArgb(20,93,100):Color.FromArgb(36,59,78);
   tiles[index].VisibleChanged+=showState;
   showState(null,EventArgs.Empty);
  }
  FormClosed+=(s,e)=>{foreach(var tile in tiles)tile.Dispose();};
  debounce.Tick+=(s,e)=>{debounce.Stop();if(!paused&&WindowState!=FormWindowState.Minimized)Launch(true);};
  AutoScaleDimensions=new SizeF(96,96); PerformAutoScale(); Shown+=(s,e)=>Scan();
  Resize+=(s,e)=>{if(WindowState==FormWindowState.Minimized){debounce.Stop();End(ref preview);}else Queue();};
  FormClosing+=(s,e)=>{debounce.Stop();End(ref preview);End(ref live);};
  var timer=new Timer{Interval=700};timer.Tick+=(s,e)=>UpdateStatus();timer.Start();
 }
 [STAThread]static void Main(){bool first;using(var m=new System.Threading.Mutex(true,"Local\\LumenWallDriftPanel",out first)){if(!first)return;SetProcessDpiAwarenessContext(new IntPtr(-4));Application.EnableVisualStyles();Application.Run(new Gallery());}}
}


