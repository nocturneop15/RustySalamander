# Developing RustySalamander

How to build, test and change the program. For writing plugins, see [PLUGINS.md](PLUGINS.md).

## Setup

- **Rust** 1.89 or newer with the GNU toolchain: `rustup default stable-x86_64-pc-windows-gnu`, plus `rustup component add clippy rustfmt`.
- **MinGW-w64** with gcc, g++ and `mingw32-make`, e.g. `winget install BrechtSanders.WinLibs.POSIX.UCRT`.
- In each new PowerShell window, run `. .\env.ps1` in the repository root. It puts cargo and the WinLibs MinGW on `PATH`. If your MinGW is somewhere else, put its `bin` on `PATH` yourself.

```powershell
cargo build                  # debug build: target\debug\rustysalamander.exe (with a console for logs)
cargo build --release        # release build: target\release\…, no console window
cargo test --workspace       # all tests
tools\get-plugins.ps1        # the official plugins into target\debug\plugins and target\release\plugins
tools\stage.ps1              # the built program alone: target\RustySalamander
```

`target\release` is Cargo's folder, full of its build cache. `tools\stage.ps1` copies just the program into `target\RustySalamander`, laid out like the release package (program, `lang`, plugins with their languages and changelogs, documents, licenses); run and test it from there. What the program saves there (`config.toml`, `known_hosts`, debug logs) stays from one build to the next.

The build script (`crates/sal-app/build.rs`) copies `crates/sal-app/lang/*.toml` to `target\<profile>\lang` and gives the exe its icon and version.

