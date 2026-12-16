# 7-Zip archives plugin: changelog

> **Moved:** this plugin lives in its own repository now, [RustySalamander-7Zip](https://github.com/nocturneop15/RustySalamander-7Zip), with this changelog. The copy here stays only for programs that update to the release which moves an installed copy over; it is not updated any more.

The plugin's own versions, apart from the program's. Releases are tagged `7zip-v<version>` in this repository, RustySalamander-7Zip (before 0.6.2-alpha, in the RustySalamander repository).

## 0.6.2-alpha (2026-12-16)

- **Released from its own repository:** the plugin now lives in [RustySalamander-7Zip](https://github.com/nocturneop15/RustySalamander-7Zip), and its updates come from there; this release is the bridge that moves an installed copy over. Nothing else changed.

## 0.6.1-alpha (2026-12-15)

- **Fixed:** two changes of one archive at once (files dragged in while others are deleted from it) could lose one of them, or mix their output into a damaged archive: both wrote the new archive under the same name. Changes of one archive now wait for each other, each writing a file of its own.
- **Fixed:** a changed archive that couldn't replace the old one (open in another program) left its new copy, `.<name>.<n>.new`, beside it; it is removed now.
- **Fixed:** a changed archive could be left empty or damaged by a power cut just after the change: the new archive took the old one's place before its contents were on the disk. It is written to the disk first now.
- **Fixed:** an archive whose list of items 7-Zip couldn't read showed as an empty folder, with no error; it is an error now. A 7z.dll that can't say which formats it reads is reported as such, not as reading none.

## 0.6.0-alpha (2026-11-04)

- **Dragged out of the window, files are read only as they are copied:** the plugin streams them out of the archive in its own order (a solid archive is decoded once), with no temporary copy. Built for plugin interface 8 (`stream`): needs RustySalamander 0.9.0-beta or later.

## 0.5.2-alpha (2026-11-01)

- **Plugin interface 7:** built for interface 7 (RustySalamander 0.7.0-alpha and later), which lets plugins mark items and show two connections side by side; no change in what it does.

## 0.5.1-alpha (2026-11-01)

- **Plugin interface 6:** built for interface 6 (RustySalamander 0.6.0-alpha and later), which lets plugins say which program versions they work with; no change in what it does.

## 0.5.0-alpha (2026-10-31)

- **Its own version and releases:** the plugin has a version of its own and is updated on its own through Help → Check for updates. Built for plugin interface 5; no change in what it does.
