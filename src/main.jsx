import React, {useEffect,useState,useRef} from 'react';
import {createRoot} from 'react-dom/client';
import {invoke} from '@tauri-apps/api/core';
import {listen} from '@tauri-apps/api/event';
import {open} from '@tauri-apps/plugin-dialog';
import './style.css';

function App(){
 const [scan,setScan]=useState(null),[dest,setDest]=useState(''),[busy,setBusy]=useState(false),[limit,setLimit]=useState('10'),[log,setLog]=useState([]),[result,setResult]=useState(null),[error,setError]=useState(''),[progress,setProgress]=useState({done:0,total:0});
 const [phase,setPhase]=useState('Not connected');
 const ready=useRef(false);
 useEffect(()=>{let off,disposed=false;listen('backup-event',({payload:p})=>{
   if(p.type==='status'||p.type==='fatal')setPhase(p.message);
   if(p.type==='catalog')setPhase('Connected. File list ready for export.');
   if(p.type==='plan')setPhase('Connected. Exporting selected files…');
   if(p.type==='done')setPhase('Phone transfer finished. Verifying the exported files…');
   setLog(old=>[...old.slice(-149),p.message||p.type]);
   if(p.type==='fatal'){setScan(null);setError(p.message||'Phone disconnected. Detect iPhone again.');}
   if(p.type==='plan')setProgress({done:0,total:p.total});
   if(p.type==='file_result')setProgress(old=>({...old,done:old.done+1}));
 }).then(fn=>{if(disposed)fn();else{off=fn;ready.current=true;}});return()=>{disposed=true;off?.();ready.current=false;};},[]);
 async function run(fn){if(busy)return;setBusy(true);setError('');setLog([]);setResult(null);setProgress({done:0,total:0});try{await fn();}catch(e){setError(String(e));}finally{setBusy(false);}}
 async function detect(){setScan(null);setPhase('Looking for your iPhone…');await run(async()=>setScan(await invoke('scan_phone')));}
 async function choose(){try{const p=await open({directory:true,multiple:false,title:'Choose a folder on your external SSD'});if(typeof p==='string')setDest(p);}catch(e){setError(String(e));}}
 async function backup(){if(!ready.current||!scan||!dest||busy)return;if(limit==='0'&&!window.confirm('Export every exposed file? Keep the iPhone unlocked and the SSD connected. This can take a long time.'))return;await run(async()=>{const result=await invoke('backup_phone',{destination:dest,device:scan.device,limit:Number(limit)});setResult(result);setPhase(result.complete?'Batch finished. Phone connection retained while available.':'Connection needs attention. Check the activity log.');});}
 return <main><header><div className="eyebrow">BIG SWING TEMPO · HARDWARE PREVIEW</div><h1>iPhone External Storage Backup</h1><p>Export media directly to external storage. No accounts, no cloud, no deletion.</p></header>
 <section className="grid"><article><h2>1. Connect your iPhone</h2><p>Unlock it and trust this Mac. Disconnect other cameras.</p><button disabled={busy} onClick={detect}>{busy&&!scan?'Working…':'Detect iPhone'}</button><p role="status">{phase}</p>{scan&&<p className="good"><strong>{scan.device}</strong><br/>{scan.count.toLocaleString()} exposed files · {(scan.bytes/1e9).toFixed(2)} GB</p>}</article>
 <article><h2>2. Choose your SSD</h2><p>Photos and videos will be saved directly in the folder you choose.</p><button disabled={busy} onClick={choose}>Choose destination</button><p className="path">{dest||'No destination selected'}</p></article></section>
 <article><h2>3. Export a test batch</h2><label htmlFor="limit">Files to attempt </label><select id="limit" value={limit} disabled={busy} onChange={e=>setLimit(e.target.value)}><option value="10">10 files (recommended)</option><option value="50">50 files</option><option value="100">100 files</option><option value="0">All exposed files (experimental)</option></select>
 <p className="muted">Exports the first selected number of files in the phone’s catalog order, which is not sorted by date or filename. Larger batches include the same earlier files.</p>
 <button className="primary" disabled={busy||!scan||!dest||scan.count===0} onClick={backup}>Start export</button>
 <p className="muted">Files go directly into your selected folder. Existing names get a numbered suffix; nothing is overwritten. This preview is not an incremental backup or a complete Photos library archive. Never delete originals based on this result.</p>
 {progress.total>0&&<><progress value={progress.done} max={progress.total}/><p>{progress.done} / {progress.total} files processed</p></>}
 {error&&<p role="alert" className="error">{error}</p>}
 {result&&<div className={result.failed||!result.complete?'error':'good'}><strong>{result.complete&&!result.failed?'Selected batch exported':'Export incomplete — inspect report'}</strong><p>{result.verified} size-checked and hashed · {result.failed} failed</p><p className="path">{result.folder}</p></div>}
 </article><article><h2>Activity</h2><pre aria-live="polite">{log.join('\n')||'Waiting for device.'}</pre></article></main>;
}
createRoot(document.getElementById('root')).render(<App/>);