**The plugins are not in this repository.** Each official plugin has a repository of its own: [7-Zip](https://github.com/nocturneop15/RustySalamander-7Zip), [FTP / SFTP](https://github.com/nocturneop15/RustySalamander-FTP), [SCP](https://github.com/nocturneop15/RustySalamander-SCP), [Search](https://github.com/nocturneop15/RustySalamander-Search), [Viewer](https://github.com/nocturneop15/RustySalamander-Viewer) and [Compare](https://github.com/nocturneop15/RustySalamander-Compare) and [LTO Catalog](https://github.com/nocturneop15/RustySalamander-LTOCatalog) (offered in Settings → Plugins, not packed with the program). Each builds on its own, with this repository's shared crates at a release tag; their READMEs say how. `plugins/official.toml` lists them. `tools\get-plugins.ps1` installs their newest releases into `target\debug\plugins` and `target\release\plugins`, so `target\<profile>` is a complete portable installation, and the tests with the real plugins (archives, the viewer's windows, Compare, Search) have them; run it again for newer releases. `tools\stage.ps1 -Fresh` puts them into the release package the same way. Settings → Plugins installs them too.

## Signing

RustySalamander has one signing key ([minisign](https://jedisct1.github.io/minisign/), `winget install jedisct1.minisign`). Its public half is built into the program (`PROJECT_KEY` in `crates/sal-app/src/update.rs`); its secret half is a password-protected file kept by the project's owner, `%USERPROFILE%\.minisign\rustysalamander.key` (public half: `rustysalamander.key.pub` next to it), never in a repository. From 0.9.25-beta the program:

- uses the list of official plugins (`plugins/official.toml`) only with its signature `official.toml.minisig`, only if it isn't older than one it read before (`serial`) and its date (`expires`) hasn't passed; else the copy it kept, while that copy's date lasts;
- installs and updates the official plugins only from zips with a valid signature (`<zip>.minisig` attached to the release next to the zip), and itself likewise.

So:

- **After any change to `official.toml`**, and at least every six months (its date): `tools\sign.ps1 -Official`, then commit `official.toml` and `official.toml.minisig` together. The test `the_official_list_is_signed` fails while they don't match.
- **Each release**, the program's or an official plugin's: `tools\sign.ps1 <zip>` and attach the `.minisig` to the release with the zip. A release without it can't be installed by programs from 0.9.25-beta.

If the secret key is lost or may be in other hands: make a new key, put its public half into `PROJECT_KEY`, sign the list and the newest zips with it, and release the program; programs before that release keep trusting the old key.

## Repository layout

| Path | What it is |
|---|---|
| `crates/sal-core` | Everything that needs no window: listing, sorting, masks, quick search, file operations, drives, encodings, configuration. Unit-tested. |
| `crates/sal-app` | The GUI (egui/eframe): main window, panels, dialogs, worker, viewer, plugin host. Most features are covered by headless UI tests in `app.rs`. |
| `crates/sal-plugin-api` | The interface between the program and plugin DLLs. Documented for plugin authors (`cargo doc -p sal-plugin-api --open`). |
| `plugins/official.toml` | The official plugins and their repositories, which the program reads from GitHub. |
| `plugins/<plugin>/CHANGELOG.md` | Kept only for programs that update to the release which moved each plugin to its own repository. |
| `plugins/example-filelist` | The example plugin for [PLUGINS.md](PLUGINS.md). It is built and tested, but not installed. |
| `third_party/epaint` | egui's epaint 0.29.1 with the program's text drawing (THIRD-PARTY-NOTICES.md). |
| `docs/` | This guide, the plugin guide and the analysis of the original program. |

## Tests

`cargo test --workspace` runs:

- **unit tests** in `sal-core`, `sal-plugin-api` and the plugins;
- **headless UI tests** in `crates/sal-app/src/app.rs`. They drive the real app with real egui frames and key events, but without an OS window, against temporary folders. A typical test presses F5, types a target, presses Enter, waits for the job and checks the files on disk.
- **tests with the real plugins** (archives through 7-Zip, the viewer's windows, Compare, Search), which use the releases `tools\get-plugins.ps1` installed into `target\debug\plugins`. Without them most are skipped; `viewer_windows` fails, saying to run it.

The plugins' own tests (the SCP plugin against a real SSH server, FTP, the viewer, …) are in their repositories.

Rules the tests keep, and new tests must keep too:

- **Never touch the desktop.** Tests don't send keystrokes or mouse input to Windows, and don't open real programs. `shell_open` in `app.rs` only records what would have been opened (`tests::OPENED`), so tests can check that Enter on a file would open it.
- **Use temporary folders** (`tempfile::tempdir()`), never the working directory.
- **Plugin DLLs stay loaded** until the test process ends, so tests that copy plugins put them under `target\<profile>\test-plugins\<test name>`, not in a temporary folder that would have to be deleted.

**Hostile input.** `sal_core::hostile` lists what a person (or a paste) may type: device names and paths, paths that leave the folder, forbidden and control characters, command injection, placeholders, odd Unicode and very long text. Every field is tested with it: `fileops` (names, renames, copy targets), `location` (the path bar), `shell` (quoting of `{dir}` and `{file}`), `hostile_input_in_every_window` in `app.rs` (new folder, rename, copy, selection masks, path bar, quick search, settings), the FTP and SCP connect forms, the Search form and the Viewer's Find. A new field gets the same test.

**Very deep trees.** `very_deep_trees` copies and deletes a tree 3 000 folders deep on a job's thread (`fileops::JOB_STACK`); it takes minutes, so it is `#[ignore]`d: `cargo test --release -p sal-core very_deep -- --ignored`.

**Snapshot tests** render parts of the UI to PNG files so you can look at them. They are `#[ignore]`d:

```powershell
$env:SNAPSHOT_DIR = "D:\tmp\snapshots"
cargo test -p sal-app snapshot_ -- --ignored
```

Examples are `snapshot_czech` (the main window and Settings in Czech), `snapshot_operations`, `snapshot_context_menu` and `snapshot_quick_search`.

## Code style

- `cargo fmt --all` uses `rustfmt.toml`: long lines (up to 180) are the house style.
- `cargo clippy --workspace --all-targets` should report nothing.
- **Comments** explain *why*, and the non-obvious *what*. Every file starts with a `//!` comment describing its part of the program. `sal-plugin-api` keeps `#![warn(missing_docs)]`: everything public there is documented.
- **Unicode:** paths are `PathBuf` (lossless), display text is `String`. Never convert paths through ANSI code pages, and never compare file names with `to_lowercase` on bytes. `sal_core::encoding` and `sal_core::masks` have the helpers.
- **UI text** goes through `tr("…")`, `trf("… {x}", &[("x", &v)])` or `trn("{n} file", "{n} files", n)`; constants are marked with `n_("…")`. After adding or changing texts:

  ```powershell
  cargo test -p sal-app export_english_strings -- --ignored   # rewrites every en.toml
  ```

  Then add the Czech translation to `crates/sal-app/lang/cs.toml` (or the plugin's `lang/cs.toml`). The test `language_files_match_the_code` fails while any language file lacks a string or has an unused one.
- **Spacing and alignment** come from `sal_ui::layout`, in the program, its dialogs and the plugins' windows alike: margins, gaps (`GAP_SMALL`, `GAP`, `GAP_LARGE`), button padding, the height of controls, and the frames and grids built from them (`dialog_frame`, `bar_frame`, `content_frame`, `group_frame`, `form_grid`, `table_grid`, `divider`, `before_buttons`, `buttons`). A dialog is its content, `before_buttons`, then `buttons` (centred). A dialog that asks something passes `buttons` its **default button**, the one Enter presses: it is drawn lightly tinted with the accent color, so it is clear what Enter does, and Enter must do exactly what that button does (the safe answer where one is destructive: *Skip*, not *Overwrite*). A row without a default says why in a comment on the line above; the test `button_rows_have_a_default_or_say_why` fails otherwise. A form has its labels in the first column, left-aligned, and tick boxes in the second with their label to the right. Never write a gap or margin as a number: a measure that is missing gets a name in `layout.rs`. The test `windows_use_these_measures` (in `sal-ui`) fails on a number in `add_space`, `inner_margin`, `Margin::…`, `.spacing([…])` or `item_spacing`/`button_padding` in the program's and the plugins' window code.

## Environment variables

| Variable | Effect |
|---|---|
| `RUSTYSALAMANDER_CONFIG` | Use this configuration file instead of `config.toml` next to the program. |
| `RUSTYSALAMANDER_PLUGIN_DATA` | Set by the program in multi-user mode (`multiuser.toml` next to it): the folder below which plugins save, read by `sal_plugin_api::data_dir`. |
| `RUSTYSALAMANDER_PLUGINS` | Look for plugins in this folder instead of `plugins` next to the program. |
| `RUSTYSALAMANDER_LOG` | A timing log: a file path, or `1` for `%TEMP%
ustysalamander.log`. It records each start-up step (configuration, fonts, plugins, each panel) and every frame that takes over 150 ms, split into its parts (menu, each panel, dialogs…), plus background reads. Use it when the program is slow somewhere. |
| `SAL_DIAG_DIALOG` | `mkdir`, `settings`, `help`, `copy` or `delete`: open that dialog shortly after start-up. Any other value opens a message box. |
| `SAL_DIAG_DIALOG_CLOSE` | `cancel` or `ok`: close that dialog again after about 3 s. |
| `SAL_VSYNC` | `on` or `off`: whether frames wait for the screen's refresh. By default on, and off in a Remote Desktop session (frames then at most about 60 a second). The debug log says which, and for each frame with input how long since the last frame and how long that one took. |
| `SAL_DIAG_VIEW` | Files separated by `;`: open them in the viewer shortly after start-up, as F3 does (the plugins' windows, which the program draws). |
| `SAL_RENDER` | `gdi` or `wgpu`; unset: `gdi` in a Remote Desktop session and where Windows has no Direct3D 12 (8.1, Server 2012 R2), `wgpu` otherwise. `gdi`: the program runs its windows itself (`crates/sal-app/src/gdiwin.rs`, winit and egui-winit as eframe uses them), draws them on the processor (`sal-soft`) and puts only the changed parts on screen with GDI. Otherwise eframe and wgpu. The debug log says for each frame drawn how long drawing and showing took and how much of the window changed (`··· gdi`), and the window's size when it changes (`··· window`). |
| `SAL_DIAG_ANSWER` | Answer the first conflict or error question with *Skip* after about 6 s. |
| `SAL_DIAG_MENU`, `SAL_DIAG_MENU_MS` | Open both context-menu styles once after start-up, close them by timer after `SAL_DIAG_MENU_MS` ms (default 1000), and log each step to stderr. |
| `SAL_DIAG_SEARCH` | A folder: search it for `*.dll` files containing a text that isn't there (a long search), keep the results window open for about 6 s, then quit. |
| `SAL_DIAG_WINDOWS` | Log what each dialog window does, every frame, to stderr: hidden or shown, its owner looked up, resized. A line repeated every frame other than `frame:` means the window is being reset. |
| `SAL_DIAG_FOREGROUND` | `1`: open dialog windows as if the program were in the foreground, as when the user works in it (a program started from a script usually isn't). `0`: as if the user worked in another program (the dialog opens behind, the taskbar button flashes). |

The `SAL_DIAG_*` variables exist to check dialogs, focus and menus in the real program, for example by capturing the program's own window, without synthetic input. Combine them with `RUSTYSALAMANDER_CONFIG` pointing at a scratch configuration, so a diagnostic run doesn't change your settings.

## Making a release

Only the project's owner can release, because it takes RustySalamander's signing key (see Signing above): programs from 0.9.25-beta install an update of the program only from a signed zip. Each release, step by step:

1. Bump `version` in the root `Cargo.toml` and describe the changes at the top of `CHANGELOG.md`. Bump `sal_plugin_api::abi::VERSION` whenever the plugin interface changed.
2. Run `cargo clippy --workspace --all-targets`, `cargo test --workspace` and `cargo build --release`.
3. Package the program with `tools\stage.ps1 -Out target\dist\RustySalamander-<version>-win64 -Fresh` and zip that folder (the folder itself in the zip). It holds `rustysalamander.exe`, `lang\`, `plugins\` (the official plugins' newest releases, except those with `bundle = false` in `plugins/official.toml`; each with its `lang\` and `CHANGELOG.md`, 7-Zip with `7z.dll` and its licenses), `README.md`, `CHANGELOG.md`, `LICENSE.txt`, `THIRD-PARTY-NOTICES.md`, `MaterialDesignIcons-LICENSE.txt` and `USER-MANUAL.md`; no settings and no build leftovers.
4. **Sign the zip: `tools\sign.ps1 target\dist\RustySalamander-<version>-win64.zip`.** minisign asks for the signing key's password; the script writes `<zip>.minisig` and checks it.
5. **If `plugins/official.toml` changed since it was last signed, or its date is less than a month away: `tools\sign.ps1 -Official`** (password again), and commit `official.toml` with `official.toml.minisig`. The test `the_official_list_is_signed` fails until it's done.
6. Commit, tag `v<version>`, push, and publish the release with the zip **and its `.minisig`**: `gh release create v<version> <zip> <zip>.minisig --prerelease --title "RustySalamander <version>" --notes-file notes.md`.

A plugin is released from its own repository; its README's Release section says how (it signs with `.\sign.ps1` there).
