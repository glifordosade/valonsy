# GitHub Desktop Reference Mechanics (v3.7.1)

Extracted in Deep mode via Ghidra pseudocode from `/home/glifordosade/Downloads/GitHubDesktopSetup-x64.exe` (Squirrel.Windows PE installer, 32-bit x86), embedded native addon `keytar.node` (64-bit PE N-API module), and the embedded Electron payload (`GitHubDesktop-3.7.1-full.nupkg` -> `lib/net45/resources/app/`).

## 1. Decompiled Native Installer Mechanics (`GitHubDesktopSetup-x64.exe`)
- **Entry & CRT bootstrap** (`0x40ab5c` -> `0x40a9e0` -> `0x407326`):
  - `entry` (`0x40ab5c`) initializes security cookies and calls CRT entry `FUN_0040a9e0` (`0x40a9e0`), which initializes CRT/atexit handlers, reads `GetShowWindowMode` (`& 0xffff`) and wide command line, and invokes `wWinMain` (`FUN_00407326` at `0x407326`).
- **Installer entry, CLI flags & UAC de-elevation** (`0x407326`, `0x4023d9`, `0x4062d8`, `0x40653a`):
  - Calls `SetDefaultDllDirectories(0x800)` (`LOAD_LIBRARY_SEARCH_DEFAULT_DIRS`) both directly and dynamically from `kernel32.dll`.
  - Parses `--checkInstall`: calls `FUN_004023d9` (`0x4023d9`), which resolves `SHGetFolderPathW(0x1c)` / `SHGetFolderPathW(0x23)` + `GetUserNameW` (`0x200` buffer), and appends `" --silent"`.
  - Initializes COM (`CoInitialize(0)`) and Common Controls (`dwSize = 8`, `dwICC = 0x404`).
  - Parses `--rerunningWithoutUAC` and checks token elevation via `FUN_004062d8` (`0x4062d8`, `OpenProcessToken` + `GetTokenInformation(TokenElevationType)`). If elevated without `--rerunningWithoutUAC`, appends `" --rerunningWithoutUAC"` and spawns a non-elevated instance via Shell COM dispatch `FUN_0040653a` (`0x40653a`).
- **OS & .NET prerequisite verification** (`0x402304`, `0x40115f`, `0x4011f4`, `0x4012ec`, `0x401773`, `0x401847`):
  - `FUN_00402304` (`0x402304`): calls `VerifyVersionInfoW` with `dwOSVersionInfoSize = 0x11c`, mask `0x23`, `dwMajorVersion = 6`, `dwMinorVersion = 0` (Windows Vista or later).
  - `FUN_0040115f` (`0x40115f`): opens `HKLM\SOFTWARE\Microsoft\NET Framework Setup\NDP\v4\Full`, reads DWORD `"Release"`, and compares against `FUN_004011f4` (`0x4011f4`) version map (`1..9` -> `0x5c733`, `0x5cbf5`, `0x6004f`, `0x6040e`, `0x60632`, `0x707fe`, `0x709fc`, `0x70bf0`, `0x80ea8`; default `0x5c615`).
  - `FUN_004012ec` (`0x4012ec`): downloads `NDP*.exe` via `URLDownloadToFileW` into `GetTempPathW` (`0x104`), executes `/passive /norestart /showrmui` (or `/q /norestart` silently) via `ShellExecuteExW`, waits `0xffffffff`, and treats exit codes `0x669` (`1641`) and `0xbc2` (`3010`) as reboot required (`FUN_00401773` at `0x401773`).
  - `FUN_00401847` (`0x401847`): registers reboot-resume in `HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce\SquirrelInstall` (`0x104` WCHAR path).
