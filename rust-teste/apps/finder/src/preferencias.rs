//! Preferências globais do Finder, separadas da vista de cada janela.
use std::collections::BTreeMap;
use comum::*;
use crate::{base::*, estado::{s,Fav}, lateral, pasta::{known_folder,is_dir}};

static VALUES: Global<Option<BTreeMap<String,String>>> = Global::new(None);
fn file() -> std::path::PathBuf { crate::opcoes::options_file().with_file_name("preferencias.txt") }
fn values() -> &'static mut BTreeMap<String,String> {
    VALUES.get().get_or_insert_with(|| app2d::read_lines(&file()).iter().filter_map(|line| {
        let (k,v)=line.split_once('\t')?;
        Some((k.into(),v.into()))
    }).collect())
}
pub fn get(key:&str)->String { values().get(key).cloned().unwrap_or_default() }
pub fn on(key:&str)->bool { get(key)=="1" }
pub fn put(key:&str,v:&str) {
    values().insert(key.into(),v.replace(['\r','\n','\t']," "));
}
pub fn save() {
    if !crate::modo_foto() {
        let lines:Vec<_>=values().iter().map(|(k,v)|format!("{k}\t{v}")).collect();
        app2d::write_lines(&file(),&lines);
    }
}
pub fn startup()->String {
    let dir=get("inicio");
    if !dir.is_empty() && is_dir(&dir) {dir} else { known_folder(&comum::windows::Win32::UI::Shell::FOLDERID_Profile) }
}
pub fn cloud_key(path:&str)->String { format!("nuvem:{}",path.trim_end_matches('\\').to_lowercase()) }
pub fn cloud_rank(path:&str)->usize { get(&cloud_key(path)).parse().unwrap_or(usize::MAX) }
pub fn favorite(path:&str)->bool { s().favs.iter().any(|f|same_path(&f.path,path)) }
pub fn cloud_visible(path:&str)->bool { get(&cloud_key(path))!="-" }
pub fn hide_cloud(path:&str) {
    s().favs.retain(|f| !same_path(&f.path,path));
    put(&cloud_key(path),"-");
    save();
    lateral::save_favorites();
    lateral::build_sidebar();
}
pub fn clouds()->Vec<(String,String,u8)> {
    let mut list=lateral::pastas_nuvem();
    list.sort_by_key(|(_,p,_)|cloud_rank(p));
    list
}
pub fn cloud_section()->Vec<(String,String,u8)> {
    clouds().into_iter().filter(|(_,p,_)|cloud_visible(p)&&!favorite(p)).collect()
}
pub fn move_cloud(e:&SideEntry,at:usize) {
    let mut paths:Vec<_>=cloud_section().into_iter().map(|(_,p,_)|p).collect();
    let mut dest=at.min(paths.len());
    if let Some(i)=paths.iter().position(|p|same_path(p,&e.path)){
        paths.remove(i);
        if i<dest {dest-=1;}
    }
    paths.insert(dest,e.path.clone());
    s().favs.retain(|f|!same_path(&f.path,&e.path));
    for (i,p) in paths.iter().enumerate(){put(&cloud_key(p),&i.to_string());}
    save();
    lateral::save_favorites();
    lateral::build_sidebar();
}
pub const CLOUD_SLOT:i32=1<<20;
// Mesmo vazia, a seção recebe a última nuvem arrastada de volta dos favoritos.
pub fn empty_cloud_target()->Option<f32>{
    if !s().side_cloud || s().side.iter().any(|e|e.cloud!=0 && e.fav<0){return None;}
    let i=s().side.iter().rposition(|e|e.fav>=0 && !e.hidden)?;
    Some(side_row_top(i)+side_row_h(i))
}
pub fn insert_at(p:Ponto)->i32 {
    if p.x<0. || p.x>s().lay.sidebar_w {return -1;}
    let Some(src)=s().side.get(s().side_press as usize) else{return -1};
    if src.cloud==0 {return fav_insert_at(p.y);}
    if let Some(i)=s().side.iter().position(|e|e.cloud!=0 && e.fav<0) {
        if i>0 && s().side[i-1].header && hit_side_row(p)==(i-1) as i32{return CLOUD_SLOT;}
    }
    if let Some(y)=empty_cloud_target(){
        if p.y>=y && p.y<=y+s().lay.side_row_h {return CLOUD_SLOT;}
    }
    let mut n=0;
    for (i,e) in s().side.iter().enumerate(){
        if e.cloud==0 || e.fav>=0 || e.hidden {continue;}
        let y=side_row_top(i);
        let h=s().lay.side_row_h;
        if p.y>=y-8. && p.y<=y+h+8. {return CLOUD_SLOT+n+(p.y>=y+h/2.) as i32;}
        n+=1;
    }
    fav_insert_at(p.y)
}
pub fn drop_item(e:SideEntry,to:i32) {
    if to>=CLOUD_SLOT && e.cloud!=0 {move_cloud(&e,(to-CLOUD_SLOT) as usize);}
    else if e.fav>=0 {lateral::move_favorite(e.fav,to);}
    else if e.cloud!=0 {
        let at=(to as usize).min(s().favs.len());
        s().favs.insert(at,Fav{label:e.label,path:e.path,glyph:e.glyph});
        lateral::save_favorites();
        lateral::build_sidebar();
    }
}

