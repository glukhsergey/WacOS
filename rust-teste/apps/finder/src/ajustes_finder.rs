//! Janela de preferências do Finder. As linhas desenhadas são também os alvos do mouse.
use comum::windows::core::*;
use comum::windows::Win32::{
    Foundation::*, Graphics::{Dwm::*,Direct2D::{Common::*,*}, DirectWrite::*, Dxgi::Common::*, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::{MARGINS,WM_MOUSELEAVE},HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
use comum::{*,ctxmenu::Item};
use crate::{base::*,desenho::*,estado::s,lateral,preferencias as pref,tags};

#[derive(Clone,PartialEq)]
enum Action {
    Close, Tab(usize), Side(i32), Cloud(String), Back(String),
    Flag(&'static str,bool), Desktop(&'static str), Start, Search,
    Tag(usize), Visible(usize), Slot(usize), Add, Remove, Color(usize), Edit(usize),
}
use Action::*;
#[derive(Default)]
struct Window {
    animation:Option<(std::time::Instant,RECT,RECT)>,
    h:HWND, page:usize, scroll:f32, limit:f32, width:f32, height:f32,
    hit:Vec<(RectF,Action)>, selected:Option<usize>, dragging:Option<usize>,
    edit:Option<(usize,String,bool)>, clouds:Vec<(String,String,u8)>,
    rt:Option<ID2D1HwndRenderTarget>, hover:Option<Action>,
}
static WIN:Global<Option<Window>>=Global::new(None);
fn ui()->&'static mut Window {WIN.get().get_or_insert_with(Window::default)}
fn title()->String { tr("Ajustes do Finder") }
fn dpi(h:HWND)->f32 {unsafe{GetDpiForWindow(h) as f32/96.}}
fn redraw(){unsafe{let _=InvalidateRect(ui().h,None,false);}}
fn target(p:Ponto)->Option<Action>{
    ui().hit.iter().rev().find(|(r,_)|p.x>=r.left && p.x<r.right && p.y>=r.top && p.y<r.bottom).map(|(_,a)|a.clone())
}
fn area(r:RectF,a:Action){ui().hit.push((r,a))}
fn desktop(k:&str)->bool{
    let default=if k=="mesa_discos_opticos" {ajustes::setting("mesa_discos_externos","0")}else{"0".into()};
    ajustes::setting(k,&default)=="1"
}
fn defaults()->Vec<(String,String,u16)>{
    let mut list:Vec<_>=lateral::DEFS.iter().map(|(id,l,g)|(tr(l),crate::pasta::known_folder(id),*g)).collect();
    let home=crate::pasta::known_folder(&FOLDERID_Profile);
    list.push((file_name(&home),home,0xE80F));
    list
}
struct Row {label:String, action:Option<Action>, check:Option<bool>, icon:u16}
fn rows(page:usize)->Vec<Row>{
    let mut list=Vec::new();
    let mut row=|label:String,action:Option<Action>,check:Option<bool>,icon:u16|list.push(Row{label,action,check,icon});
    macro_rules! section {($l:expr)=>{row(tr($l),None,None,0)}}
    macro_rules! flag {($l:expr,$k:expr,$inv:expr)=>{row(tr($l),Some(Flag($k,$inv)),Some(pref::on($k)^$inv),0)}}
    macro_rules! side {($l:expr,$i:expr,$val:expr,$g:expr)=>{row(tr($l),Some(Side($i)),Some($val),$g)}}
    match page {
        0=>{
            section!("Mostrar na Mesa:");
            for (key,label) in [("mesa_discos_internos","Discos rígidos"),("mesa_discos_externos","Discos externos"),("mesa_discos_opticos","CDs e DVDs"),("mesa_servidores","Servidores conectados")]{
                row(tr(label),Some(Desktop(key)),Some(desktop(key)),0);
            }
            section!("Novas janelas do Finder mostram:");
            let dir=pref::startup();
            row(defaults().into_iter().find(|(_,p,_)|same_path(p,&dir)).map(|d|d.0).unwrap_or(dir),Some(Start),None,0xE8B7);
            flag!("Abrir pastas em abas em vez de novas janelas","janelas",true);
            row(tr("Lembrar a visualização de cada pasta"),Some(Desktop("finder_vista_por_pasta")),Some(crate::opcoes::per_folder_on()),0);
            side!("Enter Abre o Item (F2 Renomeia)",52,s().enter_abre,0);
        }
        2=>{
            section!("Favoritos");
            for (i,(l,p,g)) in defaults().into_iter().enumerate(){
                if !p.is_empty(){row(l,Some(Side(i as i32+1)),Some(pref::favorite(&p)),g);}
            }
            section!("Armazenamento na Nuvem");
            side!("Mostrar serviços de nuvem",40,s().side_cloud,0xE753);
            for (l,p,_) in ui().clouds.clone(){
                let pinned=pref::favorite(&p);
                row(l,Some(Cloud(p.clone())),Some(pinned || (s().side_cloud && pref::cloud_visible(&p))),0xE753);
                if pinned {row(tr("Voltar ao armazenamento na nuvem"),Some(Back(p)),None,0xE72B);}
            }
            section!("Locais");
            side!("Mostrar locais",41,s().side_drives,0xE8B7);
            for (key,label,g) in [("sem_pc","Este Computador",0xE7F4),("sem_internos","Discos rígidos",0xEDA2),("sem_externos","Discos externos",0xE88E),("sem_rede","Servidores conectados",0xE968)] {
                row(tr(label),Some(Flag(key,true)),Some(!pref::on(key)),g);
            }
            section!("Etiquetas");
            side!("Mostrar etiquetas",42,s().side_tags,0xE8EC);
        }
        3=>{
            flag!("Mostrar todas as extensões de arquivo","sem_ext",true);
            flag!("Avisar ao alterar a extensão","aviso_ext",false);
            flag!("Avisar ao apagar itens da nuvem","aviso_nuvem",false);
            flag!("Avisar antes de esvaziar a Lixeira","sem_confirmar",true);
            flag!("Apagar itens da Lixeira após 30 dias","limpar30",false);
            side!("Mostrar Arquivos Ocultos",50,s().show_hidden,0);
            side!("Mostrar Barra de Caminho",51,s().path_bar,0);
            section!("Manter pastas no início:");
            flag!("Em janelas ordenadas por nome","misturar",true);
            row(tr("Na Mesa"),Some(Desktop("mesa_pastas_primeiro")),Some(desktop("mesa_pastas_primeiro")),0);
            section!("Ao fazer uma busca:");
            row(tr(if pref::on("busca_local"){"Buscar na pasta atual"}else{"Buscar neste computador"}),Some(Search),None,0);
        }
        _=>{}
    }
    list
}

struct Canvas<'a>{
    rt:&'a ID2D1RenderTarget,b:ID2D1SolidColorBrush,body:IDWriteTextFormat,bold:IDWriteTextFormat,
    center:IDWriteTextFormat,glyph:IDWriteTextFormat,small:IDWriteTextFormat,ink:Cor,muted:Cor,tint:Cor,line:Cor,accent:Cor,dark:bool,w:f32,h:f32
}
impl Canvas<'_>{
    unsafe fn label(&self,t:&str,f:&IDWriteTextFormat,r:RectF,c:Cor){
        self.b.SetColor(&c);
        text(self.rt,t,f,r,&self.b);
    }
    unsafe fn fill(&self,r:RectF,radius:f32,c:Cor){fill_rr(self.rt,&self.b,r,radius,c);}
    unsafe fn dot(&self,x:f32,y:f32,r:f32,c:Cor){
        self.b.SetColor(&c);
        self.rt.FillEllipse(&ell(pt(x,y),r,r),&self.b);
    }
    unsafe fn symbol(&self,g:u16,x:f32,y:f32,c:Cor){
        self.label(&String::from_utf16_lossy(&[g]),&self.glyph,rf(x-1.,y-10.,x+15.,y+10.),c);
    }
    unsafe fn surface(&self,r:RectF,radius:f32,blue:bool){
        let (a,b)=if blue {
            let mut end=self.accent;
            end.r*=0.72;end.g*=0.66;end.b*=0.85;
            (self.accent,end)
        } else if self.dark {(rgb(85,85,85,1.),rgb(98,98,98,1.))}
        else {(rgb(255,255,255,1.),rgb(247,247,247,1.))};
        self.fill(rf(r.left,r.top+1.,r.right,r.bottom+1.),radius,col(0.,0.,0.,0.15));
        if let Some(g)=gradient(self.rt,&[(0.,a),(1.,b)],pt(0.,r.top),pt(0.,r.bottom)){
            self.rt.FillRoundedRectangle(&rr(r,radius,radius),&g);
        } else {self.fill(r,radius,a);}
        stroke_rr(self.rt,&self.b,inflate(r,-0.25),radius,self.line,0.5);
    }
    unsafe fn check(&self,x:f32,cy:f32,on:bool,small:bool){
        let k=if small{12.}else{14.};
        let cx=x+k/2.;
        self.surface(rf(x,cy-k/2.,x+k,cy+k/2.),k*0.23,on);
        if on{
            self.b.SetColor(&rgb(255,255,255,1.));
            polyline(self.rt,&self.b,&[pt(cx-k*0.25,cy),pt(cx-k*0.055,cy+k*0.24),pt(cx+k*0.26,cy-k*0.26)],k*0.125,false);
        }
    }
    unsafe fn gear(&self,x:f32,y:f32,r:f32){
        let mut path=Vec::with_capacity(64);
        for tooth in 0..8 {
            for (offset,rad) in [(-0.5,0.74),(-0.29,0.76),(-0.20,0.96),(-0.13,1.),(0.13,1.),(0.20,0.96),(0.29,0.76)]{
                let a=(tooth as f32+offset)*std::f32::consts::FRAC_PI_4;
                path.push(pt(x+r*rad*a.cos(),y+r*rad*a.sin()));
            }
        }
        let pen=if r>8.{1.65}else{1.35};
        polyline(self.rt,&self.b,&path,pen,true);
        self.rt.DrawEllipse(&ell(pt(x,y),r*0.32,r*0.32),&self.b,pen,None);
    }
    unsafe fn header(&self){
        let w=self.w;
        let bar=if self.dark{rgb(56,56,56,1.)}else{rgb(240,240,240,1.)};
        self.fill(rf(0.,0.,w,80.),0.,bar);
        self.fill(rf(0.,79.5,w,80.),0.,if self.dark{rgb(6,6,6,1.)}else{self.line});
        let off=if self.dark{rgb(92,92,92,1.)}else{rgb(207,207,207,1.)};
        for (i,c) in [rgb(255,95,87,1.),off,off].iter().enumerate(){
            self.dot(14.+i as f32*20.,14.,6.,*c);
        }
        if ui().hover==Some(Close){
            self.b.SetColor(&rgb(125,29,25,1.));
            for dy in [-2.4,2.4]{line(self.rt,&self.b,11.6,14.-dy,16.4,14.+dy,1.1);}
        }
        area(rf(6.,5.,22.,23.),Close);
        self.label(&title(),&self.bold,rf(66.,0.,w-66.,26.),if self.dark{rgb(182,182,182,1.)}else{self.ink});
        let mut x=(w-304.)/2.;
        for (i,(name,width)) in [("Geral",76.),("Etiquetas",54.),("Barra Lateral",93.),("Opções avançadas do Finder",81.)].into_iter().enumerate(){
            let r=rf(x+1.5,27.,x+width-1.5,72.);
            let active=ui().page==i;
            if active || ui().hover==Some(Tab(i)){self.fill(r,6.,self.tint);}
            let color=if active{self.accent}else{self.muted};
            let mid=x+width/2.;
            self.b.SetColor(&color);
            match i {
                0=>self.gear(mid,43.,9.5),
                1=>{
                    let points=[(-10.,2.),(-10.,0.),(-1.,-9.),(0.,-10.),(7.,-10.),(10.,-7.),(10.,0.),(9.,1.),(0.,10.),(-2.,10.)];
                    polyline(self.rt,&self.b,&points.map(|(dx,dy)|pt(mid+dx,43.+dy)),1.7,true);
                    self.dot(mid+4.4,38.6,1.35,color);
                }
                2=>{
                    stroke_rr(self.rt,&self.b,rf(mid-11.,35.,mid+11.,51.),3.,color,1.65);
                    line(self.rt,&self.b,mid-3.,35.,mid-3.,51.,1.45);
                    for y in [39.,43.,47.]{line(self.rt,&self.b,mid-8.5,y,mid-5.8,y,1.35);}
                }
                _=>{self.gear(mid-5.7,40.,6.9);self.gear(mid+6.,46.,5.6);}
            }
            self.label(&tr(name),&self.center,rf(x,53.,x+width,71.),color);
            area(r,Tab(i));x+=width;
        }
    }
    unsafe fn lines(&self){
        let page=ui().page;
        let side=page==2;
        let w=self.w;
        let top=if side {118.} else {85.};
        let bottom=self.h-if side{20.}else{12.};
        if side{
            self.label(&tr("Itens da barra lateral:"),&self.body,rf(26.,91.,w-20.,118.),self.ink);
            let r=rf(20.,top,w-20.,bottom);
            self.fill(r,5.,if self.dark{rgb(35,36,41,1.)}else{rgb(255,255,255,1.)});
            stroke_rr(self.rt,&self.b,r,5.,self.line,1.);
        }
        // Centros em pontos. As linhas de duas linhas reservam o próprio espaço.
        let mut next=130.;
        let mut layout=Vec::new();
        for (i,row) in rows(page).into_iter().enumerate(){
            let (y,x,rh)=match page{
                0=>{
                    let y=[105.,129.,151.,173.,195.,234.,260.,306.,350.,389.][i];
                    (y,if (1..=4).contains(&i)||i==6{48.}else{30.},if i==7||i==9{38.}else{22.})
                }
                2=>{
                    let title=row.action.is_none();
                    if title && i>0 {next+=18.;}
                    let y=next;
                    next+=if title{22.}else{26.};
                    (y,40.,if title{18.}else{24.})
                }
                _=>{
                    let y=[108.,134.,160.,186.,212.,238.,264.,291.,317.,343.,384.,410.][i];
                    (y,if matches!(i,8|9|11){50.}else{28.},24.)
                }
            };
            layout.push((row,y,x,rh));
        }
        ui().limit=layout.last().map_or(0.,|(_,y,_,rh):&(Row,f32,f32,f32)|(y+rh/2.+5.-bottom).max(0.));
        ui().scroll=ui().scroll.min(ui().limit);
        self.rt.PushAxisAlignedClip(&rf(0.,top,w,bottom),D2D1_ANTIALIAS_MODE_ALIASED);
        for (row,y,mut x,rh) in layout{
            let cy=y-ui().scroll;
            let (y1,y2)=(cy-rh/2.,cy+rh/2.);
            if y2<=top || y1>=bottom {continue;}
            if let Some(action)=row.action{
                let left=x-3.;
                let mut right=w-28.;
                if let Some(on)=row.check {
                    let wraps=rh>30. && text_width(&row.label,&self.body)>right-x-20.;
                    self.check(x,cy-if wraps{8.}else{0.},on,side);
                    x+=if side{17.}else{19.};
                }else {
                    right=if page==3{(x+310.).min(w-38.)}else{w-44.};
                    self.surface(rf(x,cy-10.,right,cy+10.),5.,false);
                    if !matches!(action,Back(_)){
                        let cx=right-10.;
                        self.surface(rf(cx-8.,cy-8.,cx+8.,cy+8.),4.,true);
                        self.b.SetColor(&rgb(255,255,255,1.));
                        for a in [-1.,1.] {polyline(self.rt,&self.b,&[pt(cx-2.6,cy+a*2.),pt(cx,cy+a*4.6),pt(cx+2.6,cy+a*2.)],1.45,false);}
                        right-=21.;
                    }
                    x+=8.;
                }
                if row.icon!=0{
                    let brand=if let Cloud(path)=&action{ui().clouds.iter().find(|c|c.1==*path).map_or(0,|c|c.2)}else{0};
                    if action==Start{
                        draw_folder(self.rt,rf(x,cy-7.,x+14.,cy+7.),0xE80F,&self.b);
                    }else if !draw_cloud_brand(self.rt,brand,x+7.,cy,false){
                        self.symbol(row.icon,x,cy,self.muted);
                    }
                    x+=20.;
                }
                self.label(&row.label,&self.body,rf(x,y1,right,y2),self.ink);
                area(rf(left,y1.max(top),right+if row.check.is_none(){21.}else{0.},y2.min(bottom)),action);
            }else{
                self.label(&row.label,if side{&self.small}else{&self.body},rf(x,y1,w-24.,y2),
                    if side && self.dark{rgb(103,104,111,1.)}else if side{self.muted}else{self.ink});
            }
        }
        self.rt.PopAxisAlignedClip();
        self.scrollbar(top,bottom);
    }
    unsafe fn scrollbar(&self,top:f32,bottom:f32){
        if ui().limit>0. {
            let h=bottom-top;
            let unit=h/(ui().limit+h);
            let y=top+ui().scroll*unit;
            self.fill(rf(self.w-29.,y,self.w-25.,y+h*unit),2.,self.line);
        }
    }
}

