//! Platform-independent validation and publish. The source adapter owns acquisition.
use std::{fs::{self,File},io::{self,Read},path::{Path,Component}};
use sha2::{Sha256,Digest};
#[derive(Debug)]
pub struct Verified {pub bytes:u64,pub sha256:String}
fn invalid(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s)}
pub fn verify_and_publish(staged:&Path,final_dir:&Path,name:&str,expected:u64)->io::Result<Verified>{
 let mut parts=Path::new(name).components();
 if name.contains(['/', '\\', ':'])||!matches!(parts.next(),Some(Component::Normal(_)))||parts.next().is_some(){return Err(invalid("Unsafe filename"))}
 if expected==0{return Err(invalid("Unknown or zero source size"))}
 if fs::symlink_metadata(staged)?.file_type().is_symlink(){return Err(invalid("Unexpected staging symlink"))}
 let file=staged.join(name);
 let meta=fs::symlink_metadata(&file)?;
 if !meta.is_file()||meta.len()!=expected{return Err(invalid("Source size differs from exported file"))}
 // This preview expects one file per request; no unverified companion files get promoted.
 if fs::read_dir(staged)?.count()!=1{return Err(invalid("Unexpected companion files in staging"))}
 let mut f=File::open(&file)?;let mut sha=Sha256::new();let mut buf=vec![0u8;1024*1024];let mut total=0;
 loop{let n=f.read(&mut buf)?;if n==0{break}sha.update(&buf[..n]);total+=n as u64;}
 if total!=expected{return Err(invalid("File changed during hashing"))}
 f.sync_all()?;drop(f);
 if final_dir.exists(){return Err(invalid("Destination already exists"))}
 fs::rename(staged,final_dir)?;
 Ok(Verified{bytes:total,sha256:format!("{:x}",sha.finalize())})
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn verifies_and_moves(){let root=tempfile::tempdir().unwrap();let a=root.path().join("partial");let b=root.path().join("media");fs::create_dir(&a).unwrap();fs::write(a.join("IMG.HEIC"),b"abc").unwrap();let r=verify_and_publish(&a,&b,"IMG.HEIC",3).unwrap();assert_eq!(r.sha256,"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");assert!(!a.exists());assert!(b.join("IMG.HEIC").exists());}
 #[test]fn rejects_short_file(){let root=tempfile::tempdir().unwrap();let a=root.path().join("partial");let b=root.path().join("media");fs::create_dir(&a).unwrap();fs::write(a.join("IMG.MOV"),b"abc").unwrap();assert!(verify_and_publish(&a,&b,"IMG.MOV",9).is_err());assert!(!b.exists());assert!(a.exists());}
 #[test]fn rejects_traversal(){assert!(verify_and_publish(Path::new("."),Path::new("elsewhere"),"../IMG",1).is_err());}
 #[test]fn no_overwrite(){let root=tempfile::tempdir().unwrap();let a=root.path().join("partial");let b=root.path().join("media");fs::create_dir(&a).unwrap();fs::create_dir(&b).unwrap();fs::write(a.join("x"),b"a").unwrap();assert!(verify_and_publish(&a,&b,"x",1).is_err());assert!(a.exists());}
}