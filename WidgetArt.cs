using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Globalization;

// The editor, the desktop and the documentation use the same vector artwork.
internal sealed class WidgetArt {
    public const int Width = 340;
    public static int Height(int kind) { return kind == 3 ? 282 : 168; }
    readonly Graphics g;
    readonly TileOptions opt;
    readonly Color ink, detail, accent, background;
    readonly bool clear;
    readonly int h;
    readonly DateTime now;

    static Color Blend(Color a, Color b, float f) {
        return Color.FromArgb((int)(a.R+(b.R-a.R)*f), (int)(a.G+(b.G-a.G)*f), (int)(a.B+(b.B-a.B)*f));
    }
    static Color Alpha(Color c, int a) { return Color.FromArgb(a,c); }

    WidgetArt(Graphics graphics, TileOptions options, int kind, DateTime time) {
        g=graphics; opt=options; h=Height(kind); now=time;
        bool paper=opt.Style==1;
        clear=opt.Style==2;
        ink=paper?Color.FromArgb(24,32,49):Color.FromArgb(247,251,255);
        detail=paper?Color.FromArgb(67,79,96):Color.FromArgb(191,208,224);
        background=paper?Color.FromArgb(248,248,243):Color.FromArgb(14,22,38);
        accent=opt.Accent;
        if(paper && accent.GetBrightness()>.38) accent=Blend(accent,Color.Black,.45f);
        if(!paper && accent.GetBrightness()<.4) accent=Blend(accent,Color.White,.38f);
    }

    public static Bitmap Render(TileOptions o, TileState state, int scale, DateTime now) {
        int height=Height(state.Kind);
        var bmp=new Bitmap(Width*scale/100,height*scale/100,PixelFormat.Format32bppPArgb);
        using(var g=Graphics.FromImage(bmp)) {
            g.SmoothingMode=SmoothingMode.AntiAlias;
            g.TextRenderingHint=System.Drawing.Text.TextRenderingHint.AntiAliasGridFit;
            g.ScaleTransform(bmp.Width/(float)Width,bmp.Height/(float)height);
            var a=new WidgetArt(g,o,state.Kind,now);
            a.Base(state.Kind);
            switch(state.Kind) {
                case 0: a.Clock(); break;
                case 1: a.Metrics(state); break;
                case 2: a.Focus(state); break;
                case 3: a.Calendar(state); break;
            }
        }
        return bmp;
    }

    static GraphicsPath Round(float x,float y,float w,float height,float r) {
        var p=new GraphicsPath(); float d=2*r;
        p.AddArc(x,y,d,d,180,90);p.AddArc(x+w-d,y,d,d,270,90);
        p.AddArc(x+w-d,y+height-d,d,d,0,90);p.AddArc(x,y+height-d,d,d,90,90);
        p.CloseFigure(); return p;
    }

