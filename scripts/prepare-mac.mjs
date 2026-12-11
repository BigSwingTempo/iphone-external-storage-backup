import {mkdirSync} from 'node:fs';
import {execFileSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import path from 'node:path';
if(process.platform!=='darwin')throw Error('This hardware prototype currently requires macOS.');
const root=fileURLToPath(new URL('../',import.meta.url));
const arch=process.arch==='arm64'?'aarch64':'x86_64';
const out=path.join(root,'src-tauri/binaries');
mkdirSync(out,{recursive:true});
const binary=path.join(out,'iphone-source-'+arch+'-apple-darwin');
execFileSync('xcrun',['clang','-fobjc-arc','-mmacosx-version-min=13.0','-framework','Foundation','-framework','AppKit','-framework','ImageCaptureCore','-Wl,-sectcreate,__TEXT,__info_plist,'+path.join(root,'native/macos/helper-info.plist'),path.join(root,'native/macos/iphone-source.m'),'-o',binary],{stdio:'inherit'});
execFileSync('codesign',['--force','--sign','-',binary],{stdio:'inherit'});

execFileSync('npm',['run','tauri','--','icon','app-icon.svg'],{cwd:root,stdio:'inherit'});
