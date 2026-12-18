//! Descoberta dos provedores para a barra lateral e avisos de exclusão.
use comum::windows::{Storage::Provider::StorageProviderSyncRootManager,Win32::System::Com::*};
use std::{cell::RefCell,path::Path,sync::mpsc,time::{Duration,Instant}};

type Raiz = (String,String,u8);
pub const TIMER:usize=16;

fn incluir(v:&mut Vec<Raiz>,nome:String,path:String,id:u8){
    if Path::new(&path).is_absolute() && !v.iter().any(|r|crate::base::same_path(&r.1,&path)) {
        v.push((nome,path,id))
    }
}

fn descobrir()->Vec<Raiz>{
    let mut v=Vec::new();
    if let Ok(roots)=StorageProviderSyncRootManager::GetCurrentSyncRoots(){
        for root in roots {
            let Ok(path)=root.Path().and_then(|f| f.Path()) else {continue};
            let path=path.to_string_lossy();
            let id=root.Id().unwrap_or_default().to_string_lossy();
            let provider=id.split('!').next().unwrap_or_default();
            let label=Path::new(&path).file_name().map(|n|n.to_string_lossy().into_owned()).unwrap_or_else(||provider.into());
            let brand=match provider.to_ascii_lowercase().as_str(){
                "dropbox"=>4,"onedrive"=>1,"icloud"|"iclouddrive"=>2,"googledrive"=>3,_=>5
            };
            incluir(&mut v,label,path,brand);
        }
    }
    // Clientes antigos do Dropbox também permitem escolher outro volume.
    for key in ["LOCALAPPDATA","APPDATA"]{
        let Some(dir)=std::env::var_os(key) else {continue};
        let Ok(data)=std::fs::read(Path::new(&dir).join("Dropbox/info.json")) else {continue};
        let Ok(serde_json::Value::Object(accounts))=serde_json::from_slice(&data) else {continue};
        for account in accounts.values(){
            if let Some(p)=account["path"].as_str(){
                if Path::new(p).is_absolute() && Path::new(p).is_dir(){
                    let name=Path::new(p).file_name().unwrap_or_default().to_string_lossy();
                    incluir(&mut v,if name.to_lowercase().starts_with("dropbox"){name.into_owned()}else{format!("Dropbox ({name})")},p.into(),4);
                }
            }
        }
        if v.iter().any(|r|r.2==4){break}
    }
    v
}

#[derive(Default)]
struct Cache {
    roots: Vec<Raiz>,
    prefixes: Vec<String>,
    discovery: Option<Instant>,
    pending: Option<mpsc::Receiver<Vec<Raiz>>>,
    timer: bool,
}
thread_local!{static CACHE:RefCell<Cache>=RefCell::default();}

pub fn completar(v:&mut Vec<Raiz>){
    CACHE.with_borrow_mut(|c|{
        if crate::modo_foto(){c.roots=descobrir()}
        else if !c.timer && !crate::estado::s().hwnd.0.is_null(){
            crate::set_timer(TIMER,150);
            c.timer=true;
        }
        for (n,p,id) in &c.roots{incluir(v,n.clone(),p.clone(),*id)}
        c.prefixes=v.iter().map(|r|format!("{}\\",r.1.trim_end_matches('\\').to_lowercase())).collect();
    })
}

fn pertence(p: &str, prefixes: &[String]) -> bool {
    let lower = p.to_lowercase();
    prefixes.iter().any(|root| lower.starts_with(root) || lower == root.trim_end_matches('\\'))
}

pub fn na_nuvem(path:&str)->bool{
    CACHE.with_borrow(|c|pertence(path,&c.prefixes))
}
pub fn tick() {
    let changed = CACHE.with_borrow_mut(|c| {
        if let Some(rx) = &c.pending {
            let result = rx.try_recv();
            if matches!(result, Err(mpsc::TryRecvError::Empty)) { return false; }
            c.pending = None;
            if let Ok(roots) = result {
                if c.roots != roots {
                    c.roots = roots;
                    return true;
                }
            }
        }
        if c.discovery.is_some_and(|t| t.elapsed() < Duration::from_secs(60)) { return false; }
        c.discovery = Some(Instant::now());
        let (tx, rx) = mpsc::channel();
        if std::thread::Builder::new().spawn(move || unsafe {
            if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() { return; }
            let _ = tx.send(descobrir());
            CoUninitialize();
        }).is_ok() { c.pending = Some(rx); }
        false
    });
    if changed {
        crate::lateral::build_sidebar();
        crate::ajustes_finder::refresh_clouds();
    }
}
