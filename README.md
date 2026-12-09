<p align="center">
  <img src="./icons/ios/AppIcon-512@2x.png" alt="Valonsy Logo" width="128" height="128" />
</p>

<h1 align="center">Valonsy (v1.0.0)</h1>

> **Notice:** Valonsy is a fast, lightweight cross-platform Git & Mercurial desktop client for **Linux** and **Windows**, built with **Tauri v2**, **Vue 3**, **TypeScript**, and **Rust** — without Electron. It is an independent open-source project and is not affiliated with or endorsed by GitHub, Inc. or Atlassian.

---

## Overview

Valonsy provides a fast, keyboard-friendly desktop interface over system `git` (and optional `hg` / `git-lfs` / `ssh-add` CLIs) together with native REST integrations for **GitHub.com**, **GitHub Enterprise**, **Bitbucket Cloud**, **GitLab** (Cloud & Self-Hosted), and **Azure DevOps**. All preferences, credentials, bookmark folders, and open tabs are stored locally per user without bundling secrets into compiled artifacts.

---

## Screenshot

![Valonsy — Multi-tab workspace, commit graph, changed files, and diff viewer](./docs/screenshots/valonsy.png)

---

## Features

### 1. Daily Working Tree, Staging & Conflict Resolution
- **Unified or Split File Views:** Switch instantly between a unified checked-file list and **Split View** (separate **Staged Files** and **Unstaged Files** panes with per-file `+ Stage` / `- Unstage`, `Stage All`, and `Unstage All` controls).
- **Flat or Tree View:** Toggle between a flat path list and a collapsible hierarchical **Tree View** sorted by folder and file.
- **Line-by-Line & Hunk Staging:** Inspect diffs in **Unified** or **Side-by-Side Split** view and click **Stage Hunk**, **Unstage Hunk**, or **Discard Hunk** directly on any hunk header.
- **Quick Conflict Resolution:** When merge/rebase conflicts occur, resolve files in one click using **Resolve using Mine (Ours)**, **Resolve using Theirs**, **Mark Resolved**, or launch an **External Merge** tool, plus **Continue** / **Abort** banners.
- **External Diff & Merge Tools:** Launch **Ext Diff** or **External Merge** using an auto-detected tool (`meld`, `kdiff3`, VS Code, etc.) or configure custom executables in **Options → Integrations**.
- **Flexible Commit & Stash Controls:** Amend last commit, add **Sign-off** (`-s`), bypass hooks (`--no-verify`), add co-authors, undo last commit, stash all changes, inspect individual stashed file diffs, pop/restore, or discard stashes.

### 2. Visual Branch & Commit Graph & History Tools
- **Continuous Branch & Commit Graph:** Topological (`--topo-order`) multi-lane SVG commit graph connecting branches, merges, forks, and tag/branch ref pills cleanly without breaks between rows, with a one-click **All** toggle (`--all`) to inspect all branches together.
- **Advanced History Search & Comparison:** Filter commits by message, author, file path, date range (`Since` / `Until`), or compare commits **Ahead of** another branch.
- **File Log & Blame / Annotate:** Open per-file commit history with side-by-side diffs or inspect line-by-line Git blame annotations for any file or revision.
- **Commit Actions:** Right-click or open the `⋯` menu on any commit to **Reset branch** (`--soft`, `--mixed`, `--hard`), start **Interactive Rebase**, **Revert**, **Cherry-pick**, **Create Patch**, **Export Archive**, **Create branch**, **Create tag**, **Checkout**, or **Copy SHA**.

