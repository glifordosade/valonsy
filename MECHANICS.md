# GitHub Desktop Reference Mechanics (v3.7.1)

Extracted from `/home/glifordosade/Downloads/GitHubDesktopSetup-x64.exe` (Squirrel.Windows PE installer, 32-bit x86) and its embedded Electron payload (`GitHubDesktop-3.7.1-full.nupkg` -> `lib/net45/resources/app/`).

## 1. Decompiled Native Installer Mechanics (`GitHubDesktopSetup-x64.exe`)
- **Entry & CRT bootstrap** (`0x40ab5c` -> `0x40a9e0`): Initializes CRT, resolves wide command line, and invokes `wWinMain` (`0x407326`).
- **Installer entry & CLI flags** (`0x407326`):
  - Sets `SetDefaultDllDirectories(0x800)` (`LOAD_LIBRARY_SEARCH_DEFAULT_DIRS`).
  - Parses `--checkInstall` (calls `0x4023d9` and appends `--silent`) and `--rerunningWithoutUAC` (elevation check `0x4062d8`; de-elevates via Shell COM `0x40653a` when elevated).
  - Initializes Common Controls (`dwSize = 8`, `dwICC = 0x404`).
  - Verifies Windows version (`0x402304`: `VerifyVersionInfoW` with `dwOSVersionInfoSize = 0x11c`, `dwMajorVersion = 6`, `dwMinorVersion = 0`) and .NET Framework prerequisite (`0x40115f` querying `SOFTWARE\Microsoft\NET Framework Setup\NDP\v4\Full` `"Release"` -> `0x4012ec`).
- **Squirrel payload extraction & launch** (`0x406702`):
  - Temp path buffer limit: `260` WCHARs (`0x104` / `MAX_PATH`); checks `SQUIRREL_TEMP`, otherwise `CSIDL_LOCAL_APPDATA` (`0x1c`) or `CSIDL_COMMON_APPDATA` (`0x23`), appending `\SquirrelTemp` and log `%s\SquirrelSetup.log`.
  - Loads PE resource ID `131` (`0x83`), type `"DATA"` (`288,649,169` bytes), requiring size `> 255` (`0xff`) bytes.
  - Iterates embedded ZIP entries (`0x4060da`, `0x405758`) and strips path-traversal sequences (`\..\`, `\../`, `/../`, `/..\`, drive prefixes, leading slashes) in `0x405758`.
  - Executes `"%s\Update.exe" --install . %s` (`wShowWindow = 5`, timeout `0xffffffff` ms) and deletes extracted temp files afterward.
- **Error UI & reboot handling** (`0x406221`, `0x401847`, `0x4012ec`):
  - TaskDialog (`0x406221`): `100`-byte config struct, title `"Installation has failed"`, buttons `"Open Setup Log"` (ID `1`) and `"Close"` (ID `2`).
  - RunOnce persistence (`0x401847`): writes `HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce\SquirrelInstall`.
  - .NET installer (`0x4012ec`): downloads `NDP*.exe` via `URLDownloadToFileW`, runs `/passive /norestart /showrmui` (or `/q /norestart` silently), and treats exit codes `1641` (`0x669`) and `3010` (`0xbc2`) as reboot-required (`0x401773`).

## 2. Window & Layout Constants (Embedded App Payload)
- Minimum / default window width: `960` px (`app/src/main-process/app-window.ts:41`)
- Minimum / default window height: `660` px (`app/src/main-process/app-window.ts:42`)
- Top toolbar height: `50` px (`app/styles/_variables.scss:262`, `--toolbar-height`)
- Sidebar tab bar height: `29` px (`app/styles/_variables.scss:316`, `--tab-bar-height`)
- Default sidebar width: `250` px (`app/src/lib/stores/app-store.ts:501`)
- Minimum sidebar width: `220` px (`app/src/lib/stores/app-store.ts:2968`)
- Default commit summary width: `250` px (`app/src/lib/stores/app-store.ts:504`)
- Diff line-number column width: `50` px (`app/styles/_variables.scss:403`)
- Base spacing unit: `10` px (`app/styles/_variables.scss:243`)
- Standard border radius: `6` px (`app/styles/_variables.scss:251`)
- Standard button / text field height: `25` px (`app/styles/_variables.scss:26, 380`)

## 3. Typography & Colors
- Base font size: `12` px (`--font-size`, `_variables.scss:89`)
- Small font size: `11` px (`--font-size-sm`, `_variables.scss:90`)
- Medium font size: `14` px (`--font-size-md`, `_variables.scss:91`)
- Welcome title size: `42` px (`--font-size-xxl`, `_variables.scss:94`)
- Light theme: background `#ffffff`, foreground `#24292e`, secondary `#6a737d`, border `#e1e4e8`, primary button `#0366d6`
- Dark theme: background `#24292e`, box `#1f2428`, foreground `#f6f8fa`, secondary `#959da5`, border `#141414`

## 4. Authentication & Git Behavior
- Primary login options (`ui/welcome/start.tsx`, `ui/welcome/sign-in-enterprise.tsx`, `ui/preferences/accounts.tsx`):
  1. **Sign in to GitHub.com** (`https://api.github.com`, scopes `repo`, `user`, `workflow`)
  2. **Sign in to GitHub Enterprise** (HTTPS server address entry -> `<url>/api/v3`)
  3. **Skip this step** -> Configure Git (`user.name`, `user.email`)
- OAuth / HTTP token request timeout: `30000` ms (`oauth-token.ts:6`)
- Welcome exit animation delay: `250` ms (`welcome.tsx:222`)
- Undo commit animation duration: `500` ms (`_variables.scss:466`)
- Recommended commit summary max length: `50` characters (`commit-message.tsx:2165`)
- Default diff tab size: `4` spaces (`app-store.ts:567`), selectable `[1, 2, 3, 4, 5, 6, 8, 10, 12]`

## 5. Linux Interface Resize Extension (User-Requested)
- Interface scale dropdown in **Options → Appearance** (`View → Interface size…`): default `100`%, selectable presets `[75, 80, 90, 100, 110, 125, 150, 175, 200]`% (plus any custom step from `Ctrl+=` / `Ctrl+-`, clamped `50`–`250`%), persisted in `state.json` and applied natively via `WebviewWindow::set_zoom(scale / 100.0)`.
