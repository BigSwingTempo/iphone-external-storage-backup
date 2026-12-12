//! Conservative metadata matching against this app's successful export reports.
use std::{collections::{HashMap,HashSet},fs,io::{BufRead,BufReader},path::{Path,Component},time::UNIX_EPOCH};
use serde_json::{Value,json};
fn safe(name:&str)->bool {let mut c=Path::new(name).components(); !name.contains(['/', '\\', ':']) && matches!(c.next(),Some(Component::Normal(_))) && c.next().is_none()}
fn date(v:&Value)->Option<i64>{v.as_f64().filter(|x|x.is_finite()).map(|x|(x/1000.0).round() as i64)}
pub fn missing(catalog:&Value,root:&Path)->Result<(Value,Vec<Value>),String>{
 let items=catalog["items"].as_array().ok_or("Refresh phone catalog")?;
 let mut records:HashMap<(String,u64),HashMap<String,Value>>=HashMap::new();
 for entry in fs::read_dir(root).map_err(|e|e.to_string())? {
  let entry=entry.map_err(|e|e.to_string())?; let name=entry.file_name().to_string_lossy().to_string();
  if !name.starts_with("iPhone-Export-")||!name.ends_with(".jsonl")||!entry.file_type().map_err(|e|e.to_string())?.is_file(){continue}
  let file=fs::File::open(entry.path()).map_err(|e|e.to_string())?;
  let mut same_device=false;
  for line in BufReader::new(file).lines(){
   let line=line.map_err(|e|e.to_string())?;
   let Ok(v)=serde_json::from_str::<Value>(&line) else {continue};
   if v["type"]=="start"{same_device=v["device"]==catalog["device"];continue}
   if !same_device||v["type"]!="file_result"||v["status"]!="verified_size_and_hash"{continue}
   let (Some(name),Some(path),Some(bytes),Some(hash))=(v["name"].as_str(),v["relative_path"].as_str(),v["bytes"].as_u64(),v["sha256"].as_str()) else {continue};
   if !safe(name)||!safe(path)||bytes==0||hash.len()!=64||!hash.bytes().all(|b|b.is_ascii_hexdigit()){continue}
   records.entry((name.to_string(),bytes)).or_default().insert(path.to_string(),v);
  }
 }
 let mut sources:HashMap<(String,u64),Vec<Option<i64>>>=HashMap::new();
 for item in items {sources.entry((item["name"].as_str().unwrap_or("").to_string(),item["bytes"].as_u64().unwrap_or(0))).or_default().push(date(&item["date"]));}
 let mut remaining=Vec::new();let mut skipped=Vec::new();let mut used=HashSet::new();
 for item in items {
  let key=(item["name"].as_str().unwrap_or("").to_string(),item["bytes"].as_u64().unwrap_or(0));
  let stamp=date(&item["date"]);
  let source_matches=sources[&key].iter().filter(|other|match(stamp,**other){(Some(a),Some(b))=>(a-b).abs()<=2,_=>false}).count();
  let mut candidates=Vec::new();
  if let (Some(stamp),Some(records))=(stamp,records.get(&key)) {
   if source_matches==1 {
    for (path,record) in records {
     let Ok(meta)=fs::symlink_metadata(root.join(path)) else {continue};
     if !meta.is_file()||meta.len()!=key.1||used.contains(path){continue}
     // Old reports lack source dates. Downloads preserved the phone's modification
     // time; only use that legacy fallback if it matches the current capture date.
     let modified=meta.modified().ok().and_then(|t|t.duration_since(UNIX_EPOCH).ok()).map(|d|d.as_secs() as i64);
     let prior=date(&record["source_date"]).or(modified);
     if prior.is_some_and(|d|(stamp-d).abs()<=2){candidates.push(path.clone());}
    }
   }
  }
  if candidates.len()==1 {
   let path=candidates.pop().unwrap();used.insert(path.clone());
   skipped.push(json!({"type":"skipped_existing","name":item["name"],"bytes":item["bytes"],"source_date":item["date"],"relative_path":path,"basis":"successful report + filename + size + date; content not rehashed"}));
  }else{remaining.push(item.clone());}
 }
 let mut filtered=catalog.clone();filtered["items"]=json!(remaining);
 Ok((filtered,skipped))
}
#[cfg(test)] mod tests {
 use super::*;
 fn setup()->(tempfile::TempDir,Value){
  let dir=tempfile::tempdir().unwrap();fs::write(dir.path().join("A (2).JPG"),b"abc").unwrap();
  let report=format!("{}\n{}\n",json!({"type":"start","device":"Phone"}),json!({"type":"file_result","status":"verified_size_and_hash","name":"A.JPG","relative_path":"A (2).JPG","bytes":3,"source_date":100000,"sha256":"a".repeat(64)}));
  fs::write(dir.path().join("iPhone-Export-test.jsonl"),report).unwrap();
  (dir,json!({"device":"Phone","items":[{"id":0,"name":"A.JPG","bytes":3,"date":100000},{"id":1,"name":"older.JPG","bytes":5,"date":1000}]}))
 }
 #[test]fn skips_recorded_copy_with_collision_suffix_and_keeps_older_missing(){let(d,c)=setup();let(r,s)=missing(&c,d.path()).unwrap();assert_eq!(s.len(),1);assert_eq!(r["items"][0]["name"],"older.JPG");}
 #[test]fn changed_size_missing_file_other_phone_and_reused_name_are_not_skipped(){
  let(d,mut c)=setup();c["items"][0]["date"]=json!(200000);assert_eq!(missing(&c,d.path()).unwrap().1.len(),0);
  c["items"][0]["date"]=json!(100000);c["device"]=json!("Other");assert_eq!(missing(&c,d.path()).unwrap().1.len(),0);
  c["device"]=json!("Phone");fs::write(d.path().join("A (2).JPG"),b"changed").unwrap();assert_eq!(missing(&c,d.path()).unwrap().1.len(),0);
  fs::remove_file(d.path().join("A (2).JPG")).unwrap();assert_eq!(missing(&c,d.path()).unwrap().1.len(),0);
 }
 #[test]fn ambiguous_source_and_unknown_dates_are_copied(){let(d,mut c)=setup();let duplicate=c["items"][0].clone();c["items"].as_array_mut().unwrap().push(duplicate);assert_eq!(missing(&c,d.path()).unwrap().1.len(),0);c["items"][0]["date"]=Value::Null;assert_eq!(missing(&c,d.path()).unwrap().0["items"][0]["name"],"A.JPG");}
 #[test]fn legacy_report_uses_preserved_timestamp_and_does_not_require_complete_run(){
  let(d,c)=setup();let path=d.path().join("iPhone-Export-test.jsonl");
  let text=fs::read_to_string(&path).unwrap().replace("\"source_date\":100000,","");fs::write(path,text).unwrap();
  let f=fs::File::options().write(true).open(d.path().join("A (2).JPG")).unwrap();f.set_times(fs::FileTimes::new().set_modified(UNIX_EPOCH+std::time::Duration::from_secs(101))).unwrap();
  assert_eq!(missing(&c,d.path()).unwrap().1.len(),1);
  f.set_times(fs::FileTimes::new().set_modified(UNIX_EPOCH+std::time::Duration::from_secs(200))).unwrap();assert!(missing(&c,d.path()).unwrap().1.is_empty());
 }
 #[cfg(unix)] #[test]fn symlinks_never_count_as_backups(){let(d,c)=setup();fs::remove_file(d.path().join("A (2).JPG")).unwrap();std::os::unix::fs::symlink("outside",d.path().join("A (2).JPG")).unwrap();assert!(missing(&c,d.path()).unwrap().1.is_empty());}
}
