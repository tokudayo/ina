<p align="center">
  <img src="assets/logo-readme.svg" width="96" alt="Ina's jellyfish">
</p>

<h1 align="center">Ina</h1>

<p align="center">A quiet place to read code.</p>

<p align="center">
  <img src="site/shots/ink.jpg" alt="Ina showing a TypeScript file with changed lines marked, the project's files beside it, and a terminal below.">
</p>

A small, native code editor for Mac, made for reading code and reviewing Git changes. It idles at about 90 MB.

## Install

You'll need an Apple silicon Mac running macOS 13 or later.

1. Download the latest `.dmg` from the [Releases](https://github.com/tokudayo/ina/releases/latest) page.
2. Open it and drag **Ina** into **Applications**.
3. On first launch, open Ina once, then choose **Open Anyway** in System Settings → Privacy & Security.

Choose **Ina → Check for Updates…** to install later releases from within the app.

To open a folder from a shell, as with `code .`, choose **Install** under **Settings → Editor → Shell**, or run `./install.sh` from a clone of this repository. Either links the `ina` command into `~/.local/bin`. Then:

```sh
cd ~/src/my-project
ina .
```

## Git in the terminal

The first Git action that changes a worktree creates a pinned **Ina** terminal there. Each command starts through your interactive login shell with its own terminal for prompts. The tab keeps the output between commands. Use **Ctrl+C** to interrupt a command, or close the tab when idle. Use a regular terminal tab for your own commands.

Ina shows the terminal for commits, pushes, pulls, branch switches and failures. Staging, unstaging and restoring files stay quiet unless they take over 1.5 seconds or fail. Click **Git running…** in the status bar to answer a prompt while the panel is hidden.

Git reads such as status, search and blame still run in the background. Moving an untracked file to Trash uses macOS.

## Build it yourself

Install Rust 1.98 or later and the Xcode Command Line Tools, then run this from the repository root:

```sh
./packaging/bundle.sh
```

The first build also downloads Zig, Ghostty, and Sparkle, so give it a few minutes. You'll find the app and a disk image in `dist/`.

## Releasing Ina

Keep working on `main` and choose the version when you're ready to ship. A normal push leaves the stable release unchanged.

- `./packaging/release.sh status` shows local commits since the last stable tag, the three possible versions and a suggestion based on commit titles. Running the script without arguments does the same.
- `./packaging/release.sh preview` builds the current checkout, including uncommitted edits, in `dist/preview/`. It keeps the current version and publishes nothing. Run the app from that folder without replacing the installed copy.

For a stable release, commit and push the changes first. On an Apple silicon Mac with GitHub CLI authenticated and the Sparkle signing key in the login Keychain, run **one** of these commands.

| Command | When to use it | Example from 0.3.1 |
| --- | --- | --- |
| `./packaging/release.sh patch` | Fixes and polish | 0.3.2 |
| `./packaging/release.sh minor` | Features or pre-1.0 compatibility changes | 0.4.0 |
| `./packaging/release.sh major` | The first stable API or a later breaking change | 1.0.0 |

The command publishes immediately. It updates both Cargo files, tests and builds the app, signs the appcast, then pushes the release commit and annotated tag together. GitHub release notes use commit titles, excluding merges and website-only commits. After verifying the published files, the script pushes the updated website links.

If a run stops after tagging, keep `dist/` and finish that version before starting another bump. The release files, checksums and notes are there. Run `./packaging/test-release.sh` to test the workflow locally without publishing.
