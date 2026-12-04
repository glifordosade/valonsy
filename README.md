# GitHub Desktop for Linux (Personal Exploration)

> **Personal Project Notice:** This repository is a **personal exploration project** built to experiment with bringing a GitHub Desktop-style workflow natively to Linux using **Tauri v2**, **Vue 3**, **TypeScript**, and **Rust**. It is **not** an official GitHub product and is not affiliated with, endorsed by, or maintained by GitHub, Inc.

## Overview

This desktop application recreates the core Git and GitHub Desktop experience natively for Linux without requiring Electron. It runs a lightweight Rust backend (invoking system `git` and the GitHub REST API) paired with a Vue 3 + TypeScript frontend rendered via WebKitGTK.

### Highlights & Features

- **Authentication & Setup Flow:**
  - Sign in to **GitHub.com** via Personal Access Token (`repo`, `user`, `workflow` scopes).
  - Sign in to **GitHub Enterprise** using your HTTPS server address.
  - Skip sign-in to use local Git configuration (`user.name`, `user.email`, default branch).
- **Repository & Branch Management:**
  - Create new repositories, clone from URL or account list, add local repositories, or create a practice tutorial repository.
  - Create, rename, delete, checkout, compare, merge, squash-and-merge, and rebase branches, plus view open Pull Requests.
- **Changes, Diffs & History:**
  - Stage/unstage individual files, discard changes, stash/pop/drop stashes, and amend or undo the most recent commit.
  - Unified and side-by-side (split) diff views with whitespace toggling, customizable diff tab sizes, and automatic truncation guards for very large diffs.
  - Commit history browser with search filtering, branch comparison, revert, cherry-pick, tag creation, and commit checkout.
  - Landscape `4:3` commit description input with vertical scrolling and automatic line wrapping.
- **Automatic Project Reload & Responsiveness:**
  - Non-blocking asynchronous Rust backend keeps the UI responsive during network syncs, folder pickers, and large Git operations.
  - Automatically refreshes repository changes, active file diffs, branch switches, and external commits on window focus and in the background.
- **Linux Customization & Accessibility:**
  - Light, Dark, and System themes with native dark/light form controls.
  - **Interface Scale** percentage dropdown (`75%`–`200%`) in **Options → Appearance** (also reachable via **View → Interface size…** and `Ctrl+=` / `Ctrl+-` / `Ctrl+0`).
  - Linux external editor and terminal auto-detection (VS Code, Cursor, Zed, VSCodium, Sublime, Kate, Neovim, Kitty, Alacritty, WezTerm, Konsole, GNOME Terminal, etc.).

---

## Supported Linux Distributions & Installation

Pre-built Linux packages are generated under `target/release/bundle/` in four formats:

| Format | Target Distributions | Generated Bundle |
|---|---|---|
| **AppImage** | Universal Linux (x86_64) | `GitHub Desktop Linux_3.7.1_amd64.AppImage` |
| **Debian (`.deb`)** | Debian, Ubuntu, Linux Mint, Pop!_OS | `GitHub Desktop Linux_3.7.1_amd64.deb` |
| **RPM (`.rpm`)** | Fedora, RHEL, openSUSE, CentOS | `GitHub Desktop Linux-3.7.1-1.x86_64.rpm` |
| **Arch (`pacman`)** | Arch Linux, Manjaro, EndeavourOS | `PKGBUILD` + `GitHub Desktop Linux_3.7.1_x86_64.tar.gz` |

### 1. AppImage (Portable, No Installation Required)

Make the `.AppImage` file executable and run it directly:

```bash
chmod +x "GitHub Desktop Linux_3.7.1_amd64.AppImage"
./"GitHub Desktop Linux_3.7.1_amd64.AppImage"
```

### 2. Debian / Ubuntu (`.deb`)

Install the `.deb` package with `apt` (recommended so dependencies are resolved automatically):

```bash
sudo apt install "./GitHub Desktop Linux_3.7.1_amd64.deb"
```

Or using `dpkg`:

```bash
sudo dpkg -i "GitHub Desktop Linux_3.7.1_amd64.deb"
sudo apt-get install -f
```

### 3. Fedora / RHEL (`.rpm`)

Install the `.rpm` package using `dnf`:

```bash
sudo dnf install "./GitHub Desktop Linux-3.7.1-1.x86_64.rpm"
```

### 4. Arch Linux (`pacman` / `PKGBUILD`)

Build and install the local Arch package from the generated `pacman` bundle directory:

```bash
cd target/release/bundle/pacman
makepkg -si
```

---

## Configuration & Local Data Storage

All user accounts, access tokens, repository lists, and preferences are stored **locally per Linux user** at:

```text
~/.config/gh-desktop-linux/state.json
```

Credentials and personal data are **never** baked into compiled binaries or installer packages. Installing a built package on another machine starts from a clean welcome screen.

---

## Building from Source

### Prerequisites

Make sure the following tools and system libraries are installed on your Linux system:

- **Node.js** (18+) & **npm**
- **Rust** toolchain (`rustc` / `cargo`)
- **Git**
- **WebKitGTK 4.1** & **GTK 3** development packages (plus `rpm-build` / `dpkg` / `libfuse2` if packaging all installer targets)

### Build Commands

1. Install frontend dependencies:

   ```bash
   npm install
   ```

2. Build the Vue + TypeScript frontend (`dist/`):

   ```bash
   npm run build
   ```

3. Build the release binary and Linux installers (`.deb`, `.rpm`, `.AppImage`, `pacman`):

   ```bash
   npx tauri build
   ```

---

## Disclaimer

This codebase exists purely as a **personal exploration and learning project** for running a GitHub Desktop-style Git client natively on Linux. Use at your own discretion; trademarks and service names belong to their respective owners.
