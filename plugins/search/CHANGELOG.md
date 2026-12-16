# Search plugin: changelog

> **Moved:** this plugin lives in its own repository now, [RustySalamander-Search](https://github.com/nocturneop15/RustySalamander-Search), with this changelog. The copy here stays only for programs that update to the release which moves an installed copy over; it is not updated any more.

The plugin's own versions, apart from the program's. Releases are tagged `search-v<version>` in this repository, RustySalamander-Search (before 0.5.8-alpha, in the RustySalamander repository).

## 0.5.8-alpha (2026-12-16)

- **Released from its own repository:** the plugin now lives in [RustySalamander-Search](https://github.com/nocturneop15/RustySalamander-Search), and its updates come from there; this release is the bridge that moves an installed copy over. Nothing else changed.

## 0.5.7-alpha (2026-12-15)

- **Fixed:** copying a large file out of the results couldn't be cancelled until the whole file was copied; it is copied a megabyte at a time now, Cancel stops it inside the file, and the half-copied file is removed.
- **Fixed:** a found folder with a link or junction to a folder inside it couldn't be copied (the link was copied as a file, which fails); it is copied as the folder it leads to (as Explorer does). A link leading back into the folder being copied is an error saying so, instead of copying without end.

## 0.5.6-alpha (2026-11-26)

- **Thousands of results quickly:** the results are kept as each view shows them and found by name at once, no longer worked out again, and every one of them looked at on disk, for each listing and for each item chosen. Copying, deleting or opening many of them, and showing them in a panel, no longer takes seconds or minutes. Files deleted outside the program leave the results within a few seconds (more rarely on a slow drive); deleted from the results, at once. Many results with the same name are numbered in the flat list without starting from 2 for each of them.

## 0.5.5-alpha (2026-11-24)

- **"Look in" is checked before anything is looked at there:** a device (`\\.\PhysicalDrive0`, `NUL`, `C:\x\CON\…`), a stream (`file:stream`), a drive without its folder (`C:x`) or a server's connection is refused with what is wrong, instead of being opened to see whether it is a folder. Folders on a disk and on a server are searched as before.

## 0.5.4-alpha (2026-11-03)

- **Find folders too is on by default:** a search finds matching folders as well as files unless you untick it.
- **A clearer form** (with RustySalamander 0.8.3-beta, which draws it): wider, labels in one left-aligned column, tick boxes with their text beside them, fields that reach the same right edge, and the notes in small type across the whole width.

## 0.5.3-alpha (2026-11-01)

- **The program's masks:** name masks are read as the program's Select by mask reads them: `;;` stands for a `;` in a name, and a mask that can't be read (`*.txt|`, `a<b`) gets a message saying where, instead of being guessed at. Matching many `*` no longer slows down on long names.
- **Results sorted alphabetically** in the user's language (with RustySalamander 0.7.3-alpha and later): names with accents among their plain letters, numbers by value.

## 0.5.2-alpha (2026-11-01)

- **Plugin interface 7:** built for interface 7 (RustySalamander 0.7.0-alpha and later), which lets plugins mark items and show two connections side by side; no change in what it does.

## 0.5.1-alpha (2026-11-01)

- **Plugin interface 6:** built for interface 6 (RustySalamander 0.6.0-alpha and later), which lets plugins say which program versions they work with; no change in what it does.

## 0.5.0-alpha (2026-10-31)

- **Its own version and releases:** the plugin has a version of its own and is updated on its own through Help → Check for updates. Built for plugin interface 5; no change in what it does.
