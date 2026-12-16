# FTP / SFTP plugin: changelog

> **Moved:** this plugin lives in its own repository now, [RustySalamander-FTP](https://github.com/nocturneop15/RustySalamander-FTP), with this changelog. The copy here stays only for programs that update to the release which moves an installed copy over; it is not updated any more.

The plugin's own versions, apart from the program's. Releases are tagged `ftp-v<version>` in this repository, RustySalamander-FTP (before 0.1.4-alpha, in the RustySalamander repository).

## 0.1.4-alpha (2026-12-16)

- **Released from its own repository:** the plugin now lives in [RustySalamander-FTP](https://github.com/nocturneop15/RustySalamander-FTP), and its updates come from there; this release is the bridge that moves an installed copy over. Nothing else changed.

## 0.1.3-alpha (2026-12-15)

- **Fixed:** copying a folder that holds a link (junction) to a folder it is in, to the server, ended the whole program (the copy went round the loop until it ran out of stack). It now stops with an error that names the folder.
- **Fixed:** a download cut short on the way (a proxy or firewall closing the data connection, a server whose disk filled up) while the server still reported success was taken as complete: the copy had only the first part of the file. A file that arrives with fewer bytes than the server listed is now an error, and the incomplete copy is removed.
- **Fixed:** an SFTP server was refused as having a changed key when the plugin's own `known_hosts` had an old key for it, even though `~/.ssh/known_hosts` or the SCP plugin's file had its current one. As in OpenSSH, a key is now trusted when any of the files has it, and refused as changed only when none does.
- **Fixed:** the list of accepted certificates (`known_certificates`) was rewritten in place, so a crash while saving could lose every certificate accepted before; it is now written whole beside it and put in its place, one connection at a time.
- **Fixed:** an IPv6 server typed with a port in brackets, `[::1]:2121`, was taken as the server `::1]:2121` on port 21. The bracketed form is read as it should be; a bare `::1` is still taken whole, its colons no port.
- **Fixed:** a server without MLSD whose folder listing the plugin couldn't read (dates in the ISO form, `2024-05-01 13:45`, as some servers are set up to give them) showed every folder as **empty**, as if the files were gone. ISO dates are read now, and a listing the plugin can't read at all is an error saying so. Pipes and sockets on the server show as files instead of being left out.
- **Fixed:** after an error inside the plugin during a transfer (a fault in it, or an answer from a server it couldn't handle), the connection it used was lost to the server's three: after three such errors, everything on that server waited forever, and the program looked stuck. The connection's place is now always given back.

## 0.1.2-alpha (2026-11-11)

- **No command smuggled to the server:** a line break in a path or in the password is refused (it would have ended the FTP command and started another one); the server and user names may not contain control characters, and a server name is at most 253 characters.
- **Portable or per user:** the plugin keeps `known_hosts`, `known_certificates` and the last connection in its own folder, or in `%APPDATA%\RustySalamander\plugins\ftp` once RustySalamander is in multi-user mode (0.9.6-beta). It no longer falls back to `%APPDATA%` by itself when its folder is read-only.
- **The changed-certificate warning** names the full path of `known_certificates`.

## 0.1.1-alpha (2026-11-05)

- **Data connection right below the port:** in the connect form, the FTP data connection mode (Automatic, Passive, Active) follows the server and port it belongs with.

## 0.1.0-alpha (2026-11-05)

- **FTP, FTPS and SFTP servers in a panel:** Plugins → Connect to FTP or SFTP server… connects with a password (or, for SFTP, a private key) and opens the server's files in the active panel as `sftp://`, `ftps://` or `ftp://`. Copying in and out, dragging out of the window (streamed, without a temporary copy), deleting, renaming and new folders work as on SCP servers, with progress and cancelling; a cancelled upload leaves no part on the server.
- **SFTP:** over SSH in pure Rust; server keys are checked against known_hosts, the plugin's own, OpenSSH's and the SCP plugin's.
- **FTPS:** explicit TLS; a certificate no public authority vouches for is shown with its SHA-256 fingerprint first and remembered once trusted; a changed one is refused.
- **FTP:** passive mode, MLSD or LIST (Unix and DOS forms), UTF-8 names, file times kept with MFMT; up to three connections per server, so browsing doesn't wait for a copy, and connections the server closed while idle are opened again.
- **FTP data connections, found automatically:** passive mode (EPSV, then PASV) is tried first and active mode (PORT/EPRT) when passive doesn't get through; the way that works is kept for the session. The connect form can also ask for passive or active mode only.
- **Only valid choices in the form:** "Sign in with" is for SFTP only (FTP signs in with the password), "Data connection" for FTP and FTPS only; what doesn't apply is greyed out.
- Built for plugin interface 8; needs RustySalamander 0.9.2-beta or later (its form uses choices that follow other choices).
