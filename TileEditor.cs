using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Windows.Forms;

// Use a draft until Save. A preview never edits the live tile or its timer.
internal sealed class TileEditor:Form {
    public readonly TileOptions Draft;
    public bool ResetPosition;
    readonly TileState state;
    readonly Timer refresh=new Timer();
    readonly Panel sample=new Panel();
    readonly Color muted=Color.FromArgb(173,195,217);
    readonly Color teal=Color.FromArgb(96,231,205);
    readonly Color field=Color.FromArgb(33,50,70);

    void Caption(string text,int x,int y,int width,int size,Color color){
        Controls.Add(new Label{Text=text,Left=x,Top=y,Width=width,Height=28,ForeColor=color,
            Font=new Font("Segoe UI",size,FontStyle.Regular,GraphicsUnit.Pixel)});
    }
    Button ButtonAt(string text,int x,int y,int width){
        var b=new Button{Text=text,Left=x,Top=y,Width=width,Height=35,BackColor=field,
            ForeColor=Color.White,FlatStyle=FlatStyle.Flat,Cursor=Cursors.Hand};
        b.FlatAppearance.BorderSize=0;Controls.Add(b);return b;
    }
    void Check(string text,int x,int y,bool value,Action<bool> changed){
        var c=new CheckBox{Text=text,Checked=value,Left=x,Top=y,Width=162,Height=26,FlatStyle=FlatStyle.Standard};
        c.CheckedChanged+=(s,e)=>{changed(c.Checked);sample.Invalidate();};
        Controls.Add(c);
    }
    void Number(string label,int x,int y,int min,int max,int val,Action<int> changed){
        Caption(label,x,y,155,13,muted);
        var box=new NumericUpDown{Left=x,Top=y+23,Width=152,Minimum=min,Maximum=max,Value=val,
            ForeColor=Color.White,BackColor=field,BorderStyle=BorderStyle.FixedSingle};
        box.ValueChanged+=(s,e)=>{changed((int)box.Value);sample.Invalidate();};
        Controls.Add(box);
    }
    void PaintSample(object sender,PaintEventArgs e){
        var r=sample.ClientRectangle;
        using(var b=new System.Drawing.Drawing2D.LinearGradientBrush(r,Color.FromArgb(50,84,100),
            Color.FromArgb(53,39,84),44f))e.Graphics.FillRectangle(b,r);
        int zoom=Math.Min(Draft.Zoom,Math.Min((r.Width-14)*100/340,(r.Height-16)*100/WidgetArt.Height(state.Kind)));
        using(var bmp=WidgetArt.Render(Draft,state,zoom,DateTime.Now))
        using(var a=new ImageAttributes()){
            a.SetColorMatrix(new ColorMatrix{Matrix33=Draft.Opacity/100f});
            e.Graphics.DrawImage(bmp,new Rectangle((r.Width-bmp.Width)/2,(r.Height-bmp.Height)/2,
                bmp.Width,bmp.Height),0,0,bmp.Width,bmp.Height,GraphicsUnit.Pixel,a);
        }
    }
    public TileEditor(TileOptions draft,TileState model){
        Draft=draft;state=model;draftWasVisible=Draft.Enabled;Draft.Enabled=true;
        Text="Lumen Wall  /  "+DeskTile.Names[state.Kind];
        ClientSize=new Size(770,445);FormBorderStyle=FormBorderStyle.FixedDialog;
        MaximizeBox=MinimizeBox=false;StartPosition=FormStartPosition.CenterScreen;
        Font=new Font("Segoe UI",10);ForeColor=Color.White;BackColor=Color.FromArgb(14,23,36);
        Caption("L U M E N    /    W I D G E T S",22,18,354,12,teal);
        Caption(DeskTile.Names[state.Kind],22,43,355,21,Color.White);
        sample.SetBounds(22,83,368,285);sample.Paint+=PaintSample;Controls.Add(sample);
        Caption("Live preview   /   Scaled to fit",22,385,348,13,muted);
        Check("Show widget",418,13,true,v=>Draft.Enabled=v);
        Check("Always on top",592,13,Draft.Pin,v=>Draft.Pin=v);
        Check("Lock position",418,43,Draft.Locked,v=>Draft.Locked=v);
        if(state.Kind==0)Check("12-hour clock",592,43,Draft.Twelve,v=>Draft.Twelve=v);
        if(state.Kind==3)Check("Monday first",592,43,Draft.Monday,v=>Draft.Monday=v);
        string[] themes={"Dusk","Paper","Floating"};
        Button[] group=new Button[3];
        Action style=()=>{
            for(int j=0;j<3;j++){
                group[j].BackColor=Draft.Style==j?teal:field;
                group[j].ForeColor=Draft.Style==j?BackColor:Color.White;
            }
            sample.Invalidate();
        };
        for(int i=0;i<3;i++){
            int n=i;
            group[i]=ButtonAt(themes[i],418+i*111,85,104);
            group[i].Click+=(s,e)=>{Draft.Style=n;style();};
        }
        style();
        var custom=ButtonAt("Custom",640,134,104);
        custom.Click+=(s,e)=>{
            using(var picker=new ColorDialog{Color=Draft.Accent,FullOpen=true})
                if(picker.ShowDialog(this)==DialogResult.OK){Draft.Accent=picker.Color;sample.Invalidate();}
        };
        int[] colors={0x61e9cb,0x83b5ff,0xd3a8ff,0xff9a87,0xffd370};
        for(int i=0;i<colors.Length;i++){
            var chip=ButtonAt("",418+i*44,134,35);
            chip.BackColor=Color.FromArgb(255,Color.FromArgb(colors[i]));
            chip.AccessibleName=new[]{"Mint","Sky","Lilac","Coral","Gold"}[i];
            chip.Click+=(s,e)=>{Draft.Accent=chip.BackColor;sample.Invalidate();};
        }
        Number("Size (%)",418,187,65,180,Draft.Zoom,v=>Draft.Zoom=v);
        Number("Opacity (%)",592,187,30,100,Draft.Opacity,v=>Draft.Opacity=v);
        if(state.Kind==0||state.Kind==2){
            Caption(state.Kind==0?"Personal message":"Task name",418,252,290,13,muted);
            var text=new TextBox{Left=418,Top=275,Width=326,BackColor=field,ForeColor=Color.White,
                Text=Draft.Note,MaxLength=64,BorderStyle=BorderStyle.FixedSingle};
            text.TextChanged+=(s,e)=>{Draft.Note=text.Text;sample.Invalidate();};Controls.Add(text);
        }else{
            Caption(state.Kind==1?"CPU history covers the last minute.":"Use the arrows to change months.",418,260,330,14,muted);
            Caption(state.Kind==1?"A dash means data is unavailable.":"Click the month to return to today.",418,288,330,14,muted);
        }
        if(state.Kind==0)Check("Show seconds",418,327,Draft.Seconds,v=>Draft.Seconds=v);
        if(state.Kind==2)Number("Session (minutes)",418,313,1,180,Draft.Minutes,v=>Draft.Minutes=v);
        var reset=ButtonAt("Reset position",592,327,152);
        reset.Click+=(s,e)=>{ResetPosition=!ResetPosition;reset.Text=ResetPosition?"Undo reset":"Reset position";};
        var cancel=ButtonAt("Cancel",418,389,152);cancel.DialogResult=DialogResult.Cancel;
        var save=ButtonAt("Save",592,389,152);save.BackColor=teal;save.ForeColor=BackColor;save.DialogResult=DialogResult.OK;
        AcceptButton=save;CancelButton=cancel;
        if(state.Kind==1 && !draftWasVisible)state.Sample();
        refresh.Interval=state.Kind==1?2000:1000;
        refresh.Tick+=(s,e)=>{if(!model.Running && state.Kind==2)return;
            if(state.Kind==1 && !draftWasVisible)state.Sample();sample.Invalidate();};
        refresh.Start();
    }
    readonly bool draftWasVisible;
    protected override void Dispose(bool disposing){if(disposing)refresh.Dispose();base.Dispose(disposing);}
}