    void Label(string s,float x,float y,float width,float size,Color color,
               bool bold=false,bool center=false) {
        using(var f=new Font(bold?"Segoe UI Semibold":"Segoe UI",size,FontStyle.Regular,GraphicsUnit.Pixel))
        using(var format=new StringFormat{Alignment=center?StringAlignment.Center:StringAlignment.Near,
              FormatFlags=StringFormatFlags.NoWrap,Trimming=StringTrimming.EllipsisCharacter}) {
            var bounds=new RectangleF(x,y,width,size*1.62f);
            if(clear && color.GetBrightness()>.4f) {
                var shadow=bounds;shadow.Offset(1,2);
                using(var b=new SolidBrush(Alpha(Color.Black,195)))g.DrawString(s,f,b,shadow,format);
            }
            using(var b=new SolidBrush(color))g.DrawString(s,f,b,bounds,format);
        }
    }
    void Circle(float x,float y,float radius,Color c) {
        using(var b=new SolidBrush(c))g.FillEllipse(b,x-radius,y-radius,2*radius,2*radius);
    }
    void Line(float x,float y,float xx,float yy,Color c,float thickness=1) {
        using(var pen=new Pen(c,thickness){StartCap=LineCap.Round,EndCap=LineCap.Round})
            g.DrawLine(pen,x,y,xx,yy);
    }
    void Base(int kind) {
        if(clear){
            // Give empty parts of the floating tile a hit target for dragging.
            using(var b=new SolidBrush(Alpha(Color.Black,3)))
            using(var path=Round(1,1,338,h-2,22))g.FillPath(b,path);
            return;
        }
        using(var shape=Round(1,1,338,h-2,22)){
            using(var brush=new LinearGradientBrush(new Point(10,h),new Point(330,0),
                  background,Blend(background,accent,opt.Style==1?.12f:.18f))) g.FillPath(brush,shape);
            if(kind==0) {
                var saved=g.Save();
                g.SetClip(shape);
                Landscape();
                g.Restore(saved);
            }
            using(var pen=new Pen(Alpha(ink,34),1))g.DrawPath(pen,shape);
        }
    }
    void Landscape() {
        // A sun follows the local clock across a layered mountain silhouette.
        double hour=now.TimeOfDay.TotalHours;
        bool night=hour<6 || hour>=18;
        double phase=((hour+(night?6:18))%12)/12;
        float x=218+(float)phase*86, y=85-39*(float)Math.Sin(phase*Math.PI);
        for(int i=5;i>0;i--) Circle(x,y,23+6*i,Alpha(accent,10));
        Circle(x,y,22,night?Blend(accent,ink,.6f):accent);
        if(night){
            Circle(x+8,y-6,17,Blend(background,accent,.21f));
            for(int i=0;i<22;i++)Circle(187+i*67%151,12+i*31%72,i%4==0?1.3f:.65f,Alpha(ink,142));
        }
        for(int layer=0;layer<4;layer++){
            PointF[] points=new PointF[89];
            for(int i=0;i<87;i++){
                float px=i*4;
                float py=(float)(114+layer*14+16*Math.Sin(i*.08+layer*2.3)+6*Math.Sin(i*.23+layer)
                           +2*Math.Cos(i*.79)-29*Math.Exp(-Math.Pow((px-282)/78,2)));
                points[i]=new PointF(px,py);
            }
            points[87]=new PointF(344,170);points[88]=new PointF(0,170);
            using(var b=new SolidBrush(Blend(background,accent,.49f-layer*.14f)))g.FillPolygon(b,points);
        }
        using(var wash=new LinearGradientBrush(new Point(75,0),new Point(242,0),
            background,Alpha(background,0))) {
            wash.WrapMode=WrapMode.TileFlipX;
            g.FillRectangle(wash,75,0,167,168);
        }
        using(var b=new SolidBrush(background))g.FillRectangle(b,0,0,75,168);
    }
    void Clock() {
        Label(now.ToString("dddd").ToUpperInvariant(),19,16,213,14,accent,true);
        Label(now.ToString(opt.Twelve?"h:mm":"HH:mm"),13,29,201,59,ink,true);
        if(opt.Twelve || opt.Seconds){
            float x=opt.Twelve && now.Hour%12>=1 && now.Hour%12<10?141:176;
            if(opt.Seconds)Label(now.ToString("ss"),x,46,53,20,accent,true);
            if(opt.Twelve)Label(now.ToString("tt"),x,73,52,14,ink,true);
        }
        Label(now.ToString("d MMMM yyyy"),19,106,216,16,ink,true);
        if(opt.Note.Length>0)Label(opt.Note,19,132,192,13,detail);
        else Label("UTC "+now.ToString("zzz"),19,132,180,12,detail);
    }
    void Metrics(TileState state) {
        Label("SYSTEM",18,15,120,13,ink,true);
        Label("60 SEC",246,16,75,11,detail,true,true);
        for(int i=0;i<3;i++){
            int x=18+105*i;
            Label(new[]{"CPU","RAM","BATTERY"}[i],x,45,102,12,detail,true);
            int v=state.Values[i];
            Label(v<0?"—":v+"%",x-2,60,106,28,ink,true);
        }
        Color trace=accent;
        for(int i=0;i<=2;i++)Line(21,107+19*i,319,107+19*i,Alpha(detail,52));
        int n=state.Count;
        if(n<2) { Label("Sampling CPU load…",19,116,290,13,detail);return; }
        var pts=new PointF[n];
        for(int i=0;i<n;i++)pts[i]=new PointF(318-(n-1-i)*10.2f,145-state.History[i]*.38f);
        using(var path=new GraphicsPath()){
            path.AddLines(pts);path.AddLine(318,146,pts[0].X,146);path.CloseFigure();
            using(var fade=new LinearGradientBrush(new Point(0,104),new Point(0,147),
                Alpha(trace,123),Alpha(trace,3)))g.FillPath(fade,path);
        }
        using(var p=new Pen(trace,2){LineJoin=LineJoin.Round})g.DrawLines(p,pts);
        Circle(318,pts[n-1].Y,3,trace);
    }
    void Focus(TileState state) {
        bool same=opt.Minutes==state.Minutes;
        int remaining=same?state.Remaining:opt.Minutes*60;
        bool running=same && state.Running && remaining>0;
        float progress=1-remaining/(opt.Minutes*60f);
        Label(remaining==0?"SESSION COMPLETE":running?"IN FOCUS":"FOCUS",18,14,200,13,accent,true);
        Label(opt.Note.Length>0?opt.Note:"Deep work",18,38,189,15,detail);
        Label(string.Format("{0:00}:{1:00}",remaining/60,remaining%60),14,52,197,42,ink,true);
        using(var p=new Pen(Alpha(detail,60),7))g.DrawEllipse(p,213,34,100,100);
        if(progress>0)using(var p=new Pen(accent,7){StartCap=LineCap.Round,EndCap=LineCap.Round})
            g.DrawArc(p,213,34,100,100,-90,360*progress);
        for(int i=0;i<36;i++){
            double a=i*Math.PI/18;
            Circle(263+40*(float)Math.Cos(a),84+40*(float)Math.Sin(a),i%3==0?1.45f:.7f,detail);
        }
        Label((int)(100*progress)+"%",224,70,78,19,ink,true,true);
        using(var p=Round(20,117,91,32,16))
        using(var b=new SolidBrush(accent))g.FillPath(b,p);
        Color text=accent.GetBrightness()>.53f || accent.G>155?Color.FromArgb(9,26,34):Color.White;
        Label(running?"Pause":remaining==0?"Restart":remaining<opt.Minutes*60?"Resume":"Start",
              20,123,91,14,text,true,true);
        Label("Reset",119,123,72,14,ink,true,true);
    }
    void Calendar(TileState state) {
        DateTime first=new DateTime(now.Year,now.Month,1).AddMonths(state.MonthShift);
        Label(first.ToString("MMMM yyyy"),16,13,220,22,ink,true);
        for(int n=0;n<2;n++){
            int x=265+n*42,d=n==0?-5:5;
            Line(x,21,x+d,27,accent,2);Line(x,33,x+d,27,accent,2);
        }
        int start=opt.Monday?1:0;
        int offset=((int)first.DayOfWeek-start+7)%7;
        int days=DateTime.DaysInMonth(first.Year,first.Month);
        for(int j=0;j<7;j++) {
            var name=CultureInfo.CurrentCulture.DateTimeFormat.AbbreviatedDayNames[(j+start)%7];
            Label(name.ToUpperInvariant(),16+44*j,55,44,11,detail,true,true);
        }
        for(int i=0;i<days;i++){
            int k=i+offset, x=16+44*(k%7), y=79+32*(k/7);
            bool today=first.AddDays(i)==now.Date;
            if(today)Circle(x+22,y+10,14,accent);
            Label((i+1).ToString(),x,y,44,14,today?(accent.G>155?Color.Black:Color.White):ink,today,true);
        }
    }
}