impl Canvas<'_>{
    unsafe fn tag_dot(&self,x:f32,y:f32,r:f32,id:usize){
        let c=crate::rgb_u32(tags::color(id));
        self.dot(x,y,r,c);
        self.dot(x,y,r-1.,col(1.,1.,1.,0.24));
    }
    unsafe fn tag_list(&self){
        let (w,h)=(self.w,self.h);
        let top=118.;
        let bottom=h-162.;
        self.label(&tr("Etiquetas da barra lateral:"),&self.body,rf(28.,89.,w-20.,top),self.ink);
        let ids:Vec<_>=tags::active().collect();
        let rh=20.;
        ui().limit=(ids.len() as f32*rh-(bottom-top)).max(0.);
        ui().scroll=ui().scroll.min(ui().limit);
        self.rt.PushAxisAlignedClip(&rf(22.,top,w-22.,bottom),D2D1_ANTIALIAS_MODE_ALIASED);
        for n in 0..ids.len().max(20){
            let y=top+n as f32*rh-ui().scroll;
            let r=rf(22.,y,w-22.,y+rh);
            let cy=y+rh/2.;
            self.fill(r,0.,if self.dark{if n%2==0{rgb(34,34,34,1.)}else{rgb(43,43,43,1.)}}else if n%2==0{rgb(255,255,255,1.)}else{rgb(244,244,244,1.)});
            let Some(&id)=ids.get(n) else{continue};
            if y+rh<=top || y>=bottom{continue;}
            if ui().selected==Some(id){let mut c=self.accent;c.a=0.32;self.fill(r,0.,c);}
            let y1=y.max(top);
            let y2=(y+rh).min(bottom);
            area(rf(22.,y1,w-22.,y2),Tag(id));
            self.tag_dot(41.,cy,6.,id);
            area(rf(29.,y1,56.,y2),Color(id));
            let mut name=tags::name(id);
            if let Some((i,value,replace))=&ui().edit{
                if *i==id{
                    self.fill(rf(54.,y+1.,w-87.,y+rh-1.),3.,if *replace{self.accent}else{self.tint});
                    name=format!("{value}│");
                }
            }
            self.label(&name,&self.body,rf(55.,y,w-87.,y+rh),self.ink);
            self.check(w-79.,cy,!pref::on(&format!("oculta{id}")),true);
            area(rf(w-86.,y1,w-59.,y2),Visible(id));
        }
        self.rt.PopAxisAlignedClip();
        stroke_rr(self.rt,&self.b,rf(22.,top,w-22.,bottom),1.,self.line,1.);
        self.scrollbar(top,bottom);
        let controls=rf(21.,bottom+9.,73.,bottom+31.);
        self.fill(controls,5.,self.tint);
        stroke_rr(self.rt,&self.b,controls,5.,self.line,0.6);
        self.b.SetColor(&self.line);
        line(self.rt,&self.b,47.,bottom+14.,47.,bottom+26.,0.6);
        for (i,a) in [Add,Remove].into_iter().enumerate(){
            let x=34.+i as f32*26.;
            let cy=bottom+20.;
            let enabled=i==0 || ui().selected.is_some();
            self.b.SetColor(&if enabled{self.ink}else{self.muted});
            line(self.rt,&self.b,x-5.,cy,x+5.,cy,1.);
            if i==0{line(self.rt,&self.b,x,cy-5.,x,cy+5.,1.);}
            if enabled{area(rf(x-13.,cy-11.,x+13.,cy+11.),a);}
        }
        if let Some(id)=ui().selected{
            let r=rf(89.,bottom+9.,w-22.,bottom+31.);
            self.label(&tr("Renomear"),&self.center,r,self.muted);
            area(r,Edit(id));
        }
        self.label(&tr("Arraste as etiquetas favoritas para os círculos abaixo."),&self.body,rf(28.,bottom+34.,w-25.,h-87.),self.ink);
        let cx=w/2.;
        let box_r=rf(cx-127.,h-86.,cx+127.,h-17.);
        self.fill(box_r,5.,if self.dark{rgb(34,34,34,1.)}else{rgb(255,255,255,1.)});
        stroke_rr(self.rt,&self.b,box_r,5.,self.muted,0.5);
        self.label(&format!("{}…",tr("Etiquetas")),&self.body,rf(cx-106.,h-84.,cx+110.,h-59.),self.muted);
        for (i,id) in tags::favorites().iter().enumerate(){
            let x=cx+(i as f32-3.)*32.;
            let y=h-52.;
            if ui().hover==Some(Slot(i)){self.dot(x,y,11.,self.accent);}
            if let Some(t)=id{self.tag_dot(x,y,7.,*t);}
            else{self.b.SetColor(&self.muted);self.rt.DrawEllipse(&ell(pt(x,y),7.,7.),&self.b,1.,None);}
            area(rf(x-15.,y-15.,x+15.,y+15.),Slot(i));
        }
        self.label(&tr("Etiquetas favoritas"),&self.center,rf(25.,h-41.,w-25.,h-21.),self.muted);
    }
}
pub unsafe fn paint(rt:&ID2D1RenderTarget)->Result<()> {
    let dark=s().dark;
    let font=|size,weight,center|crate::format(&s().ui_family,size,weight,
        if center{DWRITE_TEXT_ALIGNMENT_CENTER}else{DWRITE_TEXT_ALIGNMENT_LEADING},DWRITE_PARAGRAPH_ALIGNMENT_CENTER,!center);
    let gray=|v|rgb(v,v,v,1.);
    let c=Canvas{rt,b:rt.CreateSolidColorBrush(&gray(0),None)?,
        glyph:crate::format(&s().icon_family,14.,DWRITE_FONT_WEIGHT_NORMAL,DWRITE_TEXT_ALIGNMENT_CENTER,DWRITE_PARAGRAPH_ALIGNMENT_CENTER,false),
        body:font(13.,DWRITE_FONT_WEIGHT_MEDIUM,false),bold:font(13.,DWRITE_FONT_WEIGHT_BOLD,true),
        center:font(11.,DWRITE_FONT_WEIGHT_MEDIUM,true),small:font(11.,DWRITE_FONT_WEIGHT_BOLD,false),
        ink:if dark{gray(222)}else{gray(35)},muted:if dark{gray(156)}else{gray(99)},
        tint:if dark{col(1.,1.,1.,0.07)}else{col(0.,0.,0.,0.045)},
        line:if dark{col(1.,1.,1.,0.10)}else{col(0.,0.,0.,0.2)},
        accent:crate::accent(dark),dark,w:ui().width,h:ui().height};
    rt.Clear(Some(&if dark{rgb(41,40,39,1.)}else{rgb(245,245,247,1.)}));
    ui().hit.clear();
    c.header();
    if ui().page==1{c.tag_list();}else{c.lines();}
    Ok(())
}
fn popup(entries:&[Item])->i32{
    unsafe{let mut p=POINT::default();let _=GetCursorPos(&mut p);ctxmenu::show_items(ui().h,p,entries)}
}
fn commit(){
    if let Some((i,name,_))=ui().edit.take(){
        if !name.trim().is_empty(){pref::put(&format!("nome{i}"),name.trim());pref::save();lateral::build_sidebar();}
    }
}
fn toggle(k:&str){
    pref::put(k,if pref::on(k){"0"}else{"1"});
}
fn apply(action:Action){
    commit();
    match action {
        Close=>{unsafe{let _=DestroyWindow(ui().h);}return;}
        Tab(i)=>{ui().page=i;ui().scroll=0.;resize(false);}
        Side(i)=>lateral::toggle_setting(i),
        Back(p)=>{s().side_cloud=true;crate::opcoes::save_options();
            let e=SideEntry{path:p,..Default::default()};
            pref::move_cloud(&e,usize::MAX);
        }
        Cloud(p)=>{
            if pref::favorite(&p) || (s().side_cloud && pref::cloud_visible(&p)){pref::hide_cloud(&p);}
            else{
                s().side_cloud=true;crate::opcoes::save_options();
                if !pref::cloud_visible(&p){pref::put(&pref::cloud_key(&p),"");}
            }
        }
        Flag(key,_)=>{
            if key=="limpar30" && !pref::on(key) && app2d::message_box(&tr("Apagar permanentemente itens na Lixeira há mais de 30 dias ao abrir o Finder?"),"Finder",MB_YESNO|MB_ICONWARNING|MB_DEFBUTTON2)!=IDYES{return;}
            toggle(key);
            if key=="sem_ext" || key=="misturar"{crate::pasta::apply_filter();}
        }
        Desktop(key)=>{
            let value=!desktop(key);
            if let Some(path)=ajustes::caminho_padrao(){
                let optical=desktop("mesa_discos_opticos");
                let _=ajustes::atualizar(&path,|m|{
                    if key=="mesa_discos_externos"{m.entry("mesa_discos_opticos".into()).or_insert((optical as u8).to_string());}
                    m.insert(key.into(),(value as u8).to_string());
                });
                unsafe {
                    if let Ok(sh)=FindWindowExW(HWND_MESSAGE,None,w!("ShellMensagens"),PCWSTR::null()){
                        let _=PostMessageW(sh,RegisterWindowMessageW(w!("ShellAjustesMudaram")),WPARAM(0),LPARAM(0));
                    }
                }
            }
        }
        Search=>{
            let id=popup(&[Item::new(tr("Buscar neste computador"),1),Item::new(tr("Buscar na pasta atual"),2)]);
            if id>0 {s().search_scope=id-1;pref::put("busca_local",if id==2{"1"}else{"0"});}
        }
        Start=>{
            let mut dirs=defaults();
            if !s().folder.is_empty() && !dirs.iter().any(|d|same_path(&d.1,&s().folder)){
                dirs.push((s().folder.clone(),s().folder.clone(),0));
            }
            let items:Vec<_>=dirs.iter().enumerate().filter(|(_,d)|!d.1.is_empty()).map(|(i,d)|Item::new(&d.0,i as i32+1).checked(same_path(&d.1,&pref::startup()))).collect();
            let choice=popup(&items);
            if choice>0{pref::put("inicio",&dirs[choice as usize-1].1);}
        }
        Visible(i)=>toggle(&format!("oculta{i}")),
        Color(i)=>{
            let items:Vec<_>=tags::NAMES.iter().enumerate().map(|(n,l)|Item::new(tr(l),n as i32+1).checked(tags::palette(i)==n)).collect();
            let id=popup(&items);
            if id>0{pref::put(&format!("cor{i}"),&(id-1).to_string());}
        }
        Add=>{
            let Some(i)=(0..tags::COUNT).find(|i|!tags::active().any(|n|n==*i) && tags::tagged(*i).is_empty()) else{
                app2d::message_box(&tr("Limite de etiquetas atingido"),"Finder",MB_OK);return;
            };
            let name=format!("{} {}",tr("Nova Etiqueta"),i+1);
            pref::put(&format!("nome{i}"),&name);
            for k in ["apagada","oculta"]{pref::put(&format!("{k}{i}"),"0");}
            ui().selected=Some(i);
            ui().edit=Some((i,name,true));
            ui().scroll=(tags::active().position(|t|t==i).unwrap_or(0) as f32*20.-60.).max(0.);
        }
        Remove=>{
            if let Some(i)=ui().selected{
                if app2d::message_box(&format!("{} «{}»?",tr("Remover etiqueta"),tags::name(i)),"Finder",MB_YESNO|MB_DEFBUTTON2)!=IDYES{return;}
                tags::pin(i,None);
                pref::put(&format!("apagada{i}"),"1");
                ui().selected=None;
                if s().tag_view==i as i32{crate::pasta::navigate(&pref::startup(),true,"",false);}
            }
        }
        Edit(i)=>{ui().selected=Some(i);ui().edit=Some((i,tags::name(i),true));redraw();return;}
        Tag(i)=>{ui().selected=Some(i);redraw();return;}
        Slot(i)=>{if let Some(id)=ui().selected{tags::pin(id,Some(i));}}
    }
    pref::save();
    lateral::build_sidebar();
    crate::invalidate();
    redraw();
}