### 3. Branching, Git Flow, Rebase & Repository Operations
- **Git Flow Workflow:** Initialize repository Git Flow config (master/main, develop, `feature/`, `release/`, `hotfix/`, and version tag prefixes) and start or finish **Feature**, **Release**, and **Hotfix** branches from **Branch → Git Flow…**.
- **Interactive Rebase:** Reorder commits (`↑` / `↓`) and assign per-commit actions (`pick`, `reword`, `edit`, `squash`, `fixup`, `drop`) with inline message editing.
- **Branch Sync & Management:** Fetch, pull, push, publish branch/repo, create/rename/delete/checkout branches, **Merge**, **Squash & Merge**, and **Rebase**, plus view open **Pull Requests**.
- **Git LFS, Submodules & Subtree:** Check Git LFS installation/initialization, track/untrack patterns, fetch/pull/push/prune LFS files; add/update/remove submodules; and add/pull/push `git subtree` prefixes.
- **Patches & Repository Archives:** Export working changes, single commits, or commit ranges as `.patch` files; check (`--check --stat`) and apply patches (`apply`, `--3way`, `git am`); and export any branch/tag/commit as `.zip` or `.tar.gz`.

### 4. Multi-Tab Workspace, Bookmarks, Multi-Remote & Mercurial (Hg)
- **Multi-Tab Repository Strip:** Keep multiple repositories open as tabs along the top bar to switch instantly or close tabs with `×`.
- **Bookmark Folders:** Create/delete bookmark folders (**File → Bookmark folders…** or **Folders…** in the repository switcher) and organize repositories into folder groups.
- **Multi-Remote Manager:** View fetch/push URLs, add additional remotes (such as `upstream`), update remote URLs, fetch & prune individual remotes, or remove remotes via **Repository / Tools → Manage Remotes…**.
- **Mercurial (Hg) Support:** Automatically recognizes `.hg` repositories alongside Git, supporting `hg` status, commit log, commit, pull, push, **Shelve / Unshelve / Delete**, **Graft**, and **Strip** changesets via **Tools → Mercurial…** when `hg` is installed on the system.

### 5. Hosting Accounts, SSH, Network Proxy, Custom Actions & Process Logs
- **Multi-Host Account Integrations:** Connect and clone/browse repositories from:
  - **GitHub.com** & **GitHub Enterprise**
  - **Bitbucket Cloud** (App Password / API Token)
  - **GitLab** (GitLab.com or self-hosted URL with Personal Access Token)
  - **Azure DevOps** (Organization URL + PAT)
- **SSH Keys & SSH Agent Manager:** Inspect `~/.ssh/*.pub` keys, copy public keys to clipboard, generate new **Ed25519** or **RSA 4096** key pairs, inspect `SSH_AUTH_SOCK` agent status, and add private keys via `ssh-add` (**Tools → SSH Keys & Agent…**).
- **Custom Actions:** Define reusable scripts and executables in **Options → Custom Actions** with placeholder expansion (`$REPO`, `$FILE`, `$SHA`, `$BRANCH`) and execute them from **Tools → Custom Actions…** with captured output.
- **Network & Proxy Settings:** Configure Direct, Manual HTTP/HTTPS, or SOCKS5 proxies and SSL certificate verification in **Options → Network** (applied both to HTTP API requests and global Git proxy settings).
- **Process Manager:** Monitor session commands (`git`, `hg`, `ssh-keygen`, `ssh-add`, `network`, custom scripts) with arguments, working directories, exit codes, and command output in **Tools → Process Manager…**.

### 6. Themes, UI Design & Desktop Customization
- **Three UI Design Options (`Options → Appearance`):**
  - **Classic** — traditional compact bordered workspace.
  - **Modern Bento** *(Default)* — floating rounded cards, pill buttons, and balanced spacing.
  - **Neo-Brutalism** — bold ink outlines and hard offset shadows with selectable **Rounded** or **Sharp (`Siku`)** corners and dark-mode contrast tuning.
