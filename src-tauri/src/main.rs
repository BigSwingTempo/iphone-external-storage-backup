#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{fs::{self,File,OpenOptions},io::{BufRead,BufReader,Write},path::{Path,PathBuf},process::{Child,ChildStdin,Command,Stdio},sync::{atomic::{AtomicBool,Ordering},mpsc::{self,Receiver},Mutex},time::Duration};
use serde::Serialize;
use serde_json::{json,Value};
use tauri::{AppHandle,Emitter,Manager};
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
struct PhoneSession {child:Child,input:ChildStdin,events:Receiver<Result<Value,String>>,catalog:Option<Value>}
impl Drop for PhoneSession {fn drop(&mut self){let _=self.child.kill();let _=self.child.wait();}}
#[derive(Default)]
struct Phone(Mutex<Option<PhoneSession>>);
impl PhoneSession {
 fn start(app:&AppHandle)->Result<Self,String>{
  let mut child=Command::new(helper()?).arg("serve").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn().map_err(err)?;
  let input=child.stdin.take().ok_or("No adapter input")?;
  let stdout=child.stdout.take().ok_or("No adapter output")?;
  let (tx,events)=mpsc::channel();let app=app.clone();
  std::thread::spawn(move||{
   for line in BufReader::new(stdout).lines(){
    let value=line.map_err(err).and_then(|s|serde_json::from_str::<Value>(&s).map_err(err));
    if let Ok(v)=&value {send(&app,v);}
    if tx.send(value).is_err(){return;}
   }
   let _=tx.send(Err("Phone connection closed. Detect iPhone again.".into()));
  });
  Ok(Self{child,input,events,catalog:None})
 }
 fn receive(&self)->Result<Value,String>{
  let value=self.events.recv_timeout(Duration::from_secs(1810)).map_err(|_|"Phone connection stopped responding. Detect iPhone again.".to_string())??;
  if value["type"]=="fatal"{return Err(value["message"].as_str().unwrap_or("Phone connection failed").into())}
  Ok(value)
 }
 fn backup(&mut self,folder:&Path,device:&str,limit:u32,mut handle:impl FnMut(Value)->Result<(),String>)->Result<(),String>{
  if self.child.try_wait().map_err(err)?.is_some(){return Err("Phone connection closed. Detect iPhone again.".into())}
  if self.catalog.as_ref().and_then(|v|v["device"].as_str())!=Some(device){return Err("Detect this iPhone before exporting.".into())}
  serde_json::to_writer(&mut self.input,&json!({"command":"backup","folder":folder,"device":device,"limit":limit})).map_err(err)?;
  self.input.write_all(b"\n").map_err(err)?;self.input.flush().map_err(err)?;
  loop {let v=self.receive()?;let done=v["type"]=="done";handle(v)?;if done{return Ok(())}}
 }
}
#[tauri::command]
async fn scan_phone(app:AppHandle)->Result<Value,String>{
 tauri::async_runtime::spawn_blocking(move||{
 let busy=app.state::<Busy>();let _g=acquire(&busy)?;
 let phone=app.state::<Phone>();let mut current=phone.0.lock().map_err(err)?;
 // Explicit detection refreshes the connection; export reuses it.
 *current=None;
 let mut session=PhoneSession::start(&app)?;
 loop {
  let v=session.receive()?;
  if v["type"]=="catalog"{session.catalog=Some(v.clone());*current=Some(session);return Ok(v)}
 }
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
 let run_id=uuid::Uuid::new_v4();
 let staging=root.join(format!(".iphone-export-partial-{run_id}"));fs::create_dir(&staging).map_err(err)?;
 let mut report=OpenOptions::new().create_new(true).write(true).open(root.join(format!("iPhone-Export-{run_id}.jsonl"))).map_err(err)?;
 append(&mut report,&json!({"type":"start","version":2,"device":device,"requested_limit":limit,"verification":"reported size and destination SHA-256, not source checksum"}))?;
 let mut verified=0;let mut failed=0;let mut planned=None;let mut ended=false;
 let phone=app.state::<Phone>();let mut current=phone.0.lock().map_err(err)?;
 let transfer=match current.as_mut(){None=>Err("Detect iPhone before exporting.".into()),Some(session)=>session.backup(&staging,&device,limit,|v|{
 match v["type"].as_str(){
 Some("plan")=>{planned=v["total"].as_u64();append(&mut report,&v)?;},
 Some("downloaded")|Some("failed")=>{
 let index=v["index"].as_u64().ok_or("Missing file index")?;
 let folder=format!("{index:08}");
 let name=v["name"].as_str().unwrap_or("unknown");
 let check=if v["type"]=="downloaded"{
 let size=v["bytes"].as_u64().ok_or("Missing source file size")?;
 verify_and_publish(&staging.join(&folder),&root,name,size).map_err(|e|format!("Downloaded, but validation or saving into the selected folder failed: {e}"))
 }else{Err(v["message"].as_str().unwrap_or("Download failed").into())};
 let record=match check{
 Ok(item)=>{verified+=1;json!({"type":"file_result","status":"verified_size_and_hash","index":index,"name":name,"bytes":item.bytes,"sha256":item.sha256,"relative_path":item.filename,"message":format!("Size checked and hashed: {name}")})},
 Err(e)=>{failed+=1;json!({"type":"file_result","status":"failed","index":index,"name":name,"message":format!("{name}: {e}")})}
 };append(&mut report,&record)?;send(&app,&record);
 },
 Some("done")=>{ended=true;},_=>{}
 } Ok(())
 })};
 if transfer.is_err(){*current=None;}
 let complete=transfer.is_ok()&&ended&&planned.is_some_and(|n|n==verified+failed);
 if let Err(e)=transfer{append(&mut report,&json!({"type":"error","message":e}))?;send(&app,&json!({"type":"error","message":e}));}
 append(&mut report,&json!({"type":"summary","verified":verified,"failed":failed,"complete":complete,"planned":planned}))?;
 let _=fs::remove_dir(&staging);
 Ok(Summary{folder:root.display().to_string(),verified,failed,complete})
 }).await.map_err(err)?
}
fn main(){
 tauri::Builder::default().manage(Busy(AtomicBool::new(false))).manage(Phone::default()).plugin(tauri_plugin_dialog::init())
 .invoke_handler(tauri::generate_handler![scan_phone,backup_phone])
 .on_window_event(|window,event|{if let tauri::WindowEvent::CloseRequested{api,..}=event{if window.state::<Busy>().0.load(Ordering::SeqCst){api.prevent_close();}else if let Ok(mut session)=window.state::<Phone>().0.lock(){*session=None;}}})
 .run(tauri::generate_context!()).expect("unable to start desktop application");
}