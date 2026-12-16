# SCP plugin: changelog

> **Moved:** this plugin lives in its own repository now, [RustySalamander-SCP](https://github.com/nocturneop15/RustySalamander-SCP), with this changelog. The copy here stays only for programs that update to the release which moves an installed copy over; it is not updated any more.

The plugin's own versions, apart from the program's. Releases are tagged `scp-v<version>` in this repository, RustySalamander-SCP (before 0.6.3-alpha, in the RustySalamander repository).

## 0.6.3-alpha (2026-12-16)

- **Released from its own repository:** the plugin now lives in [RustySalamander-SCP](https://github.com/nocturneop15/RustySalamander-SCP), and its updates come from there; this release is the bridge that moves an installed copy over. Nothing else changed.

## 0.6.2-alpha (2026-12-15)

- **Fixed:** copying a folder that holds a link (junction) to a folder it is in, to the server, ended the whole program (the copy went round the loop until it ran out of stack). It now stops with an error that names the folder.
- **Fixed:** a server was refused as having a changed key when the plugin's own `known_hosts` had an old key for it, even though `~/.ssh/known_hosts` had its current one. As in OpenSSH, a key is now trusted when any of the files has it, and refused as changed only when none does.

## 0.6.1-alpha (2026-11-11)

- **Connect form checked:** the server and user names may not contain control characters, and a server name is at most 253 characters.
- **Portable or per user:** the plugin keeps `known_hosts` and the last connection in its own folder, or in `%APPDATA%\RustySalamander\plugins\scp` once RustySalamander is in multi-user mode (0.9.6-beta). It no longer falls back to `%APPDATA%` by itself when its folder is read-only; the folder is made when a server's key is first remembered.

## 0.6.0-alpha (2026-11-04)

- **Dragged out of the window, files are read only as they are copied:** the plugin streams them from the server, a whole folder through one `scp -r -f`, with no temporary copy. Built for plugin interface 8 (`stream`): needs RustySalamander 0.9.0-beta or later.

## 0.5.2-alpha (2026-11-01)

- **Plugin interface 7:** built for interface 7 (RustySalamander 0.7.0-alpha and later), which lets plugins mark items and show two connections side by side; no change in what it does.

## 0.5.1-alpha (2026-11-01)

- **Plugin interface 6:** built for interface 6 (RustySalamander 0.6.0-alpha and later), which lets plugins say which program versions they work with; no change in what it does.

## 0.5.0-alpha (2026-10-31)

- **Its own version and releases:** the plugin has a version of its own and is updated on its own through Help → Check for updates. Built for plugin interface 5; no change in what it does.