- **15 Color Presets with Instant Live Preview:** Changes apply immediately as you click — **Orchid & Citrus** (default with Modern Bento), **System**, **Light**, **Dark**, **Twilight** (`Deep Abyss`, `Ocean Slate`, `Nordic Mist`, `Plum Velvet`, `Indigo Dusk`, `Warm Parchment`, `Arctic Frost`), **Capture Studio** (`Coral Studio`, `Lime Ink`, `Orchid & Citrus`), and **VS Code** (`Tokyo Night`, `Dracula`).
- **Interface Scaling & Spacing Controls:** Scale the entire UI (`50%`–`250%` / `Ctrl+=`, `Ctrl+-`, `Ctrl+0`) and adjust uniform **Section & Menu Gap** (`4px`–`24px`) across panels, toolbars, and dialogs. Pressing **Save** in Options applies settings without closing the window.
- **Editor & Terminal Auto-Detection:** Detects installed external editors (VS Code, Cursor, Zed, VSCodium, Sublime Text, Kate, Neovim, etc.) and terminal emulators (Kitty, Alacritty, WezTerm, Konsole, GNOME Terminal, xterm, etc.), plus supports custom executable commands.

---

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+N` / `Ctrl+O` / `Ctrl+Shift+O` | New / Add local / Clone repository |
| `Ctrl+1` / `Ctrl+2` | Switch between Changes and History tabs |
| `Ctrl+T` / `Ctrl+B` | Toggle Repository switcher / Branch & PR switcher |
| `Ctrl+G` / `Ctrl+L` / `Ctrl+H` | Focus Commit Summary / Toggle filter / Toggle Stashed changes |
| `Ctrl+P` / `Ctrl+Shift+P` / `Ctrl+Shift+T` | Push / Pull / Fetch |
| `Ctrl+Shift+N` / `Ctrl+Shift+M` / `Ctrl+Shift+E` | New branch / Merge / Rebase |
| `Ctrl+Shift+S` / `Ctrl+Shift+Backspace` | Stash all changes / Discard all changes |
| `Ctrl+\`` / `Ctrl+Shift+A` / `Ctrl+Shift+F` | Open in terminal / external editor / File Manager |
| `Ctrl+=` / `Ctrl+-` / `Ctrl+0` / `Ctrl+,` | Zoom In / Zoom Out / Reset Zoom / Open Options |

---

## Supported Platforms & Installation

Installers and packages are generated for **Windows** and **Linux** (via `.github/workflows/build-installers.yml` or local builds):

| Format | Target Systems & Architectures | Generated Bundle |
|---|---|---|
| **Windows NSIS (`.exe`)** | Windows (`x86_64`, `x86` / `i686`, `ARM64`) | `Valonsy_1.0.0_<arch>-setup.exe` |
| **Windows Portable (`.zip`)** | Windows (`x86_64` via `build-windows.mjs`) | `Valonsy_1.0.0_x64-portable.zip` |
| **Windows MSI (`.msi`)** | Windows (`x86_64`, `x86` / `i686`, `ARM64`) | `Valonsy_1.0.0_<arch>_en-US.msi` |
| **AppImage** | Universal Linux (`x86_64`, `ARM64`, `ARMv7`) | `Valonsy_1.0.0_<arch>.AppImage` |
| **Debian (`.deb`)** | Debian, Ubuntu, Linux Mint, Pop!_OS (`amd64`, `arm64`, `armhf`) | `Valonsy_1.0.0_<arch>.deb` |
| **RPM (`.rpm`)** | Fedora, RHEL, openSUSE, CentOS (`x86_64`, `aarch64`, `armv7hl`) | `Valonsy-1.0.0-1.<arch>.rpm` |
| **Arch (`pacman`)** | Arch Linux, Manjaro, EndeavourOS | `PKGBUILD` + `Valonsy_1.0.0_<arch>.tar.gz` |

### Windows

- **Installer (`.exe` / `.msi`):** Run `Valonsy_1.0.0_x64-setup.exe` (or `.msi`) to install Valonsy for the current user, with standard uninstallation via Windows **Apps & Features**.
- **Portable (`.zip`):** Extract `Valonsy_1.0.0_x64-portable.zip` and run `Valonsy-portable.exe` (settings and repositories are stored locally in `./valonsy-data/`).

### Linux

### 1. AppImage (Portable, No Installation Required)

```bash
chmod +x "Valonsy_1.0.0_amd64.AppImage"
./"Valonsy_1.0.0_amd64.AppImage"
```

### 2. Debian / Ubuntu (`.deb`)