pub fn dimensions(page:usize)->(f32,f32){
    ui().page=page;
    ui().clouds=pref::clouds();
    let size=match page{
        0=>(376.,434.),1=>(376.,530.),2=>(374.,(rows(2).len() as f32*26.+184.).min(766.)),_=>(478.,443.)
    };
    (ui().width,ui().height)=size;
    size
}
const RESIZE_TIMER:usize=1;
unsafe fn place(h:HWND,r:RECT){
    let (w,hp)=(r.right-r.left,r.bottom-r.top);
    let scale=dpi(h);
    ui().width=w as f32/scale;
    ui().height=hp as f32/scale;
    if let Some(rt)=ui().rt.clone(){
        if rt.Resize(&D2D_SIZE_U{width:w as u32,height:hp as u32}).is_err(){ui().rt=None;}
    }
    let _=SetWindowPos(h,None,r.left,r.top,w,hp,SWP_NOZORDER|SWP_NOACTIVATE|SWP_NOCOPYBITS);
    redraw();
}
unsafe fn animate(h:HWND){
    let Some((start,a,b))=ui().animation else{return};
    let t=(start.elapsed().as_secs_f32()/0.18).min(1.);
    let ease=1.-(1.-t).powi(3);
    let mix=|a:i32,b:i32|a+((b-a) as f32*ease).round() as i32;
    if t>=1.{ui().animation=None;let _=KillTimer(h,RESIZE_TIMER);}
    place(h,RECT{left:mix(a.left,b.left),top:mix(a.top,b.top),right:mix(a.right,b.right),bottom:mix(a.bottom,b.bottom)});
    let _=UpdateWindow(h);
}
fn resize(center:bool){
    unsafe{
        let h=ui().h;
        let scale=dpi(h);
        let mut rc=RECT::default();
        let _=GetWindowRect(if center{s().hwnd}else{h},&mut rc);
        let mut mi=MONITORINFO{cbSize:std::mem::size_of::<MONITORINFO>() as u32,..Default::default()};
        let _=GetMonitorInfoW(MonitorFromWindow(h,MONITOR_DEFAULTTONEAREST),&mut mi);
        let a=mi.rcWork;
        let (width,height)=dimensions(ui().page);
        let w=((width*scale) as i32).min(a.right-a.left);
        let ysize=((height*scale) as i32).min(a.bottom-a.top);
        let x=((rc.left+rc.right-w)/2).clamp(a.left,a.right-w);
        let y=if center{(rc.top+rc.bottom-ysize)/2}else{rc.top}.clamp(a.top,a.bottom-ysize);
        let dest=RECT{left:x,top:y,right:x+w,bottom:y+ysize};
        let _=KillTimer(h,RESIZE_TIMER);
        ui().animation=None;
        if !center && ajustes::setting("reduzir_movimento","0")!="1" && rc!=dest
            && SetTimer(h,RESIZE_TIMER,15,None)!=0 {
            ui().animation=Some((std::time::Instant::now(),rc,dest));
            animate(h);
        }else{place(h,dest);}
    }
}
unsafe fn render(h:HWND){
    if ui().rt.is_none(){
        let mut rc=RECT::default();
        let _=GetClientRect(h,&mut rc);
        let dpi=GetDpiForWindow(h) as f32;
        let p=D2D1_RENDER_TARGET_PROPERTIES{pixelFormat:D2D1_PIXEL_FORMAT{format:DXGI_FORMAT_B8G8R8A8_UNORM,alphaMode:D2D1_ALPHA_MODE_IGNORE},dpiX:dpi,dpiY:dpi,..Default::default()};
        let hp=D2D1_HWND_RENDER_TARGET_PROPERTIES{hwnd:h,pixelSize:D2D_SIZE_U{width:rc.right as u32,height:rc.bottom as u32},presentOptions:D2D1_PRESENT_OPTIONS_NONE};
        ui().rt=app2d::d2d().CreateHwndRenderTarget(&p,&hp).ok();
    }
    if let Some(rt)=ui().rt.clone(){
        rt.BeginDraw();
        let _=paint(&rt);
        if rt.EndDraw(None,None).is_err(){ui().rt=None;redraw();}
    }
}
unsafe extern "system" fn proc(h:HWND,m:u32,w:WPARAM,l:LPARAM)->LRESULT{
    let p=||pt(get_x_lparam(l) as f32/dpi(h),get_y_lparam(l) as f32/dpi(h));
    match m{
        WM_NCHITTEST=>return LRESULT(HTCLIENT as isize),
        WM_NCCALCSIZE if w.0!=0=>return LRESULT(0),
        WM_TIMER if w.0==RESIZE_TIMER=>animate(h),
        WM_PAINT=>{let mut ps=PAINTSTRUCT::default();let _=BeginPaint(h,&mut ps);render(h);let _=EndPaint(h,&ps);}
        WM_ERASEBKGND=>return LRESULT(1),
        WM_DPICHANGED=>{ui().rt=None;resize(false);},
        WM_MOUSEWHEEL=>{
            let d=(w.0>>16) as i16 as f32/120.;
            ui().scroll=(ui().scroll-d*55.).clamp(0.,ui().limit);redraw();
        }
        WM_MOUSEMOVE=>{
            let next=target(p());
            if ui().hover!=next {
                let mut tracking=TRACKMOUSEEVENT{cbSize:std::mem::size_of::<TRACKMOUSEEVENT>() as u32,dwFlags:TME_LEAVE,hwndTrack:h,..Default::default()};
                let _=TrackMouseEvent(&mut tracking);
                ui().hover=next;redraw();
            }
        }
        WM_MOUSELEAVE=>{ui().hover=None;redraw();}
        WM_LBUTTONDBLCLK=>{
            if let Some(Tag(i))=target(p()){apply(Edit(i));}
        }
        WM_LBUTTONDOWN=>{
            if let Some(a)=target(p()){
                match a{
                    Tag(i)=>{apply(Tag(i));ui().dragging=Some(i);SetCapture(h);}
                    Slot(j) if tags::favorites()[j].is_some()=>{ui().dragging=tags::favorites()[j];SetCapture(h);}
                    _=>apply(a),
                }
            }else if p().y<27.{let _=SendMessageW(h,WM_NCLBUTTONDOWN,WPARAM(HTCAPTION as usize),LPARAM(0));}
            else{commit();redraw();}
        }
        WM_LBUTTONUP=>{
            if let Some(i)=ui().dragging.take(){
                let _=ReleaseCapture();
                if let Some(Slot(j))=target(p()){tags::pin(i,Some(j));pref::save();redraw();}
                else if p().y<ui().height-86. && matches!(ui().hover,Some(Tag(_))) {ui().selected=Some(i);}
            }
        }
        WM_CAPTURECHANGED=>ui().dragging=None,
        WM_RBUTTONUP=>if let Some(Slot(j))=target(p()){if let Some(i)=tags::favorites()[j]{tags::pin(i,None);pref::save();redraw();}},
        WM_KEYDOWN=>{
            match w.0 as u16 {
                27=>if ui().edit.take().is_none(){let _=DestroyWindow(h);return LRESULT(0);},
                13=>commit(),
                113=>if ui().page==1 {if let Some(i)=ui().selected{apply(Edit(i));}},
                9 if ui().edit.is_none()=>apply(Tab((ui().page+1)%4)),
                _=>{}
            }
            redraw();
        }
        WM_CHAR=>{
            if let Some((_,value,replace))=&mut ui().edit{
                if let Some(ch)=char::from_u32(w.0 as u32){
                    if ch=='\u{8}' || !ch.is_control(){
                        if *replace{value.clear();*replace=false;}
                        if ch=='\u{8}'{value.pop();}else if value.chars().count()<48{value.push(ch);}
                    }
                }
                redraw();
            }
        }
        WM_DESTROY=>{ui().animation=None;commit();ui().h=HWND::default();ui().rt=None;ui().dragging=None;}
        _=>return DefWindowProcW(h,m,w,l),
    }
    LRESULT(0)
}
pub fn show(){
    unsafe{
        if !ui().h.0.is_null(){let _=SetForegroundWindow(ui().h);return;}
        let instance:HINSTANCE=GetModuleHandleW(None).unwrap_or_default().into();
        let class=w!("WacOSFinderPreferences");
        RegisterClassW(&WNDCLASSW{lpfnWndProc:Some(proc),style:CS_DBLCLKS,hInstance:instance,lpszClassName:class,hCursor:LoadCursorW(None,IDC_ARROW).unwrap_or_default(),..Default::default()});
        let mut rc=RECT::default();
        let _=GetWindowRect(s().hwnd,&mut rc);
        let Ok(h)=CreateWindowExW(WS_EX_TOOLWINDOW,class,pc(&wz(&title())),WS_POPUP|WS_CAPTION|WS_CLIPCHILDREN,rc.left,rc.top,380,420,s().hwnd,None,instance,None) else{return};
        ui().h=h;
        let corner=2u32;
        let border=if s().dark{app2d::colorref(89,88,87)}else{app2d::colorref(192,192,192)};
        let _=DwmSetWindowAttribute(h,DWMWINDOWATTRIBUTE(33),std::ptr::addr_of!(corner).cast(),4);
        let _=DwmSetWindowAttribute(h,DWMWINDOWATTRIBUTE(34),std::ptr::addr_of!(border).cast(),4);
        let _=DwmExtendFrameIntoClientArea(h,&MARGINS{cyTopHeight:1,..Default::default()});
        comum::ampliacao::janela_com_cantos(h);
        resize(true);
        let _=ShowWindow(h,SW_SHOW);
        comum::ampliacao::revelar(h);
        let _=SetForegroundWindow(h);
    }
}

