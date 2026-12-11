#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{fs::{self,File,OpenOptions},io::{BufRead,BufReader,Write},path::{Path,PathBuf},process::{Command,Stdio},sync::atomic::{AtomicBool,Ordering}};
use serde::Serialize;
use serde_json::{json,Value};
use tauri::{AppHandle,Emitter,Manager,State};
use backup_core::verify_and_publish;
struct Busy(AtomicBool);
struct Guard<'a>(&'a AtomicBool);
impl Drop for Guard<'_>{fn drop(&mut self){self.0.store(false,Ordering::SeqCst);}}
fn acquire(b:&Busy)->Result<Guard<'_>,String>{b.0.compare_exchange(false,true,Ordering::SeqCst,Ordering::SeqCst).map_err(|_|"Another operation is running".to_string())?;Ok(Guard(&b.0))}
fn err(e:impl std::fmt::Display)->String{e.to_string()}
fn send(app:&AppHandle,v:&Value){let _=app.emit("backup-event",v);}
fn helper()->Result<PathBuf,String>{
 #[cfg(not(target_os="macos"))] {return Err("Native Windows adapter is not implemented yet.".into());}
 #[cfg(target_os="macos")] {
 let exe=std::env::current_exe().map_err(err)?;
 let path=exe.parent().ok_or("Missing executable directory")?.join("iphone-source");
 if path.is_file(){return Ok(path)}
 let triple=if cfg!(target_arch="aarch64"){"aarch64-apple-darwin"}else{"x86_64-apple-darwin"};
 let path=Path::new(env!("CARGO_MANIFEST_DIR")).join("binaries").join(format!("iphone-source-{triple}"));
 if cfg!(debug_assertions)&&path.is_file(){Ok(path)}else{Err("Native adapter missing. Rebuild the application.".into())}
 }}