- **Squirrel payload extraction & launch** (`0x406702`, `0x4060da`, `0x405758`, `0x406221`):
  - `FUN_00406702` (`0x406702`): temp path buffer limit `0x104` (`260`) WCHARs; checks `SQUIRREL_TEMP` (rejecting UNC paths via `PathIsUNCW`), else `SHGetFolderPathW` `0x1c` (`CSIDL_LOCAL_APPDATA`) or `0x23` (`CSIDL_COMMON_APPDATA`) + `GetUserNameW`, appends `\SquirrelTemp` and `%s\SquirrelSetup.log`.
  - Loads PE resource ID `0x83` (`131`), type `"DATA"` (`288,649,169` bytes), requiring size `> 0xff` (`255`) bytes.
  - Initializes ZIP reader state (`0x44c` bytes in `FUN_004060da` at `0x4060da`) and iterates entries via `FUN_00405758` (`0x405758`): converts entry names with `MultiByteToWideChar(0xfde9)` (UTF-8), strips drive prefixes (`?:`), leading `/` / `\`, and path-traversal tokens (`\..\`, `\../`, `/../`, `/..\`), converts DOS date `(wYear >> 9) + 0x7bc` + optional NTFS timestamps `* 10000000 + 0x19db1ded53e8000`.
  - Executes `"%s\Update.exe" --install . %s` (`dwFlags = 1`, `wShowWindow = 5`, timeout `0xffffffff` ms) and deletes extracted temp files afterward.
  - `FUN_00406221` (`0x406221`): displays a `100`-byte TaskDialog (`"Installation has failed"`) with `"Open Setup Log"` (ID `1`) and `"Close"` (ID `2`).

## 2. Decompiled Native Credential Addon (`resources/app/keytar.node`)
- **N-API module registration** (`0x18000f8d0`): exports `getPassword` (`0x18000f270`), `setPassword` (`0x18000fcd0`), `deletePassword` (`0x18000e570`), `findPassword` (`0x18000ef20`), and `findCredentials` (`0x18000ebd0`).
- **Parameter & credential record validation** (`0x18000f270`, `0x18000fcd0`): enforces JS string type (`valuetype == 4`) on `service`, `username`, and `password`, throwing TypeError `"Parameter 'service' must be a string"` / `'username'` / `'password'` and allocating `0xf0`-byte / `0xe8`-byte async work requests.
- **Credential enumeration** (`0x1800111b0`): calls `CredEnumerateW`, treats `GetLastError() == 0x490` (`ERROR_NOT_FOUND`) as empty result (`status = 2`), converts wide target/account strings using `WideCharToMultiByte(0xfde9, ...)` (UTF-8), and appends `0x40`-byte credential records before `CredFree`.
- **Result array projection** (`0x18000c8e0`): opens a `napi_handle_scope`, iterates records at `0x40`-byte stride, builds JS objects `{ account, password }`, and resolves the deferred promise via `napi_resolve_deferred`.

## 2b. Decompiled Native Notifications Addon (`resources/app/desktop-notifications.node`)
- **N-API module registration** (`0x180004c89` / `FUN_180004c20`): registers `initializeNotifications`, `terminateNotifications`, `showNotification`, `closeNotification`, `getNotificationsPermission`, and `requestNotificationsPermission`.
- **Toast dispatch** (`0x180003970` / `FUN_180003970`): requires `>= 3` string arguments (`id`, `title`, `body`, plus optional 4th argument), allocates a `0xe0` (`224`)-byte notification object, returns a JS Promise via `napi_create_promise`, and rejects with `hresult` (`napi_create_double`) on `iVar4 < 0`.

## 2c. Decompiled Native CLI Argv Addon (`resources/app/windows-argv-parser.node`)
- **N-API binding** (`0x180002530` / `FUN_180002530`): registers `parseCommandLineArgv` via `napi_create_function` + `napi_set_named_property`.
- **Argument tokenization** (`0x180001e30` / `FUN_180001e30`): validates `argc != NULL`, allocates `(strlen + 2) * 2` UTF-16 scratch via `_calloc_base`, invokes `CommandLineToArgvW`, and emits `*argc` 8-byte string pointers freed on failure.

## 2d. Decompiled Git Askpass & Credential Trampolines (`desktop-askpass-trampoline.exe`, `git-credential-desktop.exe`)
- **ASKPASS & Credential Helper IPC** (`0x1400010c0` in `desktop-askpass-trampoline.exe`; `0x140001127` in `git-credential-desktop.exe`):
  - Reads `DESKTOP_PORT` env var, connects over TCP loopback `127.0.0.1` (`Ordinal_4`), sends count string (`0x21`-byte buffer), argv items, filtered `DESKTOP_TRAMPOLINE_IDENTIFIER=ASKPASS` / `CREDENTIALHELPER` + `DESKTOP_TRAMPOLINE_TOKEN`, and stdin payload up to `0x1000` (`4096`) bytes (`4112`-byte buffer `local_2078`), then reads response up to `0x1000` bytes (`local_1068`). Enforced in `app/src-rs/git.rs` (`TRAMPOLINE_MAX_PAYLOAD_BYTES = 0x1000`).

## 2e. Decompiled Squirrel Execution Stub (`GitHubDesktop_ExecutionStub.exe`)
- **Latest version launcher** (`0x40477d` -> `0x404318` -> `0x402461`, `0x40579e`): `FUN_0040477d` allocates a `0x104` (`260`)-WCHAR module path buffer, calls `FUN_00404318` to enumerate `\\app-*` subdirectories (`dwFileAttributes & 0x10` directory bit), requires directory name length `>= 4`, skips `"app-"` prefix, parses semantic versions via `FUN_00402461` starting from `"0.0.0"`, spawns the highest version via `CreateProcessW`, and waits with `WaitForInputIdle(..., 5000)` ms.

## 2f. Decompiled Sourcetree Assembly Preferences (`Sourcetree.msi` -> `Sourcetree` `3.4.8.0`)
- Managed preferences & workflow views (`SourceTree.View.Preferences.PreferencesNetwork`, `PreferencesDiff`, `PreferencesCustomActions`, `CustomActionWindow`, `PreferencesGit`, `PreferencesHg`, `RepoTabPanel`, `HostedAccountWindow`) matched by Valonsy's multi-tab repo strip, Split Staged/Unstaged & Tree View, hunk staging, conflict resolution (Mine/Theirs/Mark Resolved), Multi-Remote Manager, SSH Keys/Agent, Proxy/SSL Network settings, Process Manager, Custom Actions (`$REPO`, `$FILE`, `$SHA`, `$BRANCH`), Mercurial (`hg` Shelve/Graft/Strip), and Bitbucket/GitLab/Azure DevOps integrations.

## 2g. Decompiled Process Proxy, Env Dumper, Admin Elevation & Registry Addons
- **Process proxy IPC** (`process-proxy.exe` `FUN_140003280` at `0x140003280`):
  - Reads `PROCESS_PROXY_PORT` and enforces `port - 1 < 0xffff` (`1..65535`); connects over loopback TCP `127.0.0.1` (`Ordinal_4`), sends a `0x92` (`146`)-byte handshake frame (`"ProcessProxy_0002"` header + `PROCESS_PROXY_TOKEN` capped at `0x80` = `128` bytes), then dispatches opcodes `1` (argv forwarding), `2..6`/`9..0xb` (stdio), `7` (exit code), and `0xc` (stdin type check via `GetStdHandle(0xfffffff6)` / `GetFileType` / `PeekNamedPipe`). Port bounds `1..=65535` are enforced in `app/src-rs/system.rs::apply_network_settings` (`PROCESS_PROXY_HANDSHAKE_BYTES = 0x92`, `PROCESS_PROXY_MAX_TOKEN_BYTES = 0x80`).
- **Environment block emitter** (`printenvz.exe` `FUN_140001060` at `0x140001060`, called from `0x140001204` at `0x14000130b`): writes `"--printenvz--begin\n"`, iterates `envp` strings formatted as `"%s\0"` (`"%s%c"`), and closes with `"\n--printenvz--end\n"`.
- **Elevated spawn N-API addon** (`fs_admin.node` `FUN_18000a3d0` at `0x18000a420` -> `FUN_18000b470` at `0x18000b470`): registers `getAuthorizationForm`, `clearAuthorizationCache`, and `spawnAsAdmin`, validating command string, string-array arguments, bool flag, and callback before queuing a `0x80` (`128`)-byte async work request via `napi_queue_async_work`.
- **Windows Registry N-API addon** (`registry.node` `FUN_18000abe0` at `0x18000abe0`, `FUN_18000c720` at `0x18000c720`): calls `RegQueryInfoKeyW` + `RegEnumValueW` with `0x3fff` (`16383`)-WCHAR key buffer (`local_8048[16384]`), supporting `REG_SZ` (`1`), `REG_EXPAND_SZ` (`2`), and 4-byte `REG_DWORD` (`4`, asserting `cbData == sizeof(DWORD)`).

## 3. Window, Zoom & Layout Constants (`resources/app/main.js`, `renderer.js`, `renderer.css`)
- **Minimum / default window size** (`resources/app/main.js`): `minWidth = 960` px, `minHeight = 660` px (modal/secondary window `600 x 500`).
- **Interface Zoom Factor Ladder & Formula** (`resources/app/main.js` `Lt`, `Nt`, `Pt`):
  - Exact ladder `Lt = [0.67, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2]` (`67%`–`200%`), default `1.0` (`100%`), descending `Nt = Lt.slice().reverse()`.
  - Step rule: find `nearest = ladder.reduce((a, b) => Math.abs(b - cur) < Math.abs(a - cur) ? b : a)`, then pick first `val` strictly greater (`ZoomIn` on `Lt`) or strictly lesser (`ZoomOut` on `Nt`), fallback `nearest`. Applied directly in `app/src/composables/useAppState.ts` (`ZOOM_SCALE_STEPS` & `adjustZoom`) and `PreferencesModal.vue`.
- **Layout dimensions** (`resources/app/renderer.css`, `resources/app/renderer.js`):
  - Top toolbar height: `50` px (`--toolbar-height`)
  - Sidebar tab bar height: `29` px (`--tab-bar-height`)
  - Default sidebar width: `250` px (`sidebarWidth = Es(250)`), minimum `220` px
  - Default commit summary width: `250` px (`commitSummaryWidth = Es(250)`), minimum `100` px
  - Diff line-number column width: `50` px (`--diff-line-number-column-width`)
  - Standard button / input height: `25` px (`--button-height`), base box shadow `0 2px 7px var(--shadow-color)` (`--base-box-shadow`)

## 4. Typography & Colors (`resources/app/renderer.css`)
- Base font size: `12` px (`--font-size`), small `11` px (`--font-size-sm`), XS `9` px (`--font-size-xs`), medium `14` px (`--font-size-md`), large `28` px (`--font-size-lg`), XL `32` px (`--font-size-xl`), welcome XXL `42` px (`--font-size-xxl`).
- Classic Light tokens: `--background-color: #fff`, `--box-alt-background-color: #f6f8fa`, `--button-background: #0366d6`, `--focus-color: #0366d6`, `--accent-color: #2188ff`.
- Classic Dark tokens (`body.theme-dark`): `--text-color: #f6f8fa`, `--text-secondary-color: #959da5`, `--color-new: #28a745`, `--color-deleted: #d73a49`, `--color-modified: #dbab09`, `--color-renamed: #0366d6`, `--color-conflicted: #f66a0a`.