pub fn refresh_clouds(){
    if !ui().h.0.is_null(){
        ui().clouds=pref::clouds();
        redraw();
    }
}

#[cfg(test)]
#[test]
#[ignore="requer uma área de trabalho do Windows"]
fn janela_de_ajustes(){
    let _guard=crate::estado::TEST_UI.lock().unwrap_or_else(|e|e.into_inner());
    assert!(app2d::init());
    let (fonts,family,icons,body)=crate::create_formats();
    crate::estado::init(fonts,family,icons,body);
    s().foto=Some((900.,700.));
    s().favs_loaded=true;
    s().side_drives=false;
    show();
    let h=ui().h;
    assert!(!h.0.is_null());
    unsafe{
        let click=|action:Action|{
            let start=std::time::Instant::now();
            while ui().animation.is_some(){
                assert!(start.elapsed().as_secs_f32()<2.);
                let mut msg=MSG::default();
                if PeekMessageW(&mut msg,h,0,0,PM_REMOVE).as_bool(){
                    DispatchMessageW(&msg);
                }else{std::thread::sleep(std::time::Duration::from_millis(5));}
            }
            let _=UpdateWindow(h);
            let r=ui().hit.iter().find(|(_,a)|*a==action).unwrap().0;
            let x=((r.left+r.right)*dpi(h)*0.5) as isize;
            let y=((r.top+r.bottom)*dpi(h)*0.5) as isize;
            for m in [WM_LBUTTONDOWN,WM_LBUTTONUP]{
                let _=SendMessageW(h,m,WPARAM(0),LPARAM((y<<16)|x));
            }
        };
        for page in [1,2,3,0,1]{
            click(Tab(page));
            assert_eq!(ui().page,page);
        }
        click(Add);
        let id=ui().selected.unwrap();
        for c in "Projetos".chars(){
            let _=SendMessageW(h,WM_CHAR,WPARAM(c as usize),LPARAM(0));
        }
        let _=SendMessageW(h,WM_KEYDOWN,WPARAM(13),LPARAM(0));
        assert_eq!(tags::name(id),"Projetos");
        click(Visible(id));
        assert!(pref::on(&format!("oculta{id}")));
        click(Tab(3));
        click(Flag("aviso_ext",false));
        assert!(pref::on("aviso_ext"));
        click(Close);
        assert!(ui().h.0.is_null());
    }
    let opts=crate::opcoes::options_file();
    for file in ["preferencias.txt","opcoes.txt"]{let _=std::fs::remove_file(opts.with_file_name(file));}
    let _=std::fs::remove_dir(opts.parent().unwrap());
}
