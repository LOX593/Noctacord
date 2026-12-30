// Prepare signed Noctacord releases. The private key never enters the repository or site.
import {generateKeyPairSync, createPrivateKey, createPublicKey, sign, verify, createHash} from 'node:crypto';
import {readFileSync, writeFileSync, mkdirSync, existsSync, copyFileSync, statSync} from 'node:fs';
import {resolve, dirname, join, basename} from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const publicFile = join(root, 'assets/update-signing.pub');
const keyFile = join(process.env.LOCALAPPDATA || '', 'Noctacord', 'Release', 'update-signing.dpapi');

function protect(bytes, decrypt = false) {
  if (process.platform !== 'win32' || !process.env.LOCALAPPDATA) throw Error('Signing requires Windows and LOCALAPPDATA.');
  const method = decrypt ? 'Unprotect' : 'Protect';
  const code = `Add-Type -AssemblyName System.Security; $b=[Convert]::FromBase64String([Console]::In.ReadToEnd()); $r=[Security.Cryptography.ProtectedData]::${method}($b,$null,[Security.Cryptography.DataProtectionScope]::CurrentUser); [Console]::Out.Write([Convert]::ToBase64String($r))`;
  const result = spawnSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-EncodedCommand', Buffer.from(code, 'utf16le').toString('base64')], {
    input: bytes.toString('base64'), encoding: 'utf8', windowsHide: true, timeout: 30000,
  });
  if (result.status !== 0 || !result.stdout.trim()) throw Error('Windows could not protect/unprotect the signing key.');
  return Buffer.from(result.stdout.trim(), 'base64');
}

function publicRaw(key) {
  return createPublicKey(key).export({type: 'spki', format: 'der'}).subarray(-32).toString('base64');
}

function loadKey() {
  const bytes = protect(readFileSync(keyFile), true);
  try {
    const key = createPrivateKey({key: bytes, type: 'pkcs8', format: 'der'});
    if (publicRaw(key) !== readFileSync(publicFile, 'utf8').trim()) throw Error('Signing key does not match the app public key.');
    return key;
  } finally { bytes.fill(0); }
}

function initKey() {
  if (existsSync(keyFile)) { loadKey(); console.log('Existing Noctacord signing key verified.'); return; }
  const {privateKey} = generateKeyPairSync('ed25519');
  const bytes = privateKey.export({type: 'pkcs8', format: 'der'});
  try {
    mkdirSync(dirname(keyFile), {recursive: true});
    writeFileSync(keyFile, protect(bytes), {flag: 'wx'});
    writeFileSync(publicFile, publicRaw(privateKey) + '\n');
  } finally { bytes.fill(0); }
  console.log('Noctacord key created. Private key is protected by Windows DPAPI:', keyFile);
}

function prepare(installer, publicDir) {
  const version = readFileSync(join(root, 'Cargo.toml'), 'utf8').match(/^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"/m)?.[1];
  const name = `Noctacord-Setup-${version}.exe`;
  if (!version || basename(installer) !== name) throw Error('Installer name must match Cargo.toml version.');
  const size = statSync(installer).size;
  if (size < 24 || size > 200 * 1024 * 1024) throw Error('Installer size is invalid.');
  const bytes = readFileSync(installer);
  if (bytes.subarray(0, 2).toString() !== 'MZ' || bytes.subarray(-8).toString() !== 'RCSETUP1') throw Error('Not a packed Noctacord installer.');
  const key = loadKey();
  const manifest = Buffer.from(JSON.stringify({schema: 1, version, platforms: {'windows-x86_64': {
    url: `https://gothcity.fun/updates/${version}/${name}`, sha256: createHash('sha256').update(bytes).digest('hex'), size,
  }}}, null, 2) + '\n');
  const signature = sign(null, manifest, key);
  if (!verify(null, manifest, createPublicKey(key), signature)) throw Error('Signature self-check failed.');
  const updates = join(resolve(publicDir), 'updates');
  const htmlFile = join(resolve(publicDir), 'index.html');
  const jsFile = join(resolve(publicDir), 'landing-0.1.43.js');
  let html, js;
  if (existsSync(htmlFile) && existsSync(jsFile)) {
    html = readFileSync(htmlFile, 'utf8')
      .replace(/(?:downloads|updates\/[0-9]+\.[0-9]+\.[0-9]+)\/Noctacord-Setup-[0-9]+\.[0-9]+\.[0-9]+\.exe/g, `updates/${version}/${name}`)
      .replace(/v[0-9]+\.[0-9]+\.[0-9]+/g, `v${version}`)
      .replace(/src="landing-0\.1\.43\.js(?:\?v=[^"]*)?"/g, `src="landing-0.1.43.js?v=${version}"`);
    js = readFileSync(jsFile, 'utf8');
    if (!/if \(blob.size !== [0-9]+\)/.test(js)) throw Error('Website download size check changed; update the release script first.');
    js = js.replace(/if \(blob.size !== [0-9]+\)/, `if (blob.size !== ${size})`);
  }
  mkdirSync(join(updates, version), {recursive: true});
  copyFileSync(installer, join(updates, version, name));
  writeFileSync(join(updates, version, 'SHA256SUMS'), `${createHash('sha256').update(bytes).digest('hex')}  ${name}\n`);
  writeFileSync(join(updates, 'latest.json'), manifest);
  writeFileSync(join(updates, 'latest.json.sig'), signature.toString('base64') + '\n');
  if (html !== undefined) { writeFileSync(htmlFile, html); writeFileSync(jsFile, js); }
  console.log(`Prepared signed Noctacord ${version}: ${size} bytes. Publish the site atomically.`);
}

try {
  const [command, installer, publicDir] = process.argv.slice(2);
  if (command === 'init-key') initKey();
  else if (command === 'prepare' && installer && publicDir) prepare(resolve(installer), publicDir);
  else throw Error('Usage: node scripts/prepare-update.mjs init-key | prepare INSTALLER SITE_PUBLIC_DIRECTORY');
} catch (error) { console.error(error.message); process.exitCode = 1; }
