# Writing RustySalamander plugins

This guide is for developers who want to extend RustySalamander. It covers what a plugin is, how the program finds and calls it, and how to build, translate, test and ship one.

These plugins serve as references; the example is in this repository, the others each in a repository of its own:

- **`plugins/example-filelist`**: a small, complete example (about 200 lines with its test). It shows `*.filelist` text files (one path per line) as folders. Read it next to this guide.
- **[RustySalamander-7Zip](https://github.com/nocturneop15/RustySalamander-7Zip)**: the 7-Zip archive plugin, a real-world plugin that drives a third-party library (`7z.dll`), and streams files straight out of archives when they are dragged out of the window.
- **[RustySalamander-SCP](https://github.com/nocturneop15/RustySalamander-SCP)**: the SCP plugin. It adds a command to the Plugins menu, asks for the server and password in a form, and shows the server's files in a panel as a *connection*; dragged out of the window, files are read from the server only as they are copied.
- **[RustySalamander-Viewer](https://github.com/nocturneop15/RustySalamander-Viewer)**: the Viewer plugin, the F3 viewer. It registers as the viewer of every file (`openers`, `open_file`) and shows files in windows of its own, on a thread of its own.
- **[RustySalamander-Search](https://github.com/nocturneop15/RustySalamander-Search)**: the search plugin. Its form starts a search in the background; the program shows the results in a results window while they come in (`Reply::Results`), and they are a connection too, browsed in a panel as a virtual folder of real files (`real_path`).

The API reference is the rustdoc of `crates/sal-plugin-api`. To open it, run `cargo doc -p sal-plugin-api --open`.

## Contents

1. [What a plugin is](#what-a-plugin-is)
2. [How the program finds plugins](#how-the-program-finds-plugins)
3. [Quick start](#quick-start)
4. [Folder plugins: concepts](#folder-plugins-concepts)
5. [The `Plugin` trait](#the-plugin-trait)
6. [The `FolderPlugin` trait, method by method](#the-folderplugin-trait-method-by-method)
7. [Dragging out: files on disk](#dragging-out-files-on-disk)
8. [Commands, forms and connections](#commands-forms-and-connections)
9. [Errors, progress and cancelling](#errors-progress-and-cancelling)
10. [Translations](#translations)
11. [Testing](#testing)
12. [Building, installing and distributing](#building-installing-and-distributing)
13. [Rules and pitfalls](#rules-and-pitfalls)
14. [Viewers and editors](#viewers-and-editors)
15. [Versions and updates](#versions-and-updates)
16. [The C interface and versioning](#the-c-interface-and-versioning)
17. [Checklist](#checklist)

## What a plugin is

A plugin is a Windows DLL with the extension `.spl`. It lives in its own folder under `plugins` next to `rustysalamander.exe`:

```
rustysalamander.exe
plugins\
  7zip\
    7zip.spl          the plugin
    7z.dll            a library the plugin uses
    lang\
      en.toml         the plugin's texts in English (the template)
      cs.toml         Czech translations
  filelist\
    filelist.spl
    lang\…
```

The program contains no plugins. It only knows the interface in `sal-plugin-api`, so each plugin is built separately and can be added or removed by copying or deleting its folder.

A plugin can do two things, alone or together. It can be a **viewer or editor** of files (F3/F4, see [Viewers and editors](#viewers-and-editors)), and it can be a **folder plugin**. A folder plugin shows things as folders in a panel:

- **files it handles**: archives are the typical case, but anything that holds a list of items works (a playlist, a mailbox, a disk image);
- **connections it opens** from its commands in the **Plugins** menu: a server, a cloud store, a device.

The panel browses either like a folder, tinted and with the plugin's name in a banner below the list. Copy (F5), move (F6), delete (F8), new folder (F7), rename (F2), view (F3) and edit (F4) work inside it through the plugin.

## How the program finds plugins

When the program starts, it looks for `plugins\*.spl` and `plugins\<folder>\*.spl`. Each file is loaded, and the function it exports tells the program the plugin's id, name and description. Changes to the folder take effect at the next start.

- **Settings → Plugins** lists every plugin found, with a switch, its description and its state. When the plugin is running, the state is its `status()` line; otherwise it is the reason the plugin couldn't start.
- **Turning a plugin off** stops it: its state is freed and the DLL stays loaded until the program exits. The program saves the plugin's id in `config.toml` (`disabled_plugins`). Turning it on calls `start` again.
- **Files that can't be used** are listed in Settings with the reason. That covers files that aren't DLLs, DLLs without the entry function, plugins built for another interface version, and a second plugin with an id that is already taken.
- **Another plugins folder:** the `RUSTYSALAMANDER_PLUGINS` environment variable names it. This is useful while developing (see [Testing](#testing)).
- **Dependencies:** while the `.spl` loads, Windows also searches the plugin's own folder for DLLs it links to. A library the plugin loads itself at run time should be loaded by absolute path from the folder given to `start` (the 7-Zip plugin does this for `7z.dll`).

## Quick start

1. **Create a library crate** whose only output is a DLL. Inside this repository, add it under `plugins/<name>` and to the workspace `members` in the root `Cargo.toml`:

   ```toml
   [package]
   name = "sal-plugin-mything"
   version = "0.1.0"
   edition = "2021"

   [lib]
   crate-type = ["cdylib"]

   [dependencies]
   sal-plugin-api = { path = "../../crates/sal-plugin-api" }
   # outside this repository:
   # sal-plugin-api = { git = "<repository URL>", tag = "<release>" }
   ```

2. **Implement the two traits and export the plugin:**

   ```rust
   use std::io;
   use std::path::{Path, PathBuf};
   use sal_plugin_api::{export_plugin, n_, FolderPlugin, Index, Plugin, Progress};

   pub struct MyThing;

   export_plugin!(MyThing);

   impl Plugin for MyThing {
       const ID: &'static str = "mything";
       const NAME: &'static str = n_("My things");
       const DESCRIPTION: &'static str = n_("Shows *.thing files as folders.");
       fn start(_dir: &Path) -> Result<Self, String> {
           Ok(MyThing)
       }
   }

   impl FolderPlugin for MyThing {
       fn id(&self) -> &str { Self::ID }
       fn handles(&self, name: &str) -> bool { name.to_lowercase().ends_with(".thing") }
       fn can_write(&self, _file: &Path) -> bool { false }
       fn status(&self) -> String { String::new() }
       fn list(&self, file: &Path, _folder: &str) -> io::Result<Index> { todo!("read {}", file.display()) }
       fn extract(&self, _: &Path, _: &[String], _: &Path, _: &mut Progress) -> io::Result<()> { todo!() }
       // a read-only plugin: the program never calls these, because
       // can_write is false, but they must exist
       fn add(&self, _: &Path, _: &[(PathBuf, String)], _: &mut Progress) -> io::Result<()> { Err(io::ErrorKind::Unsupported.into()) }
       fn delete(&self, _: &Path, _: &[String], _: &mut Progress) -> io::Result<()> { Err(io::ErrorKind::Unsupported.into()) }
       fn rename(&self, _: &Path, _: &str, _: &str, _: &mut Progress) -> io::Result<()> { Err(io::ErrorKind::Unsupported.into()) }
       fn mkdir(&self, _: &Path, _: &str, _: &mut Progress) -> io::Result<()> { Err(io::ErrorKind::Unsupported.into()) }
   }
   ```

3. **Build and install it:**

   ```powershell
   cargo build --release -p sal-plugin-mything
   mkdir target\release\plugins\mything
   copy target\release\sal_plugin_mything.dll target\release\plugins\mything\mything.spl
   ```

4. **Run `rustysalamander.exe`** and check Settings → Plugins. Press Enter on a `.thing` file.

## Folder plugins: concepts

**Virtual paths.** A path that goes through a file a plugin handles, such as `C:\data\a.zip\docs\report.txt`, is split by the program into:

- **the file:** `C:\data\a.zip`, a real file on disk;
- **the inner path:** `docs\report.txt`. Inner paths are `\`-separated, have no leading separator, and the root of the file is the empty string `""`.

Plugins only ever see the file and inner paths. `sal_plugin_api::join_inner(base, name)` builds inner paths, and `under(path, folder)` tests "is this inside that folder".

**Connections.** A connection a plugin opened (see [Commands, forms and connections](#commands-forms-and-connections)) has a virtual root instead of a file: `\\?\scp\me@host`, which no file system has. The panel shows it as `scp://me@host/…`, and the plugin gets the root as `file`, with inner paths below it as usual. `sal_plugin_api::mount_of(path)` splits a root (or a path inside one) into its scheme, authority and inner path.

**The index.** `list` returns an `Index`: a flat `Vec<Item>` of items, in any order. The program builds the folder tree from it. There are two ways to list:

- **Everything at once** (`complete: true`), for a file read in one go, like an archive. The program keeps the index and calculates folder sizes from it.
- **One folder at a time** (`complete: false`), for a server or anything large. `list` gets the folder the panel opens and returns at least its children. Folder sizes are then unknown.

- **Folders may be implicit.** If the index has `a\b\c.txt` but no item for `a` or `a\b`, both folders still appear. A folder item is needed only to carry a date or attributes, or for an empty folder.
- **Folder sizes** are computed by the program from the files inside them. Report `size: 0` for folders.
- **`Item::index`** is the plugin's own number for the item, such as its position in the archive or a line number. The program doesn't interpret it, but keeps it in the index for the plugin's use. `None` is fine.

**When `list` is called.** A complete index is read when the panel opens the file, and again only when the file's modification time or size changes. A folder of a connection is listed every time the panel shows it, and on Ctrl+R; connections aren't polled for changes. Listing runs on the UI thread, so it should be reasonably fast.

## The `Plugin` trait

`Plugin` is how the DLL describes itself and starts. The `export_plugin!` macro needs it.

| Item | Meaning |
|---|---|
| `const ID` | Unique, stable id, saved in the configuration. Lowercase ASCII is recommended. Never change it after release, or users' "off" settings are lost. |
| `const NAME` | Short name for Settings, in English, marked with `n_` (see [Translations](#translations)). |
| `const DESCRIPTION` | One or two sentences, in English, marked with `n_`. |
| `const VERSION` | The plugin's own version, a semantic version: `env!("CARGO_PKG_VERSION")`. It is independent of the program's; Settings shows it and the update check compares it. |
| `const PROGRAM_MIN`, `const PROGRAM_MAX` | The oldest and newest RustySalamander versions the plugin works with (both included); empty, the default, for no limit. See [Versions and updates](#versions-and-updates). |
| `const UPDATES` | Where newer versions are published (`Updates { repo, tag, changelog }`); the default `Updates::NONE` means nowhere. See [Versions and updates](#versions-and-updates). |
| `fn start(dir) -> Result<Self, String>` | Called when the plugin is turned on. `dir` is the plugin's folder. Load libraries from there. Save files only in `sal_plugin_api::data_dir(dir)`: that is `dir` itself (the program is portable), or `%APPDATA%\RustySalamander\plugins\<folder name>` once the user switched the program to multi-user mode (create it before writing). Never write to `%APPDATA%`, the registry or anywhere else on your own. To remember small choices between sessions (a window's toolbar), use `sal_plugin_api::settings::Settings::load(dir)`: it reads and writes `settings.toml` there, and saves each value as soon as it changes (`set_bool`, `set`); a copy shares the values, so windows on their own threads can each hold one. Check what the user types into your forms before using it: refuse control characters where a protocol has lines (an FTP command ends at a line break), and quote what goes into a shell command (the SCP plugin's `quote`). On failure, return a message telling the user what is wrong and how to fix it (e.g. "7z.dll is missing in …"). It is shown in Settings, so translate it. |

The program reads `ID`, `NAME`, `DESCRIPTION`, `VERSION` and `UPDATES` without calling `start`, even for plugins that are turned off. Keep them `const`.

## The `FolderPlugin` trait, method by method

All methods take `&self` and may be called **from several threads at once**: the UI thread lists, while background jobs extract or add. The trait requires `Send + Sync`. Keep the plugin stateless, as the example does, or protect shared state with a `Mutex`.

| Method | Called when | Contract |
|---|---|---|
| `id()` | Often | Return `Self::ID`. |
| `handles(name)` | For every file name the user opens or a path passes through | Decide **by name only** (usually the extension); it must be fast. `name` has no folder. Returning true for a file the plugin then can't read is fine: the user gets the `list` error. |
| `can_write(file)` | Before any change, and while items are dragged over the panel | Whether this file's contents can be changed. If false, the program refuses to add, delete, rename and create folders, the panel takes no dropped items, and the other methods are never called for that file. Copying and dragging out still work. |
| `status()` | When Settings → Plugins is shown | One line about the plugin's state (e.g. the library it loaded), or empty. |
| `list(file, folder)` | When the panel opens the file or a folder of a connection | Return the items: everything (`complete: true`) or at least `folder`'s children. Fail with `NotFound` when `folder` isn't a folder. Errors are shown to the user. |
| `extract(file, items, out, progress)` | F5/F6 out of the file, and F3/F4/Enter on an item (extracted to a temporary folder first) | Write each item in `items` to `out\<inner path>`, creating folders as needed. A folder in `items` means the folder **with everything inside it**, and an empty folder must still be created. `out` exists and is empty. |
| `stream(file, items, sink)` | Items dragged out of the window are read by Explorer or another program (interface 8) | Send each **file** in `items` (folders with everything inside them) to `sink`: `begin(inner, size)`, then its bytes with `write`. Optional, but implement it whenever you can read an item's contents: see [Dragging out: files on disk](#dragging-out-files-on-disk). |
| `add(file, items, progress)` | F5/F6 into the file | `items` is a list of `(path on disk, inner path)` pairs. Folders on disk come with their contents. An item already at that inner path is **replaced**: the program has already asked the user about conflicts. If `file` doesn't exist yet, create it. |
| `delete(file, items, progress)` | F8 inside the file, and after a move out of it | Remove the items, folders with their contents. |
| `rename(file, old, new, progress)` | F2 inside the file | Rename `old` to `new` (both inner paths). A folder's contents move with it. If `new` exists, fail with `AlreadyExists`. |
| `mkdir(file, inner, progress)` | F7 inside the file | Create the folder `inner`; fail with `AlreadyExists` if something is there. |
| `commands()` | When the Plugins menu opens | The plugin's menu commands (optional; none by default). |
| `run(command, values)` | A menu command is chosen, or a form's OK | What to show next: see below. Runs on a background thread. |
| `close(root)` | The user disconnects, the plugin is turned off, or the program ends | Release the connection with this root. |
| `marks(file, folder)` | When the panel lists a folder of the plugin (interface 7) | How items compare to another side: `(name, ItemMark)` pairs for the items in `folder` (optional; none by default). The program colors the rows. See [Two panels](#two-panels). |
| `openers()` | When F3/F4 is pressed, and for Settings → Plugins | The plugin's viewers and editors (optional; none by default). |
| `open_file(opener, file, options)` | F3/F4 on a file an opener matches | Show the file in a window of your own and return at once. See [Viewers and editors](#viewers-and-editors). |

**How the program combines them:**

- **Copy out:** `extract` into a temporary folder, then the normal copy engine moves the files to the target and asks about conflicts there.
- **Move out:** the same, followed by `delete` of the items that were moved. Nothing is deleted if the user cancelled or skipped anything.
- **Copy in:** `list` to find conflicts, the user's answers, then a single `add` call.
- **Copy between two files** (of the same or different plugins): `extract` from one, then `add` to the other.
- **View or edit (F3/F4/Enter):** `extract` of one item into a temporary folder, then the file opens from there. Changes to that copy don't go back into the file.
- **Drag out of the window:** `list` of each folder as the program the items are dropped on looks into it, then `stream` of the dragged items when it reads the first of their files; `extract` into a temporary folder for a plugin without `stream`.

**Changing a file safely.** Write the new version next to the old one and rename it over the original only when everything has succeeded. The 7-Zip plugin writes `.{name}.{pid}.new`; the example writes `<name>.filelist.new`. A failed or cancelled change then leaves the user's file untouched, and the program relies on this.

## Dragging out: files on disk

Items dragged out of the window onto Explorer, the desktop or another program go there as **files on disk**, through Windows' *Projected File System* (ProjFS, an optional Windows feature). The program mounts the plugin's file or connection in a folder under `%TEMP%\RustySalamander`, and the drag carries the items' paths in that folder, like any files. Windows asks the program for a folder's contents only when something looks into it, and for a file's bytes only when something reads it; what was read stays there until the program ends. So nothing is read until the drop, only what the target copies is read, and programs that take only paths (editors, upload fields) take them too. The items are always copied, never moved.

The program does all of the Windows side for every plugin (`crates/sal-app/src/plugins/mount.rs`); a plugin writes nothing for Windows. What happens for a drag of `docs` out of an archive:

1. The pointer leaves the window: the program mounts the archive (once per archive, reused while it is unchanged; a changed archive gets a new mount) and hands Windows the path `…\a.zip\docs`.
2. The target looks into `docs`: `list(file, "docs")` (or the complete index, once), and the same for each folder below as it is looked into.
3. The target opens the first file: `stream(file, ["docs"], sink)` on a thread of its own. Every file under `docs` arrives through `sink`, in your order; each goes straight to the target if it is reading that file, or waits in a spool until it does.
4. The target opens a file outside the drag (a thumbnail, say): `stream(file, [that file], sink)`.
5. The program ends: the mount is removed with what was read.

A plugin provides the folders through `list`, as for its panel, and the bytes through `FolderPlugin::stream`:

```rust
fn stream(&self, file: &Path, items: &[String], sink: &mut dyn Sink) -> io::Result<()> {
    for f in self.files_under(file, items)? {          // folders with everything in them
        let mut r = self.open(file, &f.path)?;
        if !sink.begin(&f.path, f.size) {               // not wanted: next one
            continue;
        }
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = r.read(&mut buf)?;
            if n == 0 {
                break;
            }
            if !sink.write(&buf[..n]) {                 // the program stopped: stop too
                return Err(io::Error::new(io::ErrorKind::Interrupted, tr("Cancelled.")));
            }
        }
    }
    Ok(())
}
```

- **What to send.** `items` are inner paths, like `extract`'s; a folder means every file inside it, at any depth. Send **files only**, each once, under its full inner path; the program knows the folders from `list`. `size` is the file's size as `list` gave it.
- **In your own order.** Send the files in whatever order is quickest for you: an archive's own order (the 7-Zip plugin lets `7z.dll` decode a solid archive once, front to back), the order a server sends them in (the SCP plugin receives a whole folder through one `scp -r -f`). The target reads them in its own order: the program hands a file straight to the target when it is reading it, and keeps one sent before it is read until it is (up to a limit, then the plugin waits in `begin`). The dragged items are sent in one run.
- **`begin` returning false** means that file isn't wanted (the target already has it): send none of its bytes and go on with the next. A plugin that must read past it anyway (a stream, a solid block) reads and discards.
- **`write` returning false** means the program stopped (it is ending): return `Interrupted` at once. A `write` the target no longer wants is taken and dropped, so finish the file.
- **The program may call `stream` with a single file**, when something reads a file outside the drag.
- **It runs on a thread of its own**, so it may block (a server); `begin` and `write` block while the target is behind.
- **Without `stream`** (the default returns `Unsupported`, as do plugins built for interface 7 or earlier), the program extracts the items with `extract` into a temporary folder when the first file is read, and serves them from there. It works, but the target waits for the whole extraction, so **every plugin that can read an item's contents should implement `stream`**. It is usually a dozen lines next to `extract`: the example plugin's is in `plugins/example-filelist`.

Items that have a `real_path` (search results, compared folders) go out as those files on disk, without a mount, and a comparison's placeholders stay in the window. Those panels also put the real files on the clipboard and use them for the context menu and Properties; see `real_path` under [Results windows](#results-windows).

**Dropping into the plugin's panel** needs nothing extra: items dropped on it (from a panel or another program) go through the Copy dialog to `add`, as F5 does. A panel whose `can_write` is false, and search results, take no drops.

**ProjFS has to be turned on** (*Turn Windows features on or off* → *Windows Projected File System*, or `Enable-WindowsOptionalFeature -Online -FeatureName Client-ProjFS` as administrator). When it is off, dragging a plugin's items out of the window tells the user so and suggests F5 or the other panel; dragging within the window works either way. Names Windows can't have (with `:` or `?`, say) aren't in the mount.

## Commands, forms and connections

A plugin can add commands to the **Plugins** menu (`commands()`), each with an id and a translated label; a label ending with `…` promises a dialog. Choosing one calls `run(id, values)` on a background thread, so it may take a while, such as connecting to a server. The status bar says the plugin is working, and only one plugin command runs at a time. `run` returns a `Reply`:

| `Reply` | The program |
|---|---|
| `Done` | Does nothing more. |
| `Message(text)` | Shows the text in a message box titled with the plugin's name. |
| `Form(form)` | Shows the form as a dialog. OK runs `form.command` with the values entered. |
| `Mount(mount)` | Opens the connection in the active panel, at `mount.folder`. |
| `Results(results)` | Opens a results window for the connection `results.mount`, titled `results.title`, which the plugin may still be filling (see [Results windows](#results-windows)). |
| `Panels(panels)` | Opens two connections side by side, `panels.left` in the left panel and `panels.right` in the right (interface 7; see [Two panels](#two-panels)). |

An error from `run` is shown as a message, except `Interrupted`.

**Forms.** A plugin never opens windows: it *describes* a dialog, and the program draws it like its own (theme, fonts, Enter and Esc, the window placement). A `Form` has a title, the OK button's label, the command OK runs, and `fields`, one per row:

| `FieldKind` | Shown as | Value |
|---|---|---|
| `Text` | a text box | the text |
| `Password` | a text box showing dots | the text; the program never saves it |
| `File` | a text box with a Browse… button (the Windows "Open" dialog) | the path |
| `Folder` | a text box with a Browse… button that picks a folder | the path |
| `Choice(options)` | radio buttons, one per `(value, label)` | the chosen value |
| `Check` | a check box | `"1"` or `""` |
| `Note` | text to read (`label`), no input | — |
| `Hidden` | nothing | passed back unchanged |

`enabled_if: Some((id, value))` greys a field out unless another field has that value. For example, the SCP plugin enables its key file only when "Private key" is chosen. From RustySalamander 0.9.2, `value` can list several values separated by `|` (`"ftp|ftps"`), and a `Choice` that is greyed out counts as its first option for the fields that depend on it, so conditions chain: the FTP / SFTP plugin enables "Sign in with" only for SFTP, and its key fields (enabled when it is "key") stay off for FTP even when the key was picked before, while the password field (enabled when it is "password") stays on. A greyed-out choice shows its first option; the value the user picked stays in the values `run` gets, so check what applies there too. `sal_plugin_api::ui::enabled_fields` tells which fields are enabled, the same way the program does. Plugins that use these need `PROGRAM_MIN` 0.9.2-beta: older programs compare `value` as one whole text. `Hidden` fields carry state from one form to the next. The SCP plugin's "unknown server" question carries everything entered before, plus the fingerprint the user is asked to accept.

**Values.** `run` gets the form's values by field id, plus some that the program adds:

- `panel`: the active panel's path;
- `mount`: the root of this plugin's connection shown there, if any (`sal_plugin_api::ui::mount_value`);
- `side`: which panel is active, `left` or `right`;
- `cursor`: the path of the item under the active panel's cursor (empty on `..`);
- `selected`: the paths of the items selected in the active panel, as an encoded list (`sal_plugin_api::ui::decode`);
- `other`, `other_cursor`, `other_selected`: the same for the other panel;
- `owner`: the program's window handle as a number; pass the values on to `sal_window::Windows::open` and a window the command opens appears over the program's window, on the same monitor (from RustySalamander 0.9.1);
- how the program looks, as viewers get it in `options` (see [Viewers and editors](#viewers-and-editors)): `theme`, `ui_font`, `mono_font`, `scrollbars`, `accent_light`, `accent_dark`, `accent`, `animations`; `sal_window::Windows::open` applies them, so a window the command opens matches the program (from RustySalamander 0.9.5). A form field with one of these ids keeps its own value. Keep a copy if the plugin opens windows later, while a file operation runs (a question).

`side` and the values after it come from interface 7; older programs don't send them, so read them with a default.

**Connections.** `Reply::Mount(Mount { scheme, authority, folder })` opens a connection:

- `scheme` is a short lowercase name (`scp`);
- `authority` says where it goes (`me@host:2222`) and must not contain `\` or `/`;
- `folder` is the inner path to start in (`home\me`).

The program remembers the connection and shows it in the active panel. The file operations then reach the plugin with `Mount::root()` as `file`. The menu offers **Disconnect** for a panel showing a connection. Disconnecting, turning the plugin off or quitting calls `close(root)`, and panels showing the connection go back to the folder they showed before. A plugin keeps its connections itself, typically in a `Mutex<HashMap<authority, Connection>>`.

### Keyboard shortcuts

Every command of the Plugins menu can be given keys by the user in **Settings → Plugins**, under the plugin's description; from then on, pressing them in the panels runs the command exactly as the menu does (`run(id, values)` with the values above). The Plugins menu shows each command's first key.

A plugin can also give its commands keys of their own with `hotkeys()` (interface 10, RustySalamander 0.9.17-beta):

```rust
fn hotkeys(&self) -> Vec<Hotkey> {
    vec![
        // the menu command "compare", with a key until the user changes it
        Hotkey { command: "compare".into(), label: String::new(), keys: vec!["Ctrl+Shift+K".into()] },
        // a command that isn't in the Plugins menu, with no key yet: the user may give it one
        Hotkey { command: "swap".into(), label: tr("Swap the compared sides"), keys: Vec::new() },
    ]
}
```

- `command` is the id `run` gets; `label` (translated) names it in Settings, empty for the label of the menu command with that id.
- `keys` are written as Settings writes them: `Ctrl`, `Alt`, `Shift` and a key joined with `+` (`Alt+F9`, `Ctrl+Shift+K`, `Ctrl+Backslash`). Case doesn't matter.
- The program's own shortcuts win over a plugin's, and of two plugins the one listed first in Settings wins; Settings marks such a key in red and says what it collides with. Pick keys the program leaves free (Settings → Keyboard shortcuts lists them).
- `hotkeys()` is asked for when the plugin starts and when the language changes, so labels can be translated with `tr`.

The user's keys are kept apart from the program's configuration, in `shortcuts.toml` in the plugin's own folder (in its folder under `%APPDATA%\RustySalamander\plugins` in multi-user mode, like everything else it saves; see `data_dir`), and only where they differ from the plugin's, in a table named by the plugin's id (plugins side by side in one folder share the file, each in its own table):

```toml
[compare]
compare = ["Alt+F9"]   # instead of Ctrl+Shift+K
swap = []              # no key at all
```

Updates of the plugin keep the file. A key the plugin adds in a newer version reaches users who haven't changed that command's keys.

### Results windows

`Reply::Results(Results { title, name, mount, flat, again })` is for work that fills a connection while the user watches, such as a search. The program registers the connection like `Reply::Mount` does, but instead of opening it in a panel it opens a results window: a list of every item `list(root, "")` returns (name, folder, size, date; sortable), refreshed while the plugin works, and the buttons **Go to file**, **Show filtered folders** (the connection in the active panel), **Show all in one list** (the connection `flat`, if not empty), **Stop**, **New search…** (runs `again`, if not empty), **Refresh** (runs `refresh`, if not empty, with `results` set to the root of `mount`; it must fill the same connections again) and **Close**. A new `Results` reply replaces the window's results as if the window was closed (each connection no panel shows is closed). A session keeps the last 10 results; older ones are closed.

`flat` is the authority of a second connection of the same scheme with the same results in one list (the search plugin uses `<n>-list`). The program registers both, and closing the window closes each one no panel shows. Each is closed once (`close(root)`), so a plugin keeping one job behind both counts them. Results connections are listed under **Searches** in the drive selector and the Plugins menu, by `name` (a short name such as `*.txt "hello" · Documents`; the title when empty), and offered for **Close** instead of Disconnect. In the window, Open (Enter, double-click), F3 and F4 open, view and edit the item's `real_path`.

Three methods of `FolderPlugin` serve it; each has a default, so other plugins ignore them:

- `activity(root) -> Activity { running, text }`: what the plugin is doing for the connection. The window shows `text` as its status line and asks again every 0.4 s while `running`, then every 3 s.
- `stop(root)`: the window's Stop button. Keep what was done so far.
- `real_path(file, inner) -> Option<PathBuf>`: the file on disk an item stands for. Go to file shows it in its folder, and Enter, F3 and F4 open, view and edit that file itself instead of a temporary copy (in any connection or archive whose items have one). In a panel, the clipboard (Ctrl+C, Ctrl+X), Copy full paths, the context menu, Properties and a drag out of the window use these files too; items without one are left out.

**The context menu.** In a panel showing one of the plugin's connections or archives, a right-click on items that aren't files on disk (no `real_path`), or on the background, shows the plugin's `item_commands()` on items (what is done to one, such as Format the tape… or Eject the tape…; when it returns `None`, every command of `commands()`), and `commands()` on the background, as in the Plugins menu. `item_commands()` rides along with `commands()` through the interface, so a plugin that has it still works in programs before 0.9.9-beta, which ignore it. The command runs with `cursor` and `selected` of that panel, so a command that works on items (format a tape, eject it) takes them from there.

**A command that takes long** (importing tapes, connecting): `run` keeps running on its thread, while commands of other plugins run too (a plugin gets one command at a time). The status bar shows a line per running command, with **Cancel**:

- `activity(Path::new(""))` (the empty root) is asked for every 0.25 s from another thread: `text` is shown ("LTO tape catalog: LTO003L5 is in \\.\Tape0: reading its LTFS volume…"); empty text shows "working…". It must not wait for the command (keep the text in its own `Mutex`).
- `stop(Path::new(""))` is Cancel: stop at the next point you can and return. An `Interrupted` error, or any error after Cancel, is shown as nothing; a `Message` (what was done before Cancel) is shown.

A plugin that implements neither still runs side by side with others; its line says "working…" and Cancel has no effect on it.

A search runs on a thread of the plugin's own, started by `run`, which returns at once. The search plugin keeps its searches in a `Mutex<HashMap<authority, Arc<Job>>>`, with atomic counters and a `Mutex<Vec<Found>>` the search thread fills and `list` and `activity` read.

**Security.** Passwords reach the plugin only in `values`; don't log them, put them in error messages, or save them (the SCP plugin saves the last server, port, user and key path, never a password). Check what a server proves about itself (the SCP plugin verifies host keys against `known_hosts` and asks before trusting a new one), and treat every name a server sends as untrusted (see [Rules and pitfalls](#rules-and-pitfalls)).

### Two panels

`Reply::Panels(Panels { name, left, right, refresh })` opens two connections of the plugin at once, one in each panel, for showing two things against each other (the Compare plugin shows two folders compared). The program registers both like results (listed in the drive selector and the Plugins menu under **Comparisons** by `name` plus ` (left)` or ` (right)`, with a comparison icon, **Refresh** running `refresh` with `results` set to the side's root, and **Close**), and links them. There is one such pair at a time: a new `Panels` reply first closes the pair before (both sides, whichever plugin opened it). The two are linked:

- each side stays in its own panel: the drive selector offers a panel only its own side, and a side shown in the other panel is replaced by the same folder of the panel's own side;
- going into a folder or up in one panel takes the other to the same inner path, if the other side has it (`list` may list placeholders so it does);
- refreshing one refreshes both, and closing one closes both (each side is closed once with `close(root)`, so a plugin keeping one job behind both counts them).

`marks(file, folder)` colors the rows: `Same` (no color), `Different` and `Newer`/`Older` (amber), `OnlyHere` (green) and `Missing` (grey text, no size: a placeholder for what only the other side has). Copying an item onto a `Missing` placeholder asks nothing, since nothing is really there. Marks are asked for each time the panel lists the folder, so update them when the files change (after `add`, `delete` and `mkdir`). An item whose `real_path` is `None` (a placeholder) can't be opened or copied out; `extract` should fail with a message saying why.

## Viewers and editors

Any plugin can open files for the user: `openers()` returns its viewers (`OpenKind::View`, F3) and editors (`OpenKind::Edit`, F4), each with an id, a translated label and the file names it takes (`masks`: `*.txt;*.log`, `*` for any file). On F3 or F4 the program picks the first plugin, in the order of Settings → Plugins, with an opener of that kind matching the file's name, and calls `open_file(opener id, file, options)`; a program the user chose in Settings comes first, and without an editor plugin F4 opens Notepad.

- **`file` is always a file on disk.** An item inside an archive or on a server is extracted to a temporary folder first; `options["temporary"]` is `1` then, and changes to it are not saved back.
- **`options`** say how the program looks, so the window can match it: `theme` (`system`, `light`, `dark`), `ui_font` and `mono_font` (font names, empty for the default), `scrollbars` (`solid`, `floating`), `accent_light` and `accent_dark` (the accent colors of the light and the dark theme as `#rrggbb`, empty for the theme's own; `sal_ui::apply_accent` applies them), `animations` (`on`, `off`: fading in and smooth scrolling; `sal_ui::apply_animations`; not sent before RustySalamander 0.7.1, so treat a missing value as `on`), `owner` (the program's window handle as a number; `sal_window::Windows` opens its windows over it, on the same monitor; not sent before RustySalamander 0.9.1).
- **Return at once.** `open_file` runs on the program's UI thread: hand the file to your window and return; don't wait for the window to close.
- **The window is yours.** This is the one place a plugin shows UI of its own. The Viewer and Compare plugins use the `sal-window` crate (interface 9): the plugin runs the window's egui, without anything that draws, and the program shows the window and draws what it hands back (`HostApi::open_window`, `abi::WindowFns`), so a plugin carries no graphics of its own. The content is made on a thread of its own and its frames run on the program's user-interface thread, so it must be `Send`. `sal-ui` gives it the program's fonts and scroll bars, and `sal_ui::layout` its spacing: a toolbar in `bar_frame` with `controls`, the content in `content_frame`, so the window lines up like the program's own (the `sal-window` crate applies the common button padding). A question in your window ends with `sal_ui::layout::buttons`, given the button Enter presses (`Some(index)`), which is then tinted with the accent color like the program's default buttons; make Enter do exactly that. Close your windows in `Drop`, which runs when the plugin is turned off.
- **A modal window:** `sal_window::Windows::open_modal` opens a window the program's main window waits for: it takes no input until the window closes (a warning that must be read before a job goes on). Use it sparingly; questions asked while a job runs are usually better left non-modal, so the person can look around first. From RustySalamander 0.9.10; an older program shows the window without making it modal.

## Versions and updates

A plugin has its **own version** (`Plugin::VERSION`), apart from the program's, and is released on its own. In this repository each plugin's crate has its own `version` in its `Cargo.toml` and its own `CHANGELOG.md`, with a `## <version> (<date>)` heading per version.

`Plugin::UPDATES` says where releases are published, and the program's update check (Help → Check for updates, and at start-up) looks there too:

- **`repo`**: the GitHub repository, `owner/name`. The plugins in this repository use `nocturneop15/RustySalamander`; a plugin in a repository of its own names that one.
- **`tag`**: what the tags of the plugin's releases start with, followed by the version: `viewer-v` → `viewer-v0.6.0`. The program's own releases are `v<version>`.
- **`changelog`**: the changelog's path in the repository (`CHANGELOG.md`). The update window shows the sections between the installed version and the new one, read at the release's tag.

**Program versions:** a plugin built for a newer interface (`stream` came with interface 8) loads only in programs that have it; the program skips it otherwise and says why. A plugin that needs something only newer programs have sets `Plugin::PROGRAM_MIN` (`"0.7.0"`), and one that is being phased out sets `Plugin::PROGRAM_MAX`, the newest program it works with, itself included. Empty, the default, means no limit. A program outside the range doesn't load the plugin and lists it in Settings with the reason ("needs RustySalamander 0.7.0 or later (this is 0.6.0-alpha)"). Versions compare as semantic versions, so `0.7.0-alpha` comes before `0.7.0`.

**A release** of a plugin has one zip, named `<id>-<version>-api<interface>.zip` (`viewer-0.6.0-api6.zip`), holding the plugin's folder: the `.spl`, its libraries, `lang`, licenses and the changelog. The interface number is `abi::VERSION` the plugin was built for; the program only offers a zip for an interface it has. Several zips for different interfaces may be attached to one release.

**Its notes** say which program versions it works with, so the update check knows before downloading: a line `<!-- rustysalamander-program: <PROGRAM_MIN> .. <PROGRAM_MAX> -->` (either side empty for no limit; no line, no limit). An update the running program is outside of is shown greyed, with the reason, and isn't installed by Update all.

**Installing:** the zip is unpacked into `plugins\.updates\<folder>`, and the next start copies it over the plugin's folder before the plugins are loaded (the DLL is in use while the program runs). Files the plugin saved in its folder stay. A plugin installed for the first time (Settings → Plugins → **Install**) goes straight into `plugins\<id>` and is loaded at once, with no restart.

**Settings → Plugins** lists every plugin: those installed, the official ones, and those of repositories the user added, each marked **Official** or **Custom**, installed or not, on or off. The one selected shows on the right, with Install, Update to … and Uninstall…, and its settings (the files it opens, its shortcuts, its state). **Uninstall** turns the plugin off at once; the next start moves its folder to `plugins\.uninstalled\<folder>` (or deletes it, with what it saved, when the user ticks that), and installing it again offers to bring back what it saved.

**Official plugins** are listed in `plugins/official.toml` in this repository: id, tag, changelog, the name and a sentence about it per language, and `repo` (`owner/name`) when its releases are in a repository of its own rather than this one. Settings → Plugins reads that file from the main branch (and keeps a copy as `plugins\.official.toml` for when GitHub can't be reached), so a new official plugin reaches programs already out there by being released and added to the list; no new program is needed. (Programs from 0.9.2-beta to 0.9.22-beta offered the listed plugins in the update window instead.) A test (`the_official_list_matches_the_plugins`) checks the list against the plugins' own `UPDATES`.

**A plugin in a repository of your own:** put a file `rustysalamander-plugin.toml` at the root of its GitHub repository, describing the plugin as `official.toml` describes one (without `[[plugin]]`):

```toml
id = "mytool"                       # its folder in plugins; lowercase letters, digits, -
tag = "mytool-v"                    # what its release tags start with (default: <id>-v)
changelog = "CHANGELOG.md"          # its changelog in the repository
name = { en = "My tool", cs = "Můj nástroj" }
description = { en = "Does one thing well." }
key = "RWQ…"                        # optional: the minisign public key its releases are signed with
```

Release it like an official plugin (tags `<tag><version>`, a zip `<id>-<version>-api<interface>.zip`, the program range in the notes), with `UPDATES` pointing at the repository. A user adds the repository in Settings → Plugins → **Add repository…** (`owner/name` or its address); the plugin is then listed as Custom, marked as not checked by RustySalamander, and installing it asks once. **Signing** is optional but recommended: sign each zip with [minisign](https://jedisct1.github.io/minisign/) (`minisign -S -m mytool-1.0.0-api11.zip`) and attach the `.minisig` file next to the zip in the release. With a `key` in `rustysalamander-plugin.toml`, the program keeps that key at the first install from the repository and from then on installs and updates only zips with a valid signature by it; a key that changes later is refused, as the repository may then be in someone else's hands.

## Errors, progress and cancelling

Methods return `std::io::Result`. The error's **kind** crosses the interface as a code, and its **message** (`to_string()`) is shown to the user as it is. Write messages for people, and translate them.

| `io::ErrorKind` | What the program does |
|---|---|
| `Interrupted` | Treats the operation as **cancelled by the user**: no error message. Return it when `progress` returned false. |
| `AlreadyExists`, `NotFound`, `PermissionDenied`, `InvalidData`/`InvalidInput` | Keeps the kind, so tests and future features can tell them apart. |
| anything else | Shows the message. |

**Progress.** Each changing method gets `progress: &mut Progress`, a `FnMut(done, total) -> bool`.

- Call it regularly with **bytes** done and total. The program shows them in the operation's progress window, and `done == total` marks the end.
- If it returns **false**, the user cancelled: stop as soon as possible, leave the file as it was, and return `ErrorKind::Interrupted`.
- The call **blocks** while the user keeps the operation paused. That is how pause works, so don't call it while holding a lock other threads need.
- A plugin that can't measure bytes may report items instead (e.g. `progress(i, n)`), as the example's `add` does.

**Panics** are caught at the interface and reported as "the plugin failed: …". Don't rely on that: a panic can leave half-written files behind.

## Translations

The program translates a plugin's texts from the plugin's own `lang` folder, in the same format as the program's language files:

```toml
[language]
code = "cs"
name = "Čeština"
plural = "cs"

[strings]
"File lists" = "Seznamy souborů"
"A file list can't contain folders." = "Seznam souborů nemůže obsahovat složky."
```

In code, from `sal_plugin_api`:

- **`n_("…")`** marks a constant text for translation without translating it: the `NAME` and `DESCRIPTION` constants, or texts kept in tables. The program translates `NAME` and `DESCRIPTION` itself.
- **`tr("…")`** translates a text now, into the language the user has chosen.
- **`trf("Cannot open {file}.", &[("file", &name)])`** translates, then fills in `{placeholders}`, in one pass: a value that contains `{…}` itself (a file named `{error}`) is put in as it is. Translators may move placeholders within the sentence.

Guidelines:

- Translate **whole sentences**. Never glue fragments together, because word order differs between languages.
- A text without a translation is shown in English, so partial translations are fine.
- Only texts in **string literals** passed to `n_`, `tr` or `trf` can be found by the tools below.

Inside this repository, `cargo test -p sal-app export_english_strings -- --ignored` writes each plugin's `lang/en.toml` from its source. The `language_files_match_the_code` test then fails when a language file lacks a string the code uses, or has one it no longer uses. Outside the repository, write `en.toml` by hand in the same format.

## Testing

**Unit tests** can call the plugin's methods directly, as ordinary Rust.

**Through the C interface.** To test exactly what the program will call, use the program's own wrapper:

```rust
use sal_plugin_api::abi::{HostApi, Str, StrOut, VERSION};

unsafe extern "C" fn translate(_: *mut std::ffi::c_void, msg: Str, out: *const StrOut) {
    (*out).send(msg.get()); // no translation in tests
}
static HOST: HostApi = HostApi { version: VERSION, ctx: std::ptr::null_mut(), translate };

let desc = unsafe { &*rustysalamander_plugin() }; // generated by export_plugin!
let plugin = unsafe { sal_plugin_api::host::start(desc, &HOST, Path::new(".")) }.unwrap();
// plugin is an Arc<dyn FolderPlugin>, just as the program sees it
```

`plugins/example-filelist/src/lib.rs` has a complete test written this way. It covers listing, copying out with progress, cancelling, streaming, copying in, deleting, and refused operations.

**Testing `stream`:** give it a `Sink` of your own that collects what arrives (the example plugin's test has one, a dozen lines): check that every file of a folder comes once, under its full inner path, with the size `list` gives and the same bytes as `extract`; that `begin` returning false skips a file; and that `write` returning false ends the call with `Interrupted`. To try it for real, turn on *Windows Projected File System*, drag a folder of your plugin's out of the program onto Explorer, and compare the copy with what F5 extracts.

**In the program.** Put the built `.spl` into a folder of its own and start the program with `RUSTYSALAMANDER_PLUGINS` pointing at that folder's parent. You don't need to copy anything next to the exe:

```powershell
$env:RUSTYSALAMANDER_PLUGINS = "D:\dev\myplugins"   # contains mything\mything.spl
target\release\rustysalamander.exe
```

Test with names outside the ASCII range (`složka 日本\soubor 🦎.txt`), large files, cancelling in the middle, the file opened in both panels, and dragging items out of the window.

## Building, installing and distributing

- **Toolchain:** the program is built with the `x86_64-pc-windows-gnu` Rust toolchain. A plugin can use the GNU or the MSVC toolchain, because only the C interface is shared, but it must be **64-bit**.
- **Debug or release:** both work with either build of the program.
- **Install:** copy the DLL as `plugins\<name>\<name>.spl`, with any libraries it needs and its `lang` folder. The program also loads loose `plugins\*.spl` files, but a folder per plugin keeps dependencies apart.
- **A repository of its own:** each official plugin is one (see their READMEs for the build, `package.ps1` for the zip and `.github/workflows/build.yml` for the automatic build); copy that layout for a new one. It depends on this repository's shared crates at a release tag. A plugin becomes official when it is listed in `plugins/official.toml`, and the program's release package takes its newest release (`tools\get-plugins.ps1`). The example plugin is deliberately not installed.
- **Releasing a plugin on its own:** raise `version` in its `Cargo.toml`, add the section to its `CHANGELOG.md`, and publish a release tagged `<tag><version>` with the zip `<id>-<version>-api<interface>.zip` (see [Versions and updates](#versions-and-updates)).
- **Licensing:** RustySalamander is GPL-2.0-or-later. A plugin is loaded into the program's process; take that into account when choosing its license. Ship the licenses of the libraries you bundle; the 7-Zip plugin includes 7-Zip's.

## Rules and pitfalls

- **Don't keep files open between calls.** Windows locks open files, and the program must be able to rename, move or delete the file at any time. Open, work, close, within one call.
- **Don't show any UI** (message boxes, dialogs) except the windows of your viewers and editors. Report problems through errors and `status()`. A plugin that blocks on a window blocks a file operation, or the whole program if it was called from the UI thread.
- **Load libraries quietly.** A damaged DLL makes `LoadLibrary` show a Windows "Bad Image" box that blocks until someone clicks it. Set `SetThreadErrorMode(SEM_FAILCRITICALERRORS)` around the call and restore it afterwards (see `plugins/sevenzip/src/library.rs`).
- **Never trust names inside the file.** Inner paths come from data you read. Reject `..` components, drive letters and absolute paths before writing `out\<inner path>` in `extract`.
- **Keep everything Unicode.** Use `Path`/`PathBuf` for disk paths (they round-trip every Windows name) and `String` for inner paths. Never go through ANSI code pages.
- **Long paths:** paths may exceed 260 characters, and Rust's `std::fs` handles that. A C library may need the `\\?\` prefix.
- **Thread safety:** see [the trait section](#the-folderplugin-trait-method-by-method). `list` may run while a background `add` is writing the same file. The write-then-rename pattern keeps that safe. Items dragged out of the window are served on Windows' threads: `list` and `stream` may run at the same time as each other and as the panel's own calls, and `stream` may run more than once at a time (the drag's run and a single file).
- **`stream` must match `list`.** The program serves a file with the size `list` gave it; a file that turns out shorter or longer than that is cut off or fails in the program it was dropped on. Send exactly the bytes `extract` would write.
- **The DLL is never unloaded** during a session, even when the plugin is turned off. `Drop` of your plugin type runs when it is turned off; release resources there.

## The C interface and versioning

`export_plugin!` generates the C interface from the traits, so Rust plugins never need to see it. It is documented in `sal_plugin_api::abi` for the curious and for plugins written in other languages:

- The DLL exports `const Descriptor *rustysalamander_plugin(void)`. The descriptor holds the interface version, id, name, description, a `start` function, and a table of functions (`VTable`) that each take the pointer `start` returned.
- Strings are UTF-8 pointer and length pairs (`Str`; send valid UTF-8: other bytes are replaced with `U+FFFD`, and the item can't be found by that name again); paths are UTF-16 pointer and length pairs (`Wide`). Neither is NUL-terminated, and both are borrowed for one call only.
- Strings and lists travel back through callbacks (`StrOut`, `ItemOut`) into memory owned by the caller, so each side frees only what it allocated.
- Functions that can fail return `0` or an error code (`ERR_*`) and send a message to the `error` callback.

`stream` passes a `SinkFn` (`begin` and `write` callbacks with the program's context), and an error of kind `Unsupported` crosses as `ERR_UNSUPPORTED`, so the program knows to fall back to `extract`.

Commands, replies, forms and values cross the interface as text: lists of strings, each encoded as `<length>:<bytes>,` (`sal_plugin_api::ui::encode`). This way forms can gain new kinds of fields without changing the function table.

**Versioning.** `abi::VERSION` is the interface version (now 10: `hotkeys` in the function table, the plugin's keyboard shortcuts; 9 added `open_window` and `repaint` in the host API, with `WindowFns`, for windows the program shows; 8 added `stream` in the function table, `SinkFn` and `ERR_UNSUPPORTED`; 7 added item marks, `marks` in the function table, and the reply `panels`; 6 added the program versions a plugin works with, `program_min` and `program_max` in the descriptor; 5 added the plugin's own version and update source, `openers` and `open_file`). From version 5 on, the interface only grows: a new version adds fields at the end of `Descriptor` and `VTable`, each documented with the version that added it, and the program keeps running plugins built for any version from `abi::MIN_VERSION` on. It reads a field or calls a function only when the plugin's version has it, and uses the trait's default otherwise. Plugins built for a newer interface than the program's, or older than `MIN_VERSION`, are skipped and listed in Settings with the reason. Plugins built for 4 or earlier must be rebuilt.

## Checklist

- [ ] `crate-type = ["cdylib"]`, 64-bit, `export_plugin!(YourType)`.
- [ ] Unique, stable `ID`; `NAME` and `DESCRIPTION` marked with `n_`; `VERSION` from `Cargo.toml`, and `UPDATES` if you publish releases.
- [ ] Viewers and editors: masks as narrow as the files you really open; `open_file` returns at once.
- [ ] `start` returns helpful, translated errors (missing library, wrong version).
- [ ] `handles` decides by name only and is fast (or returns false for a plugin that only opens connections).
- [ ] `list` returns a complete index, or the asked-for folder (`complete: false`), and `NotFound` for what isn't a folder.
- [ ] `stream` sends the files of `items` without a temporary copy, if the plugin can read their contents (items dragged out of the window are then read only as they are copied); `begin` false skips a file, `write` false stops.
- [ ] Menu commands have translated labels; forms use `Password` for secrets, which are never saved or logged.
- [ ] Keys in `hotkeys()`, if any, are ones the program leaves free.
- [ ] Connections are released in `close`; names from a server are checked before they become paths on disk.
- [ ] `can_write` is false for anything you can't change safely.
- [ ] `extract` handles folders recursively and empty folders, and rejects `..` in inner paths.
- [ ] Changes go through a temporary file and a final rename.
- [ ] `progress` is called and respected; cancelling returns `ErrorKind::Interrupted` and leaves the file unchanged.
- [ ] No open file handles between calls, no UI, no panics.
- [ ] `lang/en.toml` (and translations) next to the DLL.
- [ ] Tested with Unicode names, large files and cancelling, through the C interface and in the program.
