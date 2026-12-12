//! Platform-independent validation and publish. The source adapter owns acquisition.
use std::{fs::{self,File},io::{self,Read},path::{Path,Component}};
use sha2::{Sha256,Digest};
#[derive(Debug)]
pub struct Verified {pub bytes:u64,pub sha256:String,pub filename:String}
fn invalid(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s)}

// AppleDouble v2 stores macOS metadata separately from the media's data fork
// on filesystems such as exFAT. See RFC 1740, appendices A and B.
fn validate_appledouble(path:&Path)->io::Result<()> {
 let meta=fs::symlink_metadata(path)?;
 if !meta.is_file(){return Err(invalid("Metadata companion is not a regular file"))}
 let mut file=File::open(path)?;
 let mut header=[0u8;26];file.read_exact(&mut header)?;
 let u32be=|b:&[u8]|u32::from_be_bytes(b.try_into().unwrap());
 if u32be(&header[..4])!=0x00051607||u32be(&header[4..8])!=0x00020000 {
  return Err(invalid("Invalid AppleDouble metadata header"))
 }
 let count=u16::from_be_bytes([header[24],header[25]]) as usize;
 let table_end=26+count as u64*12;
 if count==0||table_end>meta.len(){return Err(invalid("Invalid AppleDouble entry table"))}
 let mut ids=std::collections::HashSet::new();
 let mut ranges=Vec::with_capacity(count);
 for _ in 0..count {
  let mut entry=[0u8;12];file.read_exact(&mut entry)?;
  let id=u32be(&entry[..4]);
  let offset=u32be(&entry[4..8]) as u64;
  let length=u32be(&entry[8..12]) as u64;
  // AppleDouble must never contain a data-fork entry (ID 1).
  if id<2||!ids.insert(id)||offset<table_end||offset+length>meta.len() {
   return Err(invalid("Invalid AppleDouble metadata entry"))
  }
  if length>0 {ranges.push((offset,offset+length));}
 }
 ranges.sort_unstable();
 if ranges.windows(2).any(|r|r[0].1>r[1].0){return Err(invalid("Overlapping AppleDouble metadata entries"))}
 Ok(())
}