fn execute(app:&AppHandle,args:&[String],mut handle:impl FnMut(Value)->Result<(),String>)->Result<(),String>{
 let mut child=Command::new(helper()?).args(args).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn().map_err(err)?;
 let stdout=child.stdout.take().ok_or("No adapter output")?;
 let mut issue=None;
 for line in BufReader::new(stdout).lines(){
  let v=match line.map_err(err).and_then(|s|serde_json::from_str::<Value>(&s).map_err(err)){Ok(v)=>v,Err(e)=>{issue=Some(e);break}};
  if v["type"]=="fatal"{issue=Some(v["message"].as_str().unwrap_or("Adapter failed").to_string());send(app,&v);break}
  if let Err(e)=handle(v){issue=Some(e);break}
 }
 if issue.is_some(){let _=child.kill();}
 let status=child.wait().map_err(err)?;
 if let Some(e)=issue{return Err(e)}
 if !status.success(){return Err(format!("Native adapter exited: {status}"))} Ok(())
}
#[tauri::command]
async fn scan_phone(app:AppHandle)->Result<Value,String>{
 tauri::async_runtime::spawn_blocking(move||{
 let busy=app.state::<Busy>();let _g=acquire(&busy)?;
 let mut scan=None;execute(&app,&["scan".into()],|v|{send(&app,&v);if v["type"]=="catalog"{scan=Some(v)} Ok(())})?;
 scan.ok_or("No complete catalog returned. Unlock your iPhone and trust this Mac.".into())
 }).await.map_err(err)?
}
#[derive(Serialize)]
struct Summary{folder:String,verified:u64,failed:u64,complete:bool}
fn append(report:&mut File,v:&Value)->Result<(),String>{serde_json::to_writer(&mut *report,v).map_err(err)?;report.write_all(b"\n").map_err(err)?;report.sync_data().map_err(err)}
#[tauri::command]
async fn backup_phone(app:AppHandle,destination:String,device:String,limit:u32)->Result<Summary,String>{
 tauri::async_runtime::spawn_blocking(move||{
 let busy=app.state::<Busy>();let _g=acquire(&busy)?;
 if ![0,10,50,100].contains(&limit){return Err("Invalid batch size".into())}
 let root=fs::canonicalize(&destination).map_err(err)?;
 if !root.is_dir(){return Err("Choose an existing directory".into())}
 #[cfg(target_os="macos")]
 {
 use std::os::unix::fs::MetadataExt;
 if !root.starts_with("/Volumes")||root==Path::new("/Volumes"){return Err("For this preview choose a mounted external drive under /Volumes.".into())}
 if fs::metadata(&root).map_err(err)?.dev()==fs::metadata("/Volumes").map_err(err)?.dev(){return Err("The selected folder is not on a separate mounted filesystem. Reconnect the SSD and select it again.".into())}
 }
 let run=root.join(format!("iPhone-Export-{}",uuid::Uuid::new_v4()));
 fs::create_dir(&run).map_err(err)?;
 let staging=run.join(".partial");fs::create_dir(&staging).map_err(err)?;
 let media=run.join("Media");fs::create_dir(&media).map_err(err)?;
 let mut report=OpenOptions::new().create_new(true).write(true).open(run.join("report.jsonl")).map_err(err)?;
 append(&mut report,&json!({"type":"start","version":1,"device":device,"requested_limit":limit,"verification":"reported size and destination SHA-256, not source checksum"}))?;
 let mut verified=0;let mut failed=0;let mut planned=None;let mut ended=false;
 let transfer=execute(&app,&["backup".into(),staging.to_str().ok_or("Non-UTF8 destination")?.into(),device,limit.to_string()],|v|{
 match v["type"].as_str(){
 Some("plan")=>{planned=v["total"].as_u64();append(&mut report,&v)?;send(&app,&v);},
 Some("downloaded")|Some("failed")=>{
 let index=v["index"].as_u64().ok_or("Missing file index")?;
 let folder=format!("{index:08}");
 let name=v["name"].as_str().unwrap_or("unknown");
 let check=if v["type"]=="downloaded"{
 let size=v["bytes"].as_u64().ok_or("Missing source file size")?;
 verify_and_publish(&staging.join(&folder),&media.join(&folder),name,size).map_err(err)
 }else{Err(v["message"].as_str().unwrap_or("Download failed").into())};
 let record=match check{
 Ok(item)=>{verified+=1;json!({"type":"file_result","status":"verified_size_and_hash","index":index,"name":name,"bytes":item.bytes,"sha256":item.sha256,"relative_path":format!("Media/{folder}/{name}"),"message":format!("Size checked and hashed: {name}")})},
 Err(e)=>{failed+=1;json!({"type":"file_result","status":"failed","index":index,"name":name,"message":format!("{name}: {e}")})}
 };append(&mut report,&record)?;send(&app,&record);
 },
 Some("done")=>{ended=true;},_=>send(&app,&v)
 } Ok(())
 });
 let complete=transfer.is_ok()&&ended&&planned.is_some_and(|n|n==verified+failed);
 if let Err(e)=transfer{append(&mut report,&json!({"type":"error","message":e}))?;send(&app,&json!({"type":"error","message":e}));}
 append(&mut report,&json!({"type":"summary","verified":verified,"failed":failed,"complete":complete,"planned":planned}))?;
 let _=fs::remove_dir(&staging);
 Ok(Summary{folder:run.display().to_string(),verified,failed,complete})
 }).await.map_err(err)?
}
fn main(){
 tauri::Builder::default().manage(Busy(AtomicBool::new(false))).plugin(tauri_plugin_dialog::init())
 .invoke_handler(tauri::generate_handler![scan_phone,backup_phone])
 .on_window_event(|window,event|{if let tauri::WindowEvent::CloseRequested{api,..}=event{if window.state::<Busy>().0.load(Ordering::SeqCst){api.prevent_close();}}})
 .run(tauri::generate_context!()).expect("unable to start desktop application");
}