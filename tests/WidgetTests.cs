using System;
using System.IO;
using System.Drawing;
using System.Drawing.Imaging;
using System.Windows.Forms;

static class WidgetTests {
    static void Check(bool ok,string label){
        if(!ok)throw new Exception(label);
    }
    [STAThread] static int Main(){
        try {
            Application.EnableVisualStyles();
            string test=Path.GetTempFileName();
            try{
                File.WriteAllLines(test,new[]{"60","110","95","84","-16711681","1","1","30","1","Sketch"});
                var o=new TileOptions();o.Load(test);
                Check(o.Enabled&&o.Pin&&o.Twelve&&o.Minutes==30&&o.Note=="Sketch","old file");
                o.Style=2;o.Monday=false;o.Locked=true;o.Seconds=true;o.Save(test);
                var loaded=new TileOptions();loaded.Load(test);
                Check(loaded.Locked&&!loaded.Monday&&loaded.Style==2&&loaded.Seconds,"round trip");
            }finally{File.Delete(test);}
            var focus=new TileState(2);
            focus.Toggle();System.Threading.Thread.Sleep(1050);focus.Toggle();
            Check(focus.Remaining<1500&&!focus.Running,"pause");focus.Reset();
            Check(focus.Remaining==1500,"reset");
            var sys=new TileState(1);
            for(int i=0;i<36;i++){sys.Sample();System.Threading.Thread.Sleep(22);}
            Check(sys.Count>0&&sys.Count<=30&&sys.Values[1]>=0,"activity history");
            for(int k=0;k<4;k++){
                var opt=new TileOptions{Seconds=true,Note="A quiet morning"};
                var state=new TileState(k);
                foreach(int style in new[]{0,1,2})foreach(int zoom in new[]{65,100,180}){
                    opt.Style=style;
                    using(var bmp=WidgetArt.Render(opt,state,zoom,new DateTime(2024,2,29,23,58,35))){
                        Check(bmp.Width==340*zoom/100,"scaled width");
                        Check(bmp.GetPixel(0,0).A==0,"transparent corners");
                    }
                }
                using(var d=new TileEditor(opt,state)){
                    d.Show();Application.DoEvents();
                    using(var b=new Bitmap(d.Width,d.Height)){
                        d.DrawToBitmap(b,d.ClientRectangle);
                        if(k==2&&Environment.GetEnvironmentVariable("LUMEN_ART")=="1")
                            b.Save(Path.Combine(Application.StartupPath,"editor.png"),ImageFormat.Png);
                    }
                }
                using(var tile=new DeskTile(k)){
                    var flags=System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic;
                    var prefs=(TileOptions)typeof(DeskTile).GetField("options",flags).GetValue(tile);
                    prefs.Enabled=true;
                    typeof(DeskTile).GetMethod("Apply",flags).Invoke(tile,null);
                    Application.DoEvents();
                    Check(tile.Visible&&tile.ActiveTile,"layered window");
                }
                Console.WriteLine(DeskTile.Names[k]+" passed");
            }
            if(Environment.GetEnvironmentVariable("LUMEN_ART")=="1")MakePreview();
            Console.WriteLine("Widget checks passed");return 0;
        }catch(Exception ex){Console.Error.WriteLine(ex);return 1;}
    }

    // Fixed example data only. No desktop capture or machine readings.
    static void MakePreview(){
        using(var bmp=new Bitmap(1116,500))
        using(var g=Graphics.FromImage(bmp)){
            using(var bg=new System.Drawing.Drawing2D.LinearGradientBrush(new Point(0,0),new Point(1116,500),
                    Color.FromArgb(13,21,33),Color.FromArgb(46,54,72)))g.FillRectangle(bg,0,0,1116,500);
            var now=new DateTime(2026,4,8,10,42,23);
            for(int k=0;k<5;k++){
                var opt=new TileOptions{Note="Early light",Seconds=true};
                var state=new TileState(k%4);
                if(k==1){
                    opt.Accent=Color.FromArgb(133,183,255);
                    state.Values[0]=28;state.Values[1]=42;state.Values[2]=86;
                    state.Count=30;
                    var rnd=new Random(18);
                    for(int i=0;i<30;i++)state.History[i]=rnd.Next(9,74);
                    state.History[29]=28;
                }
                if(k==2){
                    opt.Note="Design review";opt.Accent=Color.FromArgb(255,176,112);
                    state.Minutes=opt.Minutes=45;
                    state.ElapsedSeconds=()=>1597;
                }
                if(k==3){opt.Style=1;opt.Accent=Color.FromArgb(125,100,220);}
                if(k==4){opt.Style=2;opt.Note="Night shift";opt.Seconds=false;opt.Twelve=true;}
                int[] x={24,388,24,752,388},y={66,66,259,109,259};
                using(var tile=WidgetArt.Render(opt,state,100,k==4?now.AddHours(10):now))
                    g.DrawImageUnscaled(tile,x[k],y[k]);
            }
            bmp.Save("docs/widgets.png",ImageFormat.Png);
        }
    }
}
