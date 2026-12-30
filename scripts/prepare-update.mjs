// Prepare signed Noctacord releases. The private key never enters the repository or site.
import {generateKeyPairSync, createPrivateKey, createPublicKey, sign, verify, createHash} from 'node:crypto';
import {readFileSync, writeFileSync, mkdirSync, existsSync, statSync} from 'node:fs';
import {resolve, dirname, join, basename} from 'node:path';
import {fileURLToPath} from 'node:url';
import {inflateRawSync} from 'node:zlib';
import {spawnSync} from 'node:child_process';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const publicFile = join(root, 'assets/github-update-signing.pub');
const keyFile = join(process.env.LOCALAPPDATA || '', 'Noctacord', 'Release', 'github-update-signing.dpapi');

function protect(bytes, decrypt = false) {
  if (process.platform !== 'win32' || !process.env.LOCALAPPDATA) throw Error('Signing requires Windows and LOCALAPPDATA.');
  const method = decrypt ? 'Unprotect' : 'Protect';
  const code = `$ErrorActionPreference='Stop'
    $ProgressPreference='SilentlyContinue'
    try {
      Add-Type -AssemblyName System.Security
      $b=[Convert]::FromBase64String([Console]::In.ReadToEnd())
      $r=[Security.Cryptography.ProtectedData]::${method}($b,$null,[Security.Cryptography.DataProtectionScope]::CurrentUser)
      [Console]::Out.Write([Convert]::ToBase64String($r))
    } catch {
      [Console]::Error.Write(('DPAPI HRESULT 0x{0:X8}' -f $_.Exception.GetBaseException().HResult))
      exit 1
    }`;
  const result = spawnSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-EncodedCommand', Buffer.from(code, 'utf16le').toString('base64')], {
    input: bytes.toString('base64'), encoding: 'utf8', windowsHide: true, timeout: 30000,
  });
  if (result.status !== 0 || !result.stdout.trim()) {
    const reason = result.error?.code || result.stderr?.match(/DPAPI HRESULT 0x[0-9A-F]{8}/)?.[0] || 'no data';
    throw Error(`Windows ${method} failed (${reason}). Run as the Windows user who owns the release key.`);
  }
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
  if (existsSync(keyFile)) { loadKey(); console.log('Existing GitHub release key verified.'); return; }
  if (existsSync(publicFile)) throw Error('This repository already has a GitHub release key. Restore the original signing environment.');
  const {privateKey} = generateKeyPairSync('ed25519');
  const bytes = privateKey.export({type: 'pkcs8', format: 'der'});
  try {
    mkdirSync(dirname(keyFile), {recursive: true});
    writeFileSync(keyFile, protect(bytes), {flag: 'wx'});
    writeFileSync(publicFile, publicRaw(privateKey) + '\n', {flag: 'wx'});
  } finally { bytes.fill(0); }
  loadKey();
  console.log('GitHub release key created and verified. The private key is protected by Windows DPAPI.');
}

function prepare(installer) {
  const version = readFileSync(join(root, 'Cargo.toml'), 'utf8').match(/^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"/m)?.[1];
  const name = `Noctacord-Setup-${version}.exe`;
  if (!version || basename(installer) !== name) throw Error('Installer name must match Cargo.toml version.');
  const size = statSync(installer).size;
  if (size < 24 || size > 200 * 1024 * 1024) throw Error('Installer size is invalid.');
  const bytes = readFileSync(installer);
  if (bytes.subarray(0, 2).toString() !== 'MZ' || bytes.subarray(-8).toString() !== 'RCSETUP1') throw Error('Not a packed Noctacord installer.');
  const clientName = `Noctacord-${version}.exe`;
  const client = readFileSync(join(dirname(installer), clientName));
  if (!client.includes(readFileSync(publicFile, 'utf8').trim())) throw Error('Rebuild the client with the GitHub release public key.');
  const compressed = Number(bytes.readBigUInt64LE(size - 24));
  const raw = Number(bytes.readBigUInt64LE(size - 16));
  if (compressed < 1 || compressed >= size - 24 || raw !== client.length || client.subarray(0, 2).toString() !== 'MZ' ||
      !inflateRawSync(bytes.subarray(size - 24 - compressed, size - 24), {maxOutputLength: raw}).equals(client)) {
    throw Error('Installer payload must match the standalone client.');
  }

  const hash = data => createHash('sha256').update(data).digest('hex');
  const sha256 = hash(bytes);
  const url = `https://github.com/LOX593/Noctacord/releases/download/v${version}/${name}`;
  // Preserve the exact byte format of make-update-manifest.py, including the final LF.
  const manifest = Buffer.from(JSON.stringify({
    platforms: {'windows-x86_64': {sha256, size, url}}, schema: 1, version,
  }, null, 2) + '\n');
  const key = loadKey();
  const signature = sign(null, manifest, key);
  if (!verify(null, manifest, createPublicKey(key), signature)) throw Error('Signature self-check failed.');
  const output = join(dirname(installer), `github-${version}`);
  mkdirSync(output, {recursive: true});
  writeFileSync(join(output, 'SHA256SUMS.txt'), `${hash(client)}  ${clientName}\n${sha256}  ${name}\n`);
  writeFileSync(join(output, 'latest.json'), manifest);
  writeFileSync(join(output, 'latest.json.sig'), signature.toString('base64') + '\n');
  console.log(`Signed GitHub v${version}. Attach both EXEs and all three files in ${output} before publishing.`);
}

try {
  const [command, installer, ...extra] = process.argv.slice(2);
  if (command === 'init-github-key' && !installer) initKey();
  else if (command === 'prepare' && installer && !extra.length) prepare(resolve(installer));
  else throw Error('Usage: node scripts/prepare-update.mjs init-github-key | prepare INSTALLER');
} catch (error) { console.error(error.message); process.exitCode = 1; }
