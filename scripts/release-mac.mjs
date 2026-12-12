// Maintainer-only release preparation. Never publishes or launches the app.
import {spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {createReadStream} from 'node:fs';
import {mkdir, readdir, readFile, writeFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import path from 'node:path';

const root = fileURLToPath(new URL('../', import.meta.url));
function run(command, args, env = process.env) {
  const result = spawnSync(command, args, {cwd: root, env, stdio: 'inherit'});
  // Do not include command arguments: notarization arguments contain credentials.
  if (result.error || result.status !== 0) throw new Error(`${command} failed; release preparation stopped.`);
}

async function main() {
  if (process.platform !== 'darwin') throw new Error('Release preparation requires macOS.');
  if (!['arm64', 'x64'].includes(process.arch)) throw new Error('Unsupported Mac architecture.');
  const required = ['APPLE_SIGNING_IDENTITY', 'APPLE_ID', 'APPLE_PASSWORD', 'APPLE_TEAM_ID'];
  const missing = required.filter(key => !process.env[key]?.trim());
  if (missing.length) throw new Error(`Missing ${missing.join(', ')}. See docs/MAC_RELEASE.md. No build started.`);
  if (!process.env.APPLE_SIGNING_IDENTITY.startsWith('Developer ID Application:')) {
    throw new Error('Use a Developer ID Application signing identity, not an ad-hoc or development identity.');
  }
  if (process.env.CARGO_BUILD_TARGET) throw new Error('Unset CARGO_BUILD_TARGET; build natively on each Mac architecture.');

  const config = JSON.parse(await readFile(path.join(root, 'src-tauri/tauri.conf.json'), 'utf8'));
  // A unique output directory prevents collecting stale or unsigned artifacts and
  // avoids replacing the ordinary locally built app while it may be running.
  const target = path.join(root, 'src-tauri/target/distribution', `${Date.now()}-${process.pid}`);
  await mkdir(target, {recursive: true});
  const env = {...process.env, CARGO_TARGET_DIR: target};
  run(process.execPath, ['scripts/prepare-mac.mjs'], env);
  run('npm', ['run', 'tauri', '--', 'build', '--bundles', 'app,dmg', '--config', 'src-tauri/tauri.release.conf.json'], env);

  const app = path.join(target, 'release/bundle/macos', `${config.productName}.app`);
  run('codesign', ['--verify', '--deep', '--strict', '--verbose=2', app]);
  run('codesign', ['--verify', '--strict', '--verbose=2', path.join(app, 'Contents/MacOS/iphone-source')]);
  run('xcrun', ['stapler', 'validate', app]);
  run('spctl', ['--assess', '--type', 'execute', '--verbose=2', app]);

  const dmgFolder = path.join(target, 'release/bundle/dmg');
  const dmgs = (await readdir(dmgFolder)).filter(name => name.endsWith('.dmg'));
  if (dmgs.length !== 1) throw new Error(`Expected one DMG, found ${dmgs.length}. Nothing published.`);
  const dmg = path.join(dmgFolder, dmgs[0]);
  run('codesign', ['--force', '--timestamp', '--sign', env.APPLE_SIGNING_IDENTITY, dmg]);
  // Tauri notarizes the .app; explicitly notarize and staple its outer disk image too.
  run('xcrun', ['notarytool', 'submit', dmg, '--wait', '--apple-id', env.APPLE_ID,
    '--password', env.APPLE_PASSWORD, '--team-id', env.APPLE_TEAM_ID]);
  run('xcrun', ['stapler', 'staple', dmg]);
  run('xcrun', ['stapler', 'validate', dmg]);
  run('codesign', ['--verify', '--strict', '--verbose=2', dmg]);
  run('spctl', ['--assess', '--type', 'open', '--context', 'context:primary-signature', '--verbose=2', dmg]);

  const hash = createHash('sha256');
  for await (const chunk of createReadStream(dmg)) hash.update(chunk);
  await writeFile(path.join(dmgFolder, 'SHA256SUMS.txt'), `${hash.digest('hex')}  ${dmgs[0]}\n`);
  console.log(`Release candidate prepared: ${dmg}\nTest the downloaded installer on a clean Mac before publishing. Nothing has been uploaded to GitHub or opened.`);
}
main().catch(error => {console.error(error.message); process.exitCode = 1;});
