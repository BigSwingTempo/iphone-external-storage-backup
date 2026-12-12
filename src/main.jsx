import React, {useEffect, useMemo, useRef, useState} from 'react';
import {createRoot} from 'react-dom/client';
import {invoke} from '@tauri-apps/api/core';
import {listen} from '@tauri-apps/api/event';
import {open} from '@tauri-apps/plugin-dialog';
import './style.css';

import {selectedFiles} from './selection.js';

const bytes = n => {
  if (!Number.isFinite(n)) return '—';
  if (n < 1e6) return `${(n / 1e3).toFixed(0)} KB`;
  if (n < 1e9) return `${(n / 1e6).toFixed(1)} MB`;
  return `${(n / 1e9).toFixed(1)} GB`;
};
const duration = seconds => seconds < 60 ? `${Math.floor(seconds)} sec` : seconds < 3600 ? `${Math.floor(seconds / 60)} min` : `${Math.floor(seconds / 3600)} hr ${Math.floor(seconds % 3600 / 60)} min`;
const emptyProgress = () => ({done: 0, total: 0, verified: 0, failed: 0, bytes: 0});
const orderLabel = order => ({newest: 'Newest first', oldest: 'Oldest first', catalog: 'Phone catalog order'}[order]);

function App() {
  const [screen, setScreen] = useState('connect');
  const [scan, setScan] = useState(null);
  const [destination, setDestination] = useState('');
  const [limit, setLimit] = useState('0');
  const [order, setOrder] = useState('oldest');
  const [onlyMissing, setOnlyMissing] = useState(true);
  const [busy, setBusy] = useState(false);
  const [listening, setListening] = useState(false);
  const [phase, setPhase] = useState('Connecting to the phone service…');
  const [error, setError] = useState('');
  const [log, setLog] = useState([]);
  const [plan, setPlan] = useState(null);
  const [result, setResult] = useState(null);
  const [progress, setProgress] = useState(emptyProgress);
  const [currentFile, setCurrentFile] = useState('');
  const [elapsed, setElapsed] = useState(0);
  const [stopDialog, setStopDialog] = useState(false);
  const [stopRequested, setStopRequested] = useState(false);
  const operation = useRef(false);
  const exporting = useRef(false);
  const started = useRef(0);
  const title = useRef(null);
  const dialog = useRef(null);
  const items = useMemo(() => selectedFiles(scan, limit, order), [scan, limit, order]);
  const dated = (scan?.items || []).map(item => item.date).filter(d => d != null);
  const oldestDate = dated.length ? new Date(Math.min(...dated)).toLocaleDateString() : 'Unknown';
  const newestDate = dated.length ? new Date(Math.max(...dated)).toLocaleDateString() : 'Unknown';
  const selectedBytes = items.reduce((sum, item) => sum + item.bytes, 0);

  async function detect() {
    if (operation.current) return;
    operation.current = true; setBusy(true); setError(''); setScan(null); setPlan(null); setScreen('connect');
    setPhase('Looking for your iPhone…'); setLog([]);
    try {
      const catalog = await invoke('scan_phone');
      setScan(catalog); setPhase('Connected. File list ready.'); setScreen('setup');
    } catch (e) { setError(String(e)); setPhase('Connection needs attention.'); }
    finally { operation.current = false; setBusy(false); }
  }
  useEffect(() => {
    let disposed = false, off;
    listen('backup-event', ({payload: event}) => {
      if (disposed) return;
      if (event.message) setLog(old => [...old.slice(-149), event.message]);
      if (event.type === 'status') {
        setPhase(event.message);
        if (event.phase === 'downloading') setCurrentFile(event.name);
      }
      if (event.type === 'fatal') {
        setScan(null); setError(event.message || 'Connection lost. Detect your iPhone again.');
        setPhase('Connection needs attention.');
        // The command promise still owns the operation until verification finishes.
        if (!exporting.current) { setPlan(null); setScreen('connect'); }
      }
      if (event.type === 'error') setError(event.message);
      if (event.type === 'plan' && exporting.current) setProgress(old => ({...old, total: event.total}));
      if (event.type === 'file_result' && exporting.current) setProgress(old => {
        const verified = event.status === 'verified_size_and_hash';
        return {...old, done: old.done + 1, verified: old.verified + (verified ? 1 : 0), failed: old.failed + (verified ? 0 : 1), bytes: old.bytes + (verified ? event.bytes : 0)};
      });
      if (event.type === 'done' && exporting.current) { setCurrentFile(''); setPhase('Finishing checks and saving the report…'); }
    }).then(unlisten => {
      if (disposed) { unlisten(); return; }
      off = unlisten; setListening(true); detect();
    }).catch(e => { if (!disposed) { setError(`Cannot connect to progress updates: ${e}`); setPhase('Restart after any existing transfer has finished.'); } });
    return () => { disposed = true; off?.(); };
  }, []);
  useEffect(() => { title.current?.focus(); if (screen !== 'transfer') setStopDialog(false); }, [screen]);
  useEffect(() => {
    if (screen !== 'transfer' || !busy) return;
    const timer = setInterval(() => setElapsed((Date.now() - started.current) / 1000), 1000);
    return () => clearInterval(timer);
  }, [screen, busy]);
  useEffect(() => {
    if (stopDialog) dialog.current?.showModal(); else dialog.current?.close();
  }, [stopDialog]);

  async function choose() {
    if (operation.current) return;
    try {
      const folder = await open({directory: true, multiple: false, title: 'Choose the exact folder for your photos and videos'});
      if (typeof folder === 'string') { setDestination(folder); setPlan(null); setError(''); }
    } catch (e) { setError(String(e)); }
  }
  async function review() {
    if (operation.current || !scan || !destination || !items.length) return;
    operation.current = true; setBusy(true); setError('');
    try {
      const storage = await invoke('inspect_destination', {destination, device: scan.device, limit: Number(limit), order, onlyMissing});
      if (!storage.writable) throw new Error('This folder is not writable. Choose another folder on your external drive.');
      if (storage.freeBytes < storage.requiredBytes) throw new Error(`Not enough free space. This batch needs about ${bytes(storage.requiredBytes)}, including temporary copies and headroom.`);
      setPlan({...storage, device: scan.device, count: storage.items.length, limit, order, onlyMissing});
      setScreen('review');
    } catch (e) { setError(String(e)); }
    finally { operation.current = false; setBusy(false); }
  }
  async function backup() {
    if (operation.current || !plan || !scan || !listening) return;
    operation.current = true; exporting.current = true; setBusy(true); setError(''); setResult(null); setProgress(emptyProgress());
    setLog([]); setStopRequested(false); setCurrentFile(''); setElapsed(0); started.current = Date.now();
    setScreen('transfer'); setPhase('Rechecking the destination and preparing the export…');
    try {
      const summary = await invoke('backup_phone', {destination: plan.folder, device: plan.device, limit: Number(plan.limit), order: plan.order, onlyMissing: plan.onlyMissing});
      setResult(summary);
      setProgress(old => ({...old, done: summary.verified + summary.failed, verified: summary.verified, failed: summary.failed, bytes: summary.bytes}));
      if (!summary.complete && !summary.stopped) setScan(null);
      setScreen(summary.complete && summary.failed === 0 ? 'complete' : 'attention');
    } catch (e) { setError(String(e)); setScan(null); setScreen('attention'); }
    finally { setElapsed((Date.now() - started.current) / 1000); exporting.current = false; operation.current = false; setBusy(false); }
  }
  async function stop() {
    setStopDialog(false);
    if (!exporting.current) return;
    setStopRequested(true);
    try { await invoke('stop_backup'); }
    catch (e) { setStopRequested(false); setError(`Could not request a stop: ${e}`); }
  }
  async function reveal() {
    try { await invoke('open_destination', {destination: result?.folder || plan?.folder || destination}); }
    catch (e) { setError(String(e)); }
  }
  function another() {
    setResult(null); setPlan(null); setError(''); setProgress(emptyProgress());
    if (scan) setScreen('setup'); else detect();
  }
  const active = ['review', 'transfer', 'complete', 'attention'].includes(screen) ? plan : null;
  const finished = screen === 'complete' || screen === 'attention';
  const speed = elapsed > 0 ? progress.bytes / elapsed : 0;
  const eta = elapsed >= 30 && progress.verified >= 5 && speed > 0 && progress.failed === 0 && plan?.selectedBytes > progress.bytes ? (plan.selectedBytes - progress.bytes) / speed : null;
  const totalBytes = plan?.selectedBytes || 0;
  const savedBytes = Math.min(progress.bytes, totalBytes);
  const percent = totalBytes > 0 ? Math.floor(savedBytes / totalBytes * 100) : 0;
  const headings = {connect: 'A local copy starts here.', setup: 'Back up your photos and videos.', review: `Ready to back up ${plan?.count.toLocaleString() || 0} files.`, transfer: 'Backing up to your drive.', complete: `${result?.verified.toLocaleString() || 0} files saved to your drive.`, attention: result?.stopped ? 'Backup stopped. Saved files are kept.' : 'Your backup needs attention.'};
  const route = <section className="route" aria-label="Backup source and destination">
    <article className="endpoint"><div className="eyebrow">From your iPhone</div><h2>{active?.device || scan?.device || 'No iPhone connected'}</h2><p className={scan ? 'success-text' : ''}>{scan ? `Connected · ${scan.count.toLocaleString()} available files` : active ? 'Connection needs attention' : 'Unlock your iPhone and trust this Mac.'}</p>{screen === 'setup' && <button className="link" onClick={detect} disabled={busy}>Refresh connection</button>}</article>
    <span className="route-arrow" aria-hidden="true">→</span>
    <article className="endpoint"><div className="eyebrow">To your external storage</div><h2>{(active?.folder || destination).split('/').filter(Boolean).at(-1) || 'Choose a folder'}</h2><p className="path">{active?.folder || destination || 'Files go directly into the folder you select.'}</p>{active && <p className="small">{bytes(active.freeBytes)} free when checked</p>}{screen === 'setup' && <button className="link" onClick={choose} disabled={busy}>{destination ? 'Change folder…' : 'Choose destination…'}</button>}</article>
  </section>;
  return <div className="app-shell">
    <header className="app-header"><span className="brand">iPhone External Storage Backup</span><span className="badge">Early preview</span></header>
    <main>
      <nav aria-label="Backup steps"><ol className="steps">{['Set up', 'Review', 'Back up'].map((label, i) => <li key={label} aria-current={(screen === 'connect' || screen === 'setup' ? 0 : screen === 'review' ? 1 : 2) === i ? 'step' : undefined}>{i + 1} · {label}</li>)}</ol></nav>
      <div className="hero"><h1 ref={title} tabIndex={-1}>{headings[screen]}</h1><p>{screen === 'setup' ? 'Choose what to copy and exactly where it goes.' : screen === 'connect' ? 'Connect your iPhone and an external drive to this Mac.' : screen === 'review' ? 'Check the destination before starting.' : finished ? 'Review the result before relying on this copy.' : 'Copying and checking the selected photos and videos.'}</p></div>
      {error && <div className="alert error" role="alert">{error}</div>}
      {screen === 'connect' && <section className="panel"><h2>{busy ? 'Looking for your iPhone' : 'Connect your iPhone'}</h2><p>Unlock your phone. If prompted, choose Trust This Computer.</p><p className="status" role="status">{phase}</p><p className="small">Large libraries can take several minutes to become available.</p><details><summary>My phone is plugged in but isn’t appearing</summary><p>Use a data-capable cable. Check whether Finder recognizes the phone, then close other photo-import apps. Reconnect only when no transfer is running.</p></details><button className="primary" onClick={detect} disabled={busy || !listening}>{busy ? 'Connecting…' : 'Detect iPhone'}</button></section>}
      {['setup', 'review'].includes(screen) && route}
      {screen === 'setup' && <>
        <div className="callout"><strong>Available dates: {oldestDate} – {newestDate}</strong><p>Check this against your oldest photo. A ready USB catalog can still omit photos. If dates or counts look incomplete, unplug and reconnect the unlocked iPhone, then refresh before starting.</p></div>
        {scan?.count === 0 && <div className="alert">No media files were exposed by this phone. Check phone access and try detecting again.</div>}
        <section className="panel"><fieldset disabled={busy}><legend>What would you like to back up?</legend>
          <label className="choice"><input type="radio" name="mode" checked={limit !== '0'} onChange={() => {setLimit('10'); setPlan(null);}}/><span><strong>Try a small batch first</strong><small>Recommended for a new phone or drive.</small></span></label>
          {limit !== '0' && <div className="selection-options"><label htmlFor="limit">Files</label><select id="limit" value={limit} onChange={e => {setLimit(e.target.value); setPlan(null);}}><option value="10">10</option><option value="50">50</option><option value="100">100</option></select></div>}
          <label className="choice"><input type="radio" name="mode" checked={limit === '0'} onChange={() => {setLimit('0'); setPlan(null);}}/><span><strong>All available photos &amp; videos</strong><small>{scan?.count.toLocaleString()} files · {bytes(scan?.bytes)} · may take several hours.</small></span></label>
          <div className="selection-options"><label htmlFor="order">Order</label><select id="order" value={order} onChange={e => {setOrder(e.target.value); setPlan(null);}}><option value="newest">Newest first</option><option value="oldest">Oldest first</option><option value="catalog">Phone catalog order</option></select></div>
          <p className="small">Dates come from the phone’s catalog and may differ from Photos. Unknown dates appear last. Larger batches include the earlier files.</p>
          <label className="choice"><input type="checkbox" checked={onlyMissing} onChange={e => {setOnlyMissing(e.target.checked); setPlan(null);}}/><span><strong>Only missing files</strong><small>Compare with successful export reports in this exact folder. Match filename, size and date; keep ambiguous matches for copying. Batches apply after matching.</small></span></label><p className="small">Existing copies are matched by metadata, not rehashed. Files without this app’s reports are copied conservatively. Same-size content edits may not be detected.</p>
        </fieldset></section>
        <div className="split"><span>{items.length.toLocaleString()} files {onlyMissing ? 'before checking existing backups' : 'selected'} · {bytes(selectedBytes)}</span><span className="small">Originals stay on your phone</span></div>
        <details className="panel file-preview"><summary>Preview selected files</summary><p className="small">First {Math.min(10, items.length)} of {items.length.toLocaleString()} selected files. {onlyMissing ? 'Review will show the files left after matching the destination.' : 'Repeat exports can create duplicate copies.'}</p><ul className="file-list">{items.slice(0, 10).map(item => <li key={item.id}><span className="path">{item.name}</span><span>{item.date == null ? 'Date unavailable' : new Date(item.date).toLocaleDateString()} · {bytes(item.bytes)}</span></li>)}</ul></details>
        <div className="actions"><span className="small">Nothing is removed from your phone.</span><button className="primary" onClick={review} disabled={busy || !scan || !destination || !items.length || !listening}>{busy ? 'Checking destination…' : 'Review backup →'}</button></div>
      </>}
      {screen === 'review' && plan && <>
        <section className="panel"><h2>Your backup plan</h2><dl className="plan"><div><dt>Selection</dt><dd>{plan.count.toLocaleString()} files · {orderLabel(plan.order)}</dd></div><div><dt>Data to copy</dt><dd>{bytes(plan.selectedBytes)}</dd></div><div><dt>Drive space</dt><dd className="success-text">Enough space when checked</dd></div><div><dt>Space budget</dt><dd>{bytes(plan.requiredBytes)} including temporary copies and headroom</dd></div><div><dt>Existing filenames</dt><dd>{plan.onlyMissing ? `${plan.skipped.toLocaleString()} existing matches excluded` : 'Keep both · add a numbered suffix'}</dd></div></dl><p className="small">Files go directly into the folder above. Unmatched filename collisions keep both copies with a numbered suffix. Matching and space are checked again when you start.</p></section>
        <details className="panel"><summary>Preview this backup’s files</summary><p>{plan.count.toLocaleString()} to copy · {plan.skipped.toLocaleString()} existing matches · {plan.missingCount.toLocaleString()} unmatched in the full catalog</p><ul className="file-list">{plan.items.slice(0,10).map(item => <li key={item.id}><span>{item.name}</span><span>{item.date == null ? 'Unknown date' : new Date(item.date).toLocaleDateString()}</span></li>)}</ul>{plan.count === 0 && <p>No missing files found by this metadata comparison.</p>}</details>
        <div className="callout"><strong>Photos and videos, not a full iPhone restore backup.</strong><p>Albums, settings, and cloud-only originals may not be included. Keep originals on your phone.</p></div><div className="actions"><button onClick={() => setScreen('setup')}>Back</button><button className="primary" onClick={backup} disabled={busy || !scan || plan.count === 0}>Start backup</button></div>
      </>}
      {screen === 'transfer' && <>
        <p className="path small">{plan?.device} → {plan?.folder}</p>
        <section className="panel"><div className="split"><div><div className="eyebrow">Saved and checked</div><div className="big-number">{bytes(progress.bytes)} <span>/ {bytes(plan?.selectedBytes)}</span></div></div><span>{percent}% of data saved and checked</span></div>
          {totalBytes > 0 ? <progress value={savedBytes} max={totalBytes} aria-label="Data saved and checked"/> : <progress aria-label="Preparing the export"/>}
          <div className="split small"><span>{progress.done.toLocaleString()} of {(progress.total || plan?.count || 0).toLocaleString()} files processed · {progress.verified.toLocaleString()} saved and checked</span><span className={progress.failed ? 'error-text' : 'success-text'}>{progress.failed} failed</span></div>
          <div className="stats"><div><small>Estimated remaining</small><strong>{eta == null ? 'Calculating…' : `About ${duration(eta)}`}</strong></div><div><small>Effective average speed</small><strong>{progress.bytes > 0 ? `${bytes(speed)}/s` : 'Waiting for saved files'}</strong></div><div><small>Elapsed</small><strong>{duration(elapsed)}</strong></div></div>
          <p className="path">{currentFile ? `Copying ${currentFile}` : phase}</p><p className="small">The bar tracks bytes saved and checked, and advances after each file finishes verification. Estimates can change with file size and verification time.</p>
        </section><p role="status" className="status">{stopRequested ? 'Stop requested. Waiting for the current download and queued file checks; keep everything connected.' : phase}</p><p className="small">Keep the iPhone unlocked, the Mac awake, and the phone and drive connected.</p>
        <div className="actions"><span className="small">Completed files stay on your drive.</span><button onClick={() => setStopDialog(true)} disabled={stopRequested || !progress.total}>{stopRequested ? 'Stopping…' : 'Stop backup…'}</button></div>
      </>}
      {finished && <>
        <section className="panel"><div className="stats"><div><small>Saved and checked</small><strong>{progress.verified.toLocaleString()} files</strong></div><div><small>Data saved</small><strong>{bytes(progress.bytes)}</strong></div><div><small>Failed</small><strong className={progress.failed ? 'error-text' : ''}>{progress.failed.toLocaleString()} files</strong></div></div><p>{result?.skipped?.toLocaleString() || 0} existing matches excluded. These copies were not rehashed.</p><p className="path">{result?.folder || plan?.folder}</p>{screen === 'attention' && <p>Unattempted or unverified files are not counted as saved. Choose Only missing files on the next run to exclude recorded matches. Uncertain matches may be copied again.</p>}<details><summary>What was checked?</summary><p>Reported file size, where available, and the exported file’s SHA-256. No source checksum is available, and these checks do not prove every item in Photos was included or every media file opens correctly.</p>{result?.report && <p className="path small">Report: {result.report}</p>}</details></section>
        <div className="callout"><strong>Keep your originals.</strong><p>Open sample photos and videos from the drive before relying on this copy.</p></div><div className="actions"><button onClick={another}>{scan ? 'Set up another backup' : 'Reconnect iPhone'}</button><button className="primary" onClick={reveal}>Open backup folder</button></div>
      </>}
      <details className="activity" open={screen === 'attention'}><summary>Activity and verification details</summary><pre>{log.join('\n') || 'Waiting for device.'}</pre></details>
    </main>
    <footer><span>Photos &amp; videos · stored on your drive</span><span>No cloud · no deletion of originals</span></footer>
    <dialog ref={dialog} onCancel={() => setStopDialog(false)} onClose={() => setStopDialog(false)} aria-labelledby="stop-title"><h2 id="stop-title">Stop after the current download?</h2><p>Completed files stay saved. Any downloaded files still being checked will finish first. This version does not automatically resume.</p><div className="actions"><button autoFocus onClick={() => setStopDialog(false)}>Keep backing up</button><button onClick={stop}>Stop backup</button></div></dialog>
  </div>;
}
createRoot(document.getElementById('root')).render(<App/>);