## 5. Authentication, Git & UI Theme Extensions (`resources/app/renderer.js`)
- API / OAuth (`resources/app/renderer.js`):
  - GitHub.com API endpoint: `"https://api.github.com"`, scopes `["repo", "user", "workflow"]` (plus `"offline_access"` when supported); Enterprise API endpoint `<host>/api/v3`.
  - OAuth timeout: `30000` ms (`3e4`).
- Commit & Diff (`resources/app/renderer.js`):
  - Recommended commit summary max length: `50` characters (`"Great commit summaries contain fewer than 50 characters"`).
  - Default diff tab size: `4` spaces, selectable `[1, 2, 3, 4, 5, 6, 8, 10, 12]`; syntax highlight worker timeout `5000` ms (`5e3`).
  - Undo commit animation timeout: `500` ms.
- Valonsy Linux Extensions (`Options -> Appearance` & Sourcetree Git Workflows):
  - UI Design (`Classic`, `Modern Bento`, `Neo-Brutalism` with selectable `Rounded` vs `Sharp / Siku` section corners and enhanced dark-mode borders/offset shadows) selectable alongside Standard / Twilight / Capture Studio / VS Code color palettes (defaulting to `Modern Bento` + `Orchid Citrus`), uniform user-configurable section & menu gap (`sectionGap` default `12` px, adjustable `4`–`24` px via `--section-gap`), live instant Appearance updates without pressing Save (and Save keeps Settings open), and native `WebviewWindow::set_zoom(scale / 100.0)` interface scaling using the extracted zoom ladder `[67, 75, 80, 90, 100, 110, 125, 150, 175, 200]`%.
  - Extended Sourcetree-style Git workflows (`src-rs/git_extra.rs`, `SourcetreeToolsModal.vue`, `commitGraph.ts`): Git Flow (init/start/finish), Interactive Rebase (`pick`/`reword`/`edit`/`squash`/`fixup`/`drop`), Reset branch (`--soft`/`--mixed`/`--hard`), SVG visual commit & branch graph, Advanced History Search (`--grep`/`--author`/`--since`/`--until`/`--follow`), File Log & Blame/Annotate (`--line-porcelain`), Git LFS, Submodules, Subtree, Create/Apply Patch, and Repository Archive (`zip`/`tar.gz`).