#[cfg(test)]
pub static PROVIDERS:Global<Option<Vec<(String,String,u8)>>>=Global::new(None);

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{estado,tags,opcoes};
    #[test]
    fn sidebar_and_tag_preferences_survive_reload(){
        let _guard=estado::TEST_UI.lock().unwrap_or_else(|e|e.into_inner());
        assert!(app2d::init());
        let (fonts,ui,icons,body)=crate::create_formats();
        estado::init(fonts,ui,icons,body);
        s().foto=Some((900.,700.));
        s().side_cloud=true;
        s().side_drives=false;
        s().favs_loaded=true;
        let a=r"C:\A";
        let b=r"C:\B";
        *PROVIDERS.get()=Some(vec![("OneDrive".into(),a.into(),1),("Dropbox".into(),b.into(),4)]);
        lateral::build_sidebar();
        let cloud=|p:&str|s().side.iter().find(|e|same_path(&e.path,p)).unwrap().clone();
        let index=|path:&str|s().side.iter().position(|e|same_path(&e.path,path)).unwrap();
        s().side_press=index(b) as i32;
        let slot=insert_at(pt(22.,side_row_top(index(a))+2.));
        assert_eq!(slot,CLOUD_SLOT);
        drop_item(cloud(b),slot);
        assert_eq!(cloud_section()[0].1,b);
        drop_item(cloud(a),0);
        assert_eq!(cloud(a).fav,0);
        assert_eq!(cloud(a).cloud,1);
        assert_eq!(s().side.iter().filter(|e|same_path(&e.path,a)).count(),1);
        hide_cloud(b);
        assert!(cloud_section().is_empty());
        assert!(!s().side.iter().any(|e|e.header && e.label==tr("Armazenamento na Nuvem")));
        put("nome7","Projetos");
        put("cor7","3");
        tags::pin(7,Some(1));
        save();
        *VALUES.get()=None;
        s().favs.clear();
        s().favs_loaded=false;
        lateral::build_sidebar();
        assert!(favorite(a));
        assert!(!cloud_visible(b));
        assert_eq!(tags::name(7),"Projetos");
        assert_eq!(tags::color(7),tags::color(3));
        assert_eq!(tags::favorites()[1],Some(7));
        tags::pin(7,Some(2));
        assert_eq!(tags::favorites()[1],Some(2));
        tags::pin(7,None);
        assert_eq!(tags::favorites()[2],None);
        s().side_press=index(a) as i32;
        let slot=insert_at(pt(22.,empty_cloud_target().unwrap()+3.));
        assert_eq!(slot,CLOUD_SLOT);
        drop_item(cloud(a),slot);
        assert!(!favorite(a));
        assert_eq!(cloud_section()[0].1,a);
        *PROVIDERS.get()=None;
        *VALUES.get()=None;
        let opts=opcoes::options_file();
        for f in ["preferencias.txt","favoritos.txt"]{
            std::fs::remove_file(opts.with_file_name(f)).unwrap();
        }
        let _=std::fs::remove_dir(opts.parent().unwrap());
    }
}