fn validate_staging_contents(staged:&Path,name:&str)->io::Result<()> {
 let companion=format!("._{name}");
 for entry in fs::read_dir(staged)? {
  let entry=entry?;
  if entry.file_name()==name {continue}
  if entry.file_name()!=companion.as_str(){return Err(invalid("Unexpected companion files in staging"))}
  validate_appledouble(&entry.path())?;
 }
 Ok(())
}
// Prefer atomic no-replace rename. Some mounted filesystems (including this
// exFAT SSD) reject RENAME_EXCL; use an exclusive, verified copy there.
fn copy_new(source:&Path,destination:&Path)->io::Result<()> {
 let mut input=File::open(source)?;
 let meta=input.metadata()?;
 let mut output=fs::OpenOptions::new().read(true).write(true).create_new(true).open(destination)?;
 let result=(|| {
  let mut expected=Sha256::new();let mut buf=vec![0u8;1024*1024];let mut total=0u64;
  loop {
   let n=input.read(&mut buf)?;if n==0{break}
   std::io::Write::write_all(&mut output,&buf[..n])?;
   expected.update(&buf[..n]);total+=n as u64;
  }
  if total!=meta.len(){return Err(invalid("File changed during publication"))}
  output.sync_all()?;
  std::io::Seek::rewind(&mut output)?;
  let mut actual=Sha256::new();
  loop{let n=output.read(&mut buf)?;if n==0{break}actual.update(&buf[..n]);}
  if actual.finalize()!=expected.finalize(){return Err(invalid("Published file checksum mismatch"))}
  if let Ok(modified)=meta.modified(){output.set_times(fs::FileTimes::new().set_modified(modified))?;}
  output.sync_all()?;
  Ok(())
 })();
 drop(output);drop(input);
 if let Err(e)=result {
  // This path was exclusively created by this attempt. Keep the source.
  let _=fs::remove_file(destination);return Err(e)
 }
 fs::remove_file(source)
}
#[cfg(target_os="macos")]
fn move_new(source:&Path,destination:&Path)->io::Result<()> {
 use std::{ffi::CString,os::unix::ffi::OsStrExt};
 extern "C" {fn renamex_np(from:*const std::ffi::c_char,to:*const std::ffi::c_char,flags:u32)->i32;}
 let from=CString::new(source.as_os_str().as_bytes()).map_err(|_|invalid("Invalid path"))?;
 let to=CString::new(destination.as_os_str().as_bytes()).map_err(|_|invalid("Invalid path"))?;
 if unsafe{renamex_np(from.as_ptr(),to.as_ptr(),0x00000004)}==0 {return Ok(())}
 let error=io::Error::last_os_error();
 // ENOTSUP=45, EOPNOTSUPP=102, EXDEV=18 on macOS. Do not fall back
 // for permission errors, collisions, or unrelated I/O failures.
 if matches!(error.raw_os_error(),Some(45|102|18)){copy_new(source,destination)}else{Err(error)}
}
#[cfg(not(target_os="macos"))]
fn move_new(source:&Path,destination:&Path)->io::Result<()> {
 copy_new(source,destination)
}
fn occupied(path:&Path)->io::Result<bool>{
 match fs::symlink_metadata(path){Ok(_)=>Ok(true),Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(false),Err(e)=>Err(e)}
}
fn available_name(name:&str,number:u32)->String{
 if number==1{return name.into()}
 let path=Path::new(name);
 let stem=path.file_stem().unwrap().to_string_lossy();
 match path.extension(){Some(ext)=>format!("{stem} ({number}).{}",ext.to_string_lossy()),None=>format!("{stem} ({number})")}
}
pub fn verify_and_publish(staged:&Path,final_dir:&Path,name:&str,expected:u64)->io::Result<Verified>{
 verify_with_move(staged,final_dir,name,expected,move_new)
}
fn verify_with_move(staged:&Path,final_dir:&Path,name:&str,expected:u64,move_file:impl Fn(&Path,&Path)->io::Result<()>)->io::Result<Verified>{
 let mut parts=Path::new(name).components();
 if name.contains(['/', '\\', ':'])||!matches!(parts.next(),Some(Component::Normal(_)))||parts.next().is_some(){return Err(invalid("Unsafe filename"))}
 if expected==0{return Err(invalid("Unknown or zero source size"))}
 if fs::symlink_metadata(staged)?.file_type().is_symlink(){return Err(invalid("Unexpected staging symlink"))}
 let file=staged.join(name);
 let meta=fs::symlink_metadata(&file)?;
 if !meta.is_file()||meta.len()!=expected{return Err(invalid("Source size differs from exported file"))}
 // Preserve only this media file and its structurally validated AppleDouble
 // metadata. The size and hash below always describe the media bytes alone.
 validate_staging_contents(staged,name)?;
 let mut f=File::open(&file)?;let mut sha=Sha256::new();let mut buf=vec![0u8;1024*1024];let mut total=0;
 loop{let n=f.read(&mut buf)?;if n==0{break}sha.update(&buf[..n]);total+=n as u64;}
 if total!=expected{return Err(invalid("File changed during hashing"))}
 f.sync_all()?;drop(f);
 if !fs::metadata(final_dir)?.is_dir(){return Err(invalid("Destination is not a directory"))}
 let companion=staged.join(format!("._{name}"));
 let has_companion=occupied(&companion)?;
 for number in 1..=100_000 {
  let filename=available_name(name,number);
  let target=final_dir.join(&filename);
  let metadata_target=final_dir.join(format!("._{filename}"));
  if occupied(&target)?||occupied(&metadata_target)?{continue}
  // Publish metadata first, then the media, without replacing either path.
  // If media publication loses a race, restore metadata before trying again.
  if has_companion {
   match move_file(&companion,&metadata_target){
    Ok(())=>{},Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>continue,Err(e)=>return Err(e)
   }
  }
  match move_file(&file,&target){
   Ok(())=>{
    let _=fs::remove_dir(staged);
    return Ok(Verified{bytes:total,sha256:format!("{:x}",sha.finalize()),filename})
   },
   Err(e)=>{
    if has_companion {move_file(&metadata_target,&companion)?;}
    if e.kind()!=io::ErrorKind::AlreadyExists{return Err(e)}
   }
  }
 }
 Err(invalid("Too many files with the same name"))
}
#[cfg(test)]
mod tests{
 use super::*;
 fn metadata()->Vec<u8>{
  let mut b=vec![0;85];
  b[..4].copy_from_slice(&0x00051607u32.to_be_bytes());
  b[4..8].copy_from_slice(&0x00020000u32.to_be_bytes());
  b[24..26].copy_from_slice(&2u16.to_be_bytes());
  for (i,(id,offset,length)) in [(9u32,50u32,32u32),(2,82,3)].into_iter().enumerate(){
   let p=26+i*12;
   b[p..p+4].copy_from_slice(&id.to_be_bytes());
   b[p+4..p+8].copy_from_slice(&offset.to_be_bytes());
   b[p+8..p+12].copy_from_slice(&length.to_be_bytes());
  }
  b[82..].copy_from_slice(b"xyz");b
 }
 fn staged(root:&Path)->(PathBuf,PathBuf){
  let a=root.join("partial");let b=root.join("media");
  fs::create_dir(&a).unwrap();fs::create_dir(&b).unwrap();fs::write(a.join("IMG.JPG"),b"abc").unwrap();(a,b)
 }
 use std::path::PathBuf;
 #[test]fn preserves_metadata_without_hashing_it_as_media(){
  let root=tempfile::tempdir().unwrap();let (a,b)=staged(root.path());
  let sidecar=metadata();fs::write(a.join("._IMG.JPG"),&sidecar).unwrap();
  let r=verify_and_publish(&a,&b,"IMG.JPG",3).unwrap();
  assert_eq!(r.bytes,3);
  assert_eq!(r.sha256,"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
  assert_eq!(fs::read(b.join("._IMG.JPG")).unwrap(),sidecar);
  assert_eq!(fs::read(b.join("IMG.JPG")).unwrap(),b"abc");
 }
 #[test]fn rejects_unrelated_files_even_with_valid_metadata(){
  for extra in ["other.JPG","._other.JPG",".DS_Store"] {
   let root=tempfile::tempdir().unwrap();let (a,b)=staged(root.path());
   fs::write(a.join("._IMG.JPG"),metadata()).unwrap();fs::write(a.join(extra),metadata()).unwrap();
   assert!(verify_and_publish(&a,&b,"IMG.JPG",3).is_err());assert!(a.exists());assert_eq!(fs::read_dir(&b).unwrap().count(),0);
  }
 }
 #[test]fn rejects_invalid_metadata_and_retains_download(){
  let mut cases=vec![vec![],b"not metadata".to_vec(),metadata()[..30].to_vec()];
  for (offset,value) in [(0,0x00051600u32),(4,1),(26,1),(38,9),(30,0),(34,u32::MAX),(42,60)] {
   let mut b=metadata();b[offset..offset+4].copy_from_slice(&value.to_be_bytes());cases.push(b);
  }
  for bytes in cases {
   let root=tempfile::tempdir().unwrap();let (a,b)=staged(root.path());
   fs::write(a.join("._IMG.JPG"),&bytes).unwrap();
   assert!(verify_and_publish(&a,&b,"IMG.JPG",3).is_err());
   assert_eq!(fs::read_dir(&b).unwrap().count(),0);assert_eq!(fs::read(a.join("._IMG.JPG")).unwrap(),bytes);
  }
 }
 #[cfg(unix)]
 #[test]fn rejects_metadata_symlinks_and_directories(){
  for directory in [false,true] {
   let root=tempfile::tempdir().unwrap();let (a,b)=staged(root.path());
   let companion=a.join("._IMG.JPG");
   if directory{fs::create_dir(&companion).unwrap()}else{
    let outside=root.path().join("metadata");fs::write(&outside,metadata()).unwrap();
    std::os::unix::fs::symlink(outside,companion).unwrap();
   }
   assert!(verify_and_publish(&a,&b,"IMG.JPG",3).is_err());assert_eq!(fs::read_dir(&b).unwrap().count(),0);
  }
 }
 #[test]fn size_mismatch_keeps_staging_and_destination_unchanged(){
  let root=tempfile::tempdir().unwrap();let (a,b)=staged(root.path());
  fs::write(a.join("._IMG.JPG"),metadata()).unwrap();
  assert!(verify_and_publish(&a,&b,"IMG.JPG",4).is_err());
  assert_eq!(fs::read_dir(&b).unwrap().count(),0);assert!(a.join("IMG.JPG").exists());
 }
 #[test]fn publishes_directly_without_subfolders(){
  let root=tempfile::tempdir().unwrap();let (a,b)=staged(root.path());
  let r=verify_and_publish(&a,&b,"IMG.JPG",3).unwrap();
  assert_eq!(r.filename,"IMG.JPG");assert!(!a.exists());
  assert_eq!(fs::read(b.join("IMG.JPG")).unwrap(),b"abc");
  assert_eq!(fs::read_dir(&b).unwrap().count(),1);
 }
 #[test]fn collisions_preserve_existing_files_and_metadata(){
  let root=tempfile::tempdir().unwrap();let (a,b)=staged(root.path());
  fs::write(a.join("._IMG.JPG"),metadata()).unwrap();
  fs::write(b.join("IMG.JPG"),b"original").unwrap();
  fs::write(b.join("._IMG (2).JPG"),b"existing metadata").unwrap();
  fs::create_dir(b.join("IMG (3).JPG")).unwrap();
  let r=verify_and_publish(&a,&b,"IMG.JPG",3).unwrap();
  assert_eq!(r.filename,"IMG (4).JPG");
  assert_eq!(fs::read(b.join("IMG.JPG")).unwrap(),b"original");
  assert_eq!(fs::read(b.join("._IMG (2).JPG")).unwrap(),b"existing metadata");
  assert_eq!(fs::read(b.join("IMG (4).JPG")).unwrap(),b"abc");
  assert_eq!(fs::read(b.join("._IMG (4).JPG")).unwrap(),metadata());
 }
 #[cfg(unix)]
 #[test]fn dangling_symlink_is_a_collision(){
  let root=tempfile::tempdir().unwrap();let (a,b)=staged(root.path());
  std::os::unix::fs::symlink("missing",b.join("IMG.JPG")).unwrap();
  assert_eq!(verify_and_publish(&a,&b,"IMG.JPG",3).unwrap().filename,"IMG (2).JPG");
  assert!(fs::symlink_metadata(b.join("IMG.JPG")).unwrap().file_type().is_symlink());
 }
 #[test]fn atomic_move_never_replaces_existing_file(){
  let root=tempfile::tempdir().unwrap();let a=root.path().join("a");let b=root.path().join("b");
  fs::write(&a,b"new").unwrap();fs::write(&b,b"old").unwrap();
  assert!(move_new(&a,&b).is_err());assert_eq!(fs::read(&b).unwrap(),b"old");assert_eq!(fs::read(&a).unwrap(),b"new");
 }
 #[test]fn copy_fallback_verifies_bytes_and_preserves_existing_destinations(){
  let root=tempfile::tempdir().unwrap();let a=root.path().join("source");let b=root.path().join("target");
  let data=vec![0x5au8;2*1024*1024+17];fs::write(&a,&data).unwrap();
  copy_new(&a,&b).unwrap();assert!(!a.exists());assert_eq!(fs::read(&b).unwrap(),data);
  fs::write(&a,b"replacement").unwrap();
  assert_eq!(copy_new(&a,&b).unwrap_err().kind(),io::ErrorKind::AlreadyExists);
  assert_eq!(fs::read(&a).unwrap(),b"replacement");assert_eq!(fs::read(&b).unwrap(),data);
 }
 #[cfg(unix)]
 #[test]fn copy_fallback_does_not_follow_destination_symlink(){
  let root=tempfile::tempdir().unwrap();let a=root.path().join("source");let b=root.path().join("target");let outside=root.path().join("outside");
  fs::write(&a,b"source").unwrap();fs::write(&outside,b"keep").unwrap();
  std::os::unix::fs::symlink(&outside,&b).unwrap();
  assert!(copy_new(&a,&b).is_err());assert_eq!(fs::read(&outside).unwrap(),b"keep");assert!(a.exists());
 }
 #[test]fn copy_fallback_publishes_flat_media_and_metadata_with_collision(){
  let root=tempfile::tempdir().unwrap();let (a,b)=staged(root.path());
  fs::write(a.join("._IMG.JPG"),metadata()).unwrap();fs::write(b.join("IMG.JPG"),b"keep").unwrap();
  let result=verify_with_move(&a,&b,"IMG.JPG",3,copy_new).unwrap();
  assert_eq!(result.filename,"IMG (2).JPG");assert!(!a.exists());
  assert_eq!(fs::read(b.join("IMG.JPG")).unwrap(),b"keep");
  assert_eq!(fs::read(b.join("IMG (2).JPG")).unwrap(),b"abc");
  assert_eq!(fs::read(b.join("._IMG (2).JPG")).unwrap(),metadata());
 }
 #[test]fn rejects_traversal(){assert!(verify_and_publish(Path::new("."),Path::new("elsewhere"),"../IMG",1).is_err());}
}
