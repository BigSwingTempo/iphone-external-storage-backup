#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{fs::{self,File,OpenOptions},io::{BufRead,BufReader,Write},path::{Path,PathBuf},process::{Child,ChildStdin,Command,Stdio},sync::{atomic::{AtomicBool,Ordering},mpsc::{self,Receiver},Arc,Mutex},time::Duration};
use serde::Serialize;
use serde_json::{json,Value};
use tauri::{AppHandle,Emitter,Manager};
use backup_core::verify_and_publish;
mod incremental;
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
struct PhoneSession {child:Child,input:Arc<Mutex<ChildStdin>>,events:Receiver<Result<Value,String>>,catalog:Option<Value>}
impl Drop for PhoneSession {fn drop(&mut self){let _=self.child.kill();let _=self.child.wait();}}
#[derive(Default)]
struct Phone(Mutex<Option<PhoneSession>>);
#[derive(Default)]
struct Control(Mutex<Option<Arc<Mutex<ChildStdin>>>>);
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
  Ok(Self{child,input:Arc::new(Mutex::new(input)),events,catalog:None})
 }
 fn receive(&self)->Result<Value,String>{
  let value=self.events.recv_timeout(Duration::from_secs(1810)).map_err(|_|"Phone connection stopped responding. Detect iPhone again.".to_string())??;
  if value["type"]=="fatal"{return Err(value["message"].as_str().unwrap_or("Phone connection failed").into())}
  Ok(value)
 }
 fn backup(&mut self,folder:&Path,device:&str,limit:u32,order:&str,ids:&[u64],mut handle:impl FnMut(Value)->Result<(),String>)->Result<(),String>{
  if self.child.try_wait().map_err(err)?.is_some(){return Err("Phone connection closed. Detect iPhone again.".into())}
  if self.catalog.as_ref().and_then(|v|v["device"].as_str())!=Some(device){return Err("Detect this iPhone before exporting.".into())}
  {
  let mut input=self.input.lock().map_err(err)?;
  serde_json::to_writer(&mut *input,&json!({"command":"backup","folder":folder,"device":device,"limit":limit,"order":order,"ids":ids})).map_err(err)?;
  input.write_all(b"\n").map_err(err)?;input.flush().map_err(err)?;
  }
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
 *app.state::<Control>().0.lock().map_err(err)?=None;
 let mut session=PhoneSession::start(&app)?;
 loop {
  let v=session.receive()?;
  if v["type"]=="catalog"{session.catalog=Some(v.clone());*app.state::<Control>().0.lock().map_err(err)?=Some(session.input.clone());*current=Some(session);return Ok(v)}
 }
 }).await.map_err(err)?
}
#[derive(Serialize)]
struct Summary{folder:String,verified:u64,failed:u64,complete:bool,stopped:bool,bytes:u64,report:String,skipped:u64}
fn append(report:&mut File,v:&Value)->Result<(),String>{serde_json::to_writer(&mut *report,v).map_err(err)?;report.write_all(b"\n").map_err(err)?;report.sync_data().map_err(err)}
fn destination_root(destination:&str)->Result<PathBuf,String>{
 let root=fs::canonicalize(&destination).map_err(err)?;
 if !root.is_dir(){return Err("Choose an existing directory".into())}
 #[cfg(target_os="macos")]
 {
 use std::os::unix::fs::MetadataExt;
 if !root.starts_with("/Volumes")||root==Path::new("/Volumes"){return Err("For this preview choose a mounted external drive under /Volumes.".into())}
 if fs::metadata(&root).map_err(err)?.dev()==fs::metadata("/Volumes").map_err(err)?.dev(){return Err("The selected folder is not on a separate mounted filesystem. Reconnect the SSD and select it again.".into())}
 }
 Ok(root)
}
fn ordered_items(catalog:&Value,limit:u32,order:&str)->Result<Vec<Value>,String>{
 if ![0,10,50,100].contains(&limit)||!["catalog","newest","oldest"].contains(&order){return Err("Invalid selection".into())}
 let mut items=catalog["items"].as_array().ok_or("Refresh the phone catalog")?.iter().collect::<Vec<_>>();
 if order!="catalog" {items.sort_by(|a,b|match(a["date"].as_f64(),b["date"].as_f64()){
 (Some(a),Some(b))=>if order=="newest"{b.total_cmp(&a)}else{a.total_cmp(&b)},
 (Some(_),None)=>std::cmp::Ordering::Less,(None,Some(_))=>std::cmp::Ordering::Greater,_=>std::cmp::Ordering::Equal});}
 if limit>0{items.truncate(limit as usize);}
 Ok(items.into_iter().cloned().collect())
}
fn selection(catalog:&Value,limit:u32,order:&str)->Result<(u64,u64),String>{
 let items=ordered_items(catalog,limit,order)?;
 let mut bytes=0u64;let mut largest=0u64;
 for item in items {let n=item["bytes"].as_u64().unwrap_or(0);bytes=bytes.checked_add(n).ok_or("Selection too large")?;largest=largest.max(n);}
 // Space for all selected media, an extra file during publication, and metadata headroom.
 let required=bytes.checked_add(largest).and_then(|n|n.checked_add(bytes/20)).and_then(|n|n.checked_add(64*1024*1024)).ok_or("Selection too large")?;
 Ok((bytes,required))
}
fn storage(root:&Path)->Result<Value,String>{
 let output=Command::new(helper()?).arg("storage").arg(root).output().map_err(err)?;
 let value:Value=serde_json::from_slice(&output.stdout).map_err(err)?;
 if !output.status.success(){return Err(value["error"].as_str().unwrap_or("Cannot inspect drive").into())}
 Ok(value)
}
#[tauri::command]
async fn inspect_destination(app:AppHandle,destination:String,device:String,limit:u32,order:String,only_missing:bool)->Result<Value,String>{
 tauri::async_runtime::spawn_blocking(move||{
 let busy=app.state::<Busy>();let _g=acquire(&busy)?;
 let root=destination_root(&destination)?;
 let phone=app.state::<Phone>();let current=phone.0.lock().map_err(err)?;
 let catalog=current.as_ref().and_then(|s|s.catalog.as_ref()).ok_or("Detect the iPhone again")?;
 if catalog["device"].as_str()!=Some(device.as_str()){return Err("Phone changed; detect again".into())}
 let (filtered,skipped)=if only_missing{incremental::missing(catalog,&root)?}else{(catalog.clone(),vec![])};
 let items=ordered_items(&filtered,limit,&order)?;
 let (bytes,required)=selection(&filtered,limit,&order)?;let info=storage(&root)?;
 Ok(json!({"folder":root,"freeBytes":info["freeBytes"],"writable":info["writable"],"selectedBytes":bytes,"requiredBytes":required,"items":items,"skipped":skipped.len(),"missingCount":filtered["items"].as_array().map_or(0,|a|a.len())}))
 }).await.map_err(err)?
}
#[tauri::command]
fn stop_backup(app:AppHandle)->Result<(),String>{
 if !app.state::<Busy>().0.load(Ordering::SeqCst){return Err("No operation is running".into())}
 let control=app.state::<Control>();let slot=control.0.lock().map_err(err)?;
 let input=slot.as_ref().ok_or("No connected phone")?;let mut input=input.lock().map_err(err)?;
 input.write_all(b"{\"command\":\"stop\"}\n").map_err(err)?;input.flush().map_err(err)
}
#[tauri::command]
fn open_destination(destination:String)->Result<(),String>{
 let root=destination_root(&destination)?;
 Command::new("/usr/bin/open").arg(root).spawn().map_err(err)?;Ok(())
}
#[tauri::command]
async fn backup_phone(app:AppHandle,destination:String,device:String,limit:u32,order:String,only_missing:bool)->Result<Summary,String>{
 tauri::async_runtime::spawn_blocking(move||{
 let busy=app.state::<Busy>();let _g=acquire(&busy)?;
 if ![0,10,50,100].contains(&limit){return Err("Invalid batch size".into())}
 let root=destination_root(&destination)?;
 let phone=app.state::<Phone>();let mut current=phone.0.lock().map_err(err)?;
 let catalog=current.as_ref().and_then(|s|s.catalog.as_ref()).ok_or("Detect iPhone before exporting")?;
 if catalog["device"].as_str()!=Some(device.as_str()){return Err("Phone changed; detect again".into())}
 let (filtered,skipped)=if only_missing{incremental::missing(catalog,&root)?}else{(catalog.clone(),vec![])};
 let selected=ordered_items(&filtered,limit,&order)?;
 let ids=selected.iter().map(|v|v["id"].as_u64().ok_or("Missing catalog ID".to_string())).collect::<Result<Vec<_>,_>>()?;
 let (_,required)=selection(&filtered,limit,&order)?;let info=storage(&root)?;
 if info["writable"]!=true {return Err("The selected folder is not writable".into())}
 if info["freeBytes"].as_u64().unwrap_or(0)<required{return Err("Not enough free space for this selection and temporary copies".into())}
 let run_id=uuid::Uuid::new_v4();
 let staging=root.join(format!(".iphone-export-partial-{run_id}"));fs::create_dir(&staging).map_err(err)?;
 let report_path=root.join(format!("iPhone-Export-{run_id}.jsonl"));
 let mut report=OpenOptions::new().create_new(true).write(true).open(&report_path).map_err(err)?;
 append(&mut report,&json!({"type":"start","version":3,"device":device,"requested_limit":limit,"order":order,"only_missing":only_missing,"catalog_count":catalog["count"],"verification":"reported size and destination SHA-256, not source checksum"}))?;
 for record in &skipped{append(&mut report,record)?;}
 let mut verified=0;let mut failed=0;let mut planned=None;let mut ended=false;let mut stopped=false;let mut saved_bytes=0u64;
 let transfer=match current.as_mut(){None=>Err("Detect iPhone before exporting.".into()),Some(session)=>session.backup(&staging,&device,0,"catalog",&ids,|v|{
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
 Ok(item)=>{verified+=1;saved_bytes+=item.bytes;json!({"type":"file_result","status":"verified_size_and_hash","index":index,"name":name,"source_date":selected.get(index as usize).map(|v|v["date"].clone()),"bytes":item.bytes,"sha256":item.sha256,"relative_path":item.filename,"message":format!("Size checked and hashed: {name}")})},
 Err(e)=>{failed+=1;json!({"type":"file_result","status":"failed","index":index,"name":name,"message":format!("{name}: {e}")})}
 };append(&mut report,&record)?;send(&app,&record);
 },
 Some("done")=>{ended=true;stopped=v["stopped"].as_bool().unwrap_or(false);},_=>{}
 } Ok(())
 })};
 if transfer.is_err(){*current=None;}
 let complete=transfer.is_ok()&&ended&&!stopped&&planned.is_some_and(|n|n==verified+failed);
 if let Err(e)=transfer{append(&mut report,&json!({"type":"error","message":e}))?;send(&app,&json!({"type":"error","message":e}));}
 append(&mut report,&json!({"type":"summary","verified":verified,"failed":failed,"complete":complete,"stopped":stopped,"bytes":saved_bytes,"planned":planned,"skipped":skipped.len()}))?;
 let _=fs::remove_dir(&staging);
 Ok(Summary{folder:root.display().to_string(),verified,failed,complete,stopped,bytes:saved_bytes,report:report_path.display().to_string(),skipped:skipped.len() as u64})
 }).await.map_err(err)?
}
fn main(){
 tauri::Builder::default().manage(Busy(AtomicBool::new(false))).manage(Phone::default()).manage(Control::default()).plugin(tauri_plugin_dialog::init())
 .invoke_handler(tauri::generate_handler![scan_phone,backup_phone,inspect_destination,stop_backup,open_destination])
 .on_window_event(|window,event|{if let tauri::WindowEvent::CloseRequested{api,..}=event{if window.state::<Busy>().0.load(Ordering::SeqCst){api.prevent_close();}else if let Ok(mut session)=window.state::<Phone>().0.lock(){*session=None;}}})
 .run(tauri::generate_context!()).expect("unable to start desktop application");
}
#[cfg(test)]
mod tests {
 use super::*;
 #[test]
 fn preflight_uses_the_ordered_batch_and_budgets_temporary_space(){
  let items=(0..12).map(|i|json!({"id":i,"date":i,"bytes":i+1})).collect::<Vec<_>>();
  let catalog=json!({"items":items});
  assert_eq!(selection(&catalog,10,"newest").unwrap(),(75,75+12+3+64*1024*1024));
  assert_eq!(selection(&catalog,10,"oldest").unwrap().0,55);
  assert_eq!(selection(&catalog,0,"newest").unwrap().0,78);
  assert!(selection(&catalog,11,"newest").is_err());
  assert!(selection(&catalog,10,"invalid").is_err());
 }
 #[test]
 fn preflight_keeps_unknown_dates_last_and_ties_in_catalog_order(){
  let mut items=vec![json!({"date":null,"bytes":1000})];
  items.extend((0..11).map(|i|json!({"date":100,"bytes":i+1})));
  let catalog=json!({"items":items});
  assert_eq!(selection(&catalog,10,"newest").unwrap().0,55);
  assert_eq!(selection(&catalog,10,"oldest").unwrap().0,55);
  assert_eq!(selection(&catalog,10,"catalog").unwrap().0,1045);
 }
}
