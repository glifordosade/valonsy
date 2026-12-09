import { execFileSync, spawnSync } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'

const appDir = resolve(import.meta.dirname, '..')
const target = 'x86_64-pc-windows-gnu'
const releaseDir = join(appDir, 'target', target, 'release')
const nsisDir = join(releaseDir, 'nsis', 'x64')
const bundleNsisDir = join(releaseDir, 'bundle', 'nsis')
const bundlePortableDir = join(releaseDir, 'bundle', 'portable')
const distWinDir = join(appDir, 'dist-windows')

const pkg = JSON.parse(readFileSync(join(appDir, 'package.json'), 'utf8'))
const version = pkg.version || '1.0.0'
const setupName = `Valonsy_${version}_x64-setup.exe`
const portableFolderName = `Valonsy_${version}_x64-portable`
const portableExeName = 'Valonsy-portable.exe'
const portableZipName = `${portableFolderName}.zip`

function run(cmd, args, opts = {}) {
  execFileSync(cmd, args, { cwd: appDir, stdio: 'inherit', ...opts })
}

console.log('==> Building Valonsy for Windows x64 (setup.exe + portable)...')
rmSync(join(nsisDir, 'installer.nsi'), { force: true })
const tauriRes = spawnSync(
  'npx',
  ['tauri', 'build', '--target', target, '--bundles', 'nsis'],
  { cwd: appDir, stdio: 'inherit' }
)

const setupOutPath = join(bundleNsisDir, setupName)
if (tauriRes.status !== 0) {
  const nsiPath = join(nsisDir, 'installer.nsi')
  if (!existsSync(nsiPath)) {
    process.exit(tauriRes.status ?? 1)
  }
  console.log('==> Retrying NSIS bundle using amd64-unicode stubs...')
  const rawNsi = readFileSync(nsiPath, 'utf8')
  const patchedNsi = rawNsi
    .replace('Target x86-unicode', 'Target amd64-unicode')
    .replaceAll('Plugins/x86-unicode', 'Plugins/amd64-unicode')
  const patchedPath = join(nsisDir, 'installer-amd64.nsi')
  writeFileSync(patchedPath, patchedNsi, 'utf8')
  execFileSync('makensis', [patchedPath], { cwd: nsisDir, stdio: 'inherit' })
  mkdirSync(bundleNsisDir, { recursive: true })
  copyFileSync(join(nsisDir, 'nsis-output.exe'), setupOutPath)
}

const exeSrc = join(releaseDir, 'valonsy.exe')
const webview2Dll = join(releaseDir, 'WebView2Loader.dll')
if (!existsSync(exeSrc)) {
  throw new Error(`Missing Windows release executable: ${exeSrc}`)
}

mkdirSync(distWinDir, { recursive: true })
mkdirSync(bundlePortableDir, { recursive: true })

copyFileSync(setupOutPath, join(distWinDir, setupName))

const portableDir = join(distWinDir, portableFolderName)
rmSync(portableDir, { recursive: true, force: true })
mkdirSync(portableDir, { recursive: true })

copyFileSync(exeSrc, join(portableDir, portableExeName))
if (existsSync(webview2Dll)) {
  copyFileSync(webview2Dll, join(portableDir, 'WebView2Loader.dll'))
}
writeFileSync(
  join(portableDir, 'portable.txt'),
  'Valonsy Portable Mode\nSettings, repositories, and WebView2 data are stored in ./valonsy-data/\n',
  'utf8'
)

const zipDistPath = join(distWinDir, portableZipName)
const zipBundlePath = join(bundlePortableDir, portableZipName)
rmSync(zipDistPath, { force: true })

run('python3', [
  '-c',
  `
import os, zipfile
src = ${JSON.stringify(portableDir)}
out = ${JSON.stringify(zipDistPath)}
root_name = ${JSON.stringify(portableFolderName)}
with zipfile.ZipFile(out, 'w', compression=zipfile.ZIP_DEFLATED, compresslevel=6) as zf:
    for dirpath, _, filenames in os.walk(src):
        for fn in filenames:
            full = os.path.join(dirpath, fn)
            rel = os.path.join(root_name, os.path.relpath(full, src))
            zf.write(full, rel)
`,
])
copyFileSync(zipDistPath, zipBundlePath)

console.log(`==> Windows Setup:    ${join(distWinDir, setupName)}`)
console.log(`==> Windows Portable: ${portableDir}`)
console.log(`==> Portable ZIP:     ${zipDistPath}`)