```bash
sudo apt install "./Valonsy_1.0.0_amd64.deb"
```

Or using `dpkg`:

```bash
sudo dpkg -i "Valonsy_1.0.0_amd64.deb"
sudo apt-get install -f
```

### 3. Fedora / RHEL (`.rpm`)

```bash
sudo dnf install "./Valonsy-1.0.0-1.x86_64.rpm"
```

### 4. Arch Linux (`pacman` / `PKGBUILD`)

```bash
cd target/release/bundle/pacman
makepkg -si
```

---

## Configuration & Local Data Storage

All accounts, tokens, repositories, open tabs, bookmark folders, and preferences are stored **locally per user** at:

- **Linux:** `~/.config/valonsy/state.json`
- **Windows:** `%APPDATA%\valonsy\state.json`
- **Windows Portable:** `./valonsy-data/state.json` (next to `Valonsy-portable.exe`)

Credentials are never baked into compiled binaries or installer packages. Installing a package on another machine starts from a clean welcome screen.

---

## Building from Source

### Prerequisites

- **Node.js** (18+) & **npm**
- **Rust** toolchain (`rustc` / `cargo`)
- **Git** (and optional **Mercurial `hg`**, **Git LFS `git-lfs`**, **OpenSSH `ssh-keygen`/`ssh-add`** for extra workflows)
- **Linux builds:** WebKitGTK 4.1 & GTK 3 development packages (plus `rpm-build` / `dpkg` / `libfuse2`) for `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` (ARM64), or `armv7-unknown-linux-gnueabihf` (ARMv7)
- **Windows builds:** MSVC Build Tools + NSIS / WiX (on Windows or via `.github/workflows/build-installers.yml`) for `x86_64-pc-windows-msvc` (x64), `i686-pc-windows-msvc` (x86 32-bit), and `aarch64-pc-windows-msvc` (ARM64)

### Build Commands

1. Install frontend dependencies:

   ```bash
   npm install
   ```

2. Typecheck and build the Vue + TypeScript frontend (`dist/`):

   ```bash
   npm run build
   ```

3. Build installers for the current OS or a specific architecture target:

   ```bash
   npx tauri build

   # Windows cross-compile from Linux (x86_64-pc-windows-gnu -> setup.exe + portable.zip)
   npm run tauri:build:win-x64

   # Windows native builds (run on Windows with MSVC + target installed)
   npm run tauri:build:win-x64:msvc
   npm run tauri:build:win-x86
   npm run tauri:build:win-arm64

   # Linux (run on matching Linux host or cross sysroot)
   npm run tauri:build:linux-x64
   npm run tauri:build:linux-arm64
   npm run tauri:build:linux-armv7
   ```

> **Note:** On a Linux `x86_64` host without cross-compilation sysroots/toolchains, `npx tauri build` compiles native Linux `x86_64` bundles directly, while Windows (`x64`/`x86`/`ARM64`) and Linux `ARM64`/`ARMv7` installers can be built on native runners via `.github/workflows/build-installers.yml`.

---

## Privacy & Release Policy

- **Zero Telemetry:** Valonsy does not collect analytics, usage telemetry, or crash reports. Network requests are only sent to Git/Mercurial remotes and hosting provider APIs explicitly configured by the user.
- **Reproducible Public Builds:** Official release installers are built transparently from this public repository via `.github/workflows/build-installers.yml`.
- **Clean Uninstallation:** Windows installers (`NSIS` / `MSI`) and Linux packages (`.deb` / `.rpm` / `pacman`) support standard system uninstallation without hidden background services.

---

## License

Licensed under the **Apache License, Version 2.0** — see the [LICENSE](./LICENSE) file for details.
UI SVG icons in `src/components/OcticonIcon.vue` use paths from [GitHub Octicons](https://github.com/primer/octicons) (MIT License).

---

## Disclaimer

This codebase is an independent open-source project providing a cross-platform desktop Git and Mercurial client built with Tauri v2, Vue 3, TypeScript, and Rust. Use at your own discretion; all trademarks and service names belong to their respective owners.
