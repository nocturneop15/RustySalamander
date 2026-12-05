//! Commands a plugin adds to the Plugins menu, and what running one can
//! lead to: a form the program shows, a message, or a connection opened in
//! the panel.
//!
//! A plugin doesn't show dialogs itself. It *describes* a form ([`Form`]);
//! the program draws it like its own dialogs, with its Enter/Esc keys and
//! theme, and runs the form's command with what the user entered. (Viewers
//! and editors, [`Opener`], are the exception: their windows are the
//! plugin's own.)
//!
//! These types cross the DLL boundary as text (see [`encode`]/[`decode`]),
//! so they can grow without changing the C interface.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A command in the Plugins menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    /// The plugin's own id for it, passed to [`crate::FolderPlugin::run`].
    pub id: String,
    /// The menu label, translated (use [`crate::tr`]). End it with `…` when
    /// it opens a form.
    pub label: String,
}

/// A keyboard shortcut a plugin offers for one of its commands
/// ([`crate::FolderPlugin::hotkeys`]). The program lists it in Settings →
/// Plugins, where the user can change its keys (kept in the plugin's own
/// folder, in `shortcuts.toml`), and runs the command when the keys are
/// pressed in the panels, as if it were picked in the Plugins menu.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Hotkey {
    /// The command it runs ([`crate::FolderPlugin::run`]), usually one of
    /// [`crate::FolderPlugin::commands`].
    pub command: String,
    /// Its name in Settings, translated; empty: the label of the command of
    /// that id in [`crate::FolderPlugin::commands`].
    pub label: String,
    /// The keys it has until the user changes them, as Settings writes them:
    /// modifiers `Ctrl`, `Shift`, `Alt` joined to a key with `+`
    /// (`"Ctrl+Shift+K"`, `"Alt+F9"`). Empty: no key; the user may give it
    /// one. Keys the program itself uses win over a plugin's (Settings says
    /// so), so prefer combinations the program leaves free.
    pub keys: Vec<String>,
}

/// A way a plugin opens files: as their viewer (F3) or their editor (F4).
/// The program picks the first opener of the right kind whose `masks`
/// match the file's name, unless the user chose a program of their own in
/// Settings, and calls [`crate::FolderPlugin::open_file`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opener {
    /// The plugin's own id for it, passed to `open_file`.
    pub id: String,
    /// Viewer or editor.
    pub kind: OpenKind,
    /// Its name in Settings, translated ("Text and hex viewer").
    pub label: String,
    /// The file names it opens: masks separated by `;`, `*.txt;*.log`, or
    /// `*` for any file. Case does not matter.
    pub masks: String,
}

/// The kinds of [`Opener`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenKind {
    /// Shows a file (F3).
    View,
    /// Changes a file (F4).
    Edit,
}

impl Opener {
    /// Whether it opens a file with this name (no folder).
    pub fn matches(&self, name: &str) -> bool {
        let name = name.to_lowercase();
        self.masks.split(';').map(str::trim).filter(|m| !m.is_empty()).any(|m| wildcard(&m.to_lowercase(), &name))
    }
}

/// `*` (any text) and `?` (one character) matching; `*.*` also matches
/// names without a dot, as in Windows.
fn wildcard(mask: &str, name: &str) -> bool {
    if mask == "*.*" || mask == "*" {
        return true;
    }
    let (m, n): (Vec<char>, Vec<char>) = (mask.chars().collect(), name.chars().collect());
    let (mut mi, mut ni, mut star, mut mark) = (0, 0, None, 0);
    while ni < n.len() {
        if mi < m.len() && (m[mi] == '?' || m[mi] == n[ni]) {
            mi += 1;
            ni += 1;
        } else if mi < m.len() && m[mi] == '*' {
            star = Some(mi);
            mark = ni;
            mi += 1;
        } else if let Some(s) = star {
            mi = s + 1;
            mark += 1;
            ni = mark;
        } else {
            return false;
        }
    }
    m[mi..].iter().all(|&c| c == '*')
}

/// The values of a form's fields by [`Field::id`], plus what the program
/// adds: `panel` (the active panel's path) and `mount` (the root of this
/// plugin's connection shown there, if any).
pub type Values = BTreeMap<String, String>;

/// What running a command leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// Nothing more to show.
    Done,
    /// Show this text to the user (e.g. "Disconnected.").
    Message(String),
    /// Show a form; OK runs [`Form::command`] with its values.
    Form(Form),
    /// Open this connection in the active panel.
    Mount(Mount),
    /// Show a window with the items of this connection, which the plugin may
    /// still be filling ([`crate::FolderPlugin::activity`]), such as search
    /// results. From the window the user goes to an item's file
    /// ([`crate::FolderPlugin::real_path`]) or opens the connection in a
    /// panel.
    Results(Results),
    /// Show two connections side by side, one in each panel (two folders
    /// being compared); going into a folder in one panel takes the other to
    /// the same folder. Their items are marked ([`crate::FolderPlugin::marks`]).
    Panels(Panels),
}

/// Two connections in the two panels ([`Reply::Panels`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Panels {
    /// A name for them in the drive selector, the path bar and the banner
    /// (`Documents ↔ Backup`); a suffix says which side.
    pub name: String,
    /// The connection for the left panel.
    pub left: Mount,
    /// The connection for the right panel.
    pub right: Mount,
    /// The command the drive selector's "Refresh" runs, with `results` (the
    /// root of `left`) in its values; empty for no such button.
    pub refresh: String,
}

/// How an item compares with its counterpart ([`crate::FolderPlugin::marks`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemMark {
    /// The same on both sides.
    Same,
    /// Different on the two sides (a folder: something inside differs).
    Different,
    /// Different, and this side is newer.
    Newer,
    /// Different, and this side is older.
    Older,
    /// Only on this side.
    OnlyHere,
    /// Only on the other side: the item stands in for it, so the two lists
    /// line up. Copying an item of that name here asks nothing: it isn't
    /// there.
    Missing,
    /// Not a comparison: the plugin is sure about the item (say, a tape
    /// whose contents it has checked). Tinted green, like [`Self::OnlyHere`],
    /// without the comparison's legend. Programs before 0.9.20 leave it out.
    Confirmed,
}

impl ItemMark {
    /// Its name in the text the interface carries.
    fn code(self) -> &'static str {
        match self {
            ItemMark::Same => "same",
            ItemMark::Different => "different",
            ItemMark::Newer => "newer",
            ItemMark::Older => "older",
            ItemMark::OnlyHere => "only",
            ItemMark::Missing => "missing",
            ItemMark::Confirmed => "confirmed",
        }
    }

    /// The mark of a name from [`ItemMark::code`].
    fn of(code: &str) -> Option<ItemMark> {
        [ItemMark::Same, ItemMark::Different, ItemMark::Newer, ItemMark::Older, ItemMark::OnlyHere, ItemMark::Missing, ItemMark::Confirmed].into_iter().find(|m| m.code() == code)
    }
}

/// A results window ([`Reply::Results`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Results {
    /// The window title (translated), e.g. what was searched for.
    pub title: String,
    /// A short name for the results in the drive selector and the Plugins
    /// menu (`*.txt "hello" · Documents`); empty for the title.
    pub name: String,
    /// The connection holding the results. Shown in a panel ("Show filtered
    /// folders"), it is usually a filter over the searched folder: its
    /// folders, holding only what was found.
    pub mount: Mount,
    /// The authority of a second connection (same scheme) with all results
    /// in one list, without the folders leading to them ("Show all in one
    /// list"); empty for none. The
    /// program registers and closes it together with `mount`.
    pub flat: String,
    /// The command the window's "New search…" button runs again (usually
    /// the one that showed the form); empty for no such button.
    pub again: String,
    /// The command the window's "Refresh" button runs, with `results` (the
    /// root of `mount`) in its values: it fills the same connections again
    /// as they were first filled (the same search). Empty for no such button.
    pub refresh: String,
}

/// A dialog the program shows for the plugin.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Form {
    /// The window title.
    pub title: String,
    /// The fields, top to bottom.
    pub fields: Vec<Field>,
    /// The label of the OK button ("Connect").
    pub ok: String,
    /// The command run with the values when the user presses OK.
    pub command: String,
}

/// One row of a [`Form`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Field {
    /// The name its value has in [`Values`].
    pub id: String,
    /// The label shown before it (translated).
    pub label: String,
    /// What kind of input it is.
    pub kind: FieldKind,
    /// The initial value; for [`FieldKind::Check`] `"1"` or `""`.
    pub value: String,
    /// Enabled only while the field with this id has this value (e.g. the
    /// key file only when the authentication choice is "key"), or one of
    /// several separated by `|` (`"ftp|ftps"`; from RustySalamander 0.9.2).
    /// A choice that is itself disabled counts as its first option (from
    /// 0.9.2), so fields can depend on each other in a chain: see
    /// [`enabled_fields`].
    pub enabled_if: Option<(String, String)>,
}

/// The kinds of [`Field`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum FieldKind {
    /// One line of text.
    #[default]
    Text,
    /// Text shown as dots; never saved by the program.
    Password,
    /// A path, with a Browse… button.
    File,
    /// A folder, with a Browse… button that picks folders.
    Folder,
    /// One of these `(value, label)` options, shown as radio buttons.
    Choice(Vec<(String, String)>),
    /// A check box.
    Check,
    /// Text to read, without input (`label` is the text).
    Note,
    /// Not shown; its value is passed back unchanged (state between two
    /// forms of one dialogue).
    Hidden,
}

/// A connection the plugin opened, shown in a panel like a folder.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Mount {
    /// Lowercase name of the protocol (`"scp"`); the panel shows
    /// `scp://<authority>/…`.
    pub scheme: String,
    /// Where it is connected, e.g. `me@host` or `me@host:2222`. Together
    /// with the scheme it identifies the connection; keep it free of `\`
    /// and `/`.
    pub authority: String,
    /// The folder the panel opens first, as an inner path (`home\me`).
    pub folder: String,
}

impl Mount {
    /// The connection's root, the `file` the plugin's methods get for it.
    pub fn root(&self) -> PathBuf {
        crate::mount_root(&self.scheme, &self.authority)
    }
}

/// Encodes strings into one: each as `<length>:<bytes>,` (a "netstring"),
/// so any text survives, separators and line breaks included.
pub fn encode<S: AsRef<str>>(parts: &[S]) -> String {
    let mut out = String::new();
    for p in parts {
        let p = p.as_ref();
        out.push_str(&p.len().to_string());
        out.push(':');
        out.push_str(p);
        out.push(',');
    }
    out
}

/// The strings [`encode`] put into `s`; `None` if it is damaged.
pub fn decode(s: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut rest = s;
    while !rest.is_empty() {
        let (len, after) = rest.split_once(':')?;
        let len: usize = len.parse().ok()?;
        let text = after.get(..len)?;
        rest = after.get(len..)?.strip_prefix(',')?;
        out.push(text.to_owned());
    }
    Some(out)
}

/// Commands as text: id and label of each.
pub(crate) fn encode_commands(commands: &[Command]) -> String {
    encode(&commands.iter().flat_map(|c| [c.id.as_str(), c.label.as_str()]).collect::<Vec<_>>())
}

/// Commands from [`encode_commands`] (or [`encode_menus`]: its pairs).
pub(crate) fn decode_commands(s: &str) -> Vec<Command> {
    decode(s).unwrap_or_default().as_chunks::<2>().0.iter().map(|c| Command { id: c[0].clone(), label: c[1].clone() }).collect()
}

/// The Plugins menu's commands and, if the plugin has them, the context
/// menu's: the menu's as [`encode_commands`], then the context menu's
/// encoded as one more string. A program that reads only pairs (every one
/// before 0.9.9-beta) leaves that odd last string out, so the encoding
/// stays the same for it.
pub(crate) fn encode_menus(commands: &[Command], items: Option<&[Command]>) -> String {
    let mut s = encode_commands(commands);
    if let Some(items) = items {
        s.push_str(&encode(&[encode_commands(items)]));
    }
    s
}

/// The context menu's commands from [`encode_menus`]; `None` if it had none.
pub(crate) fn decode_item_commands(s: &str) -> Option<Vec<Command>> {
    let parts = decode(s)?;
    if parts.len() % 2 == 1 { parts.last().map(|last| decode_commands(last)) } else { None }
}

/// Shortcuts as text: command, label and keys (encoded once more) of each.
pub(crate) fn encode_hotkeys(hotkeys: &[Hotkey]) -> String {
    encode(&hotkeys.iter().flat_map(|h| [h.command.clone(), h.label.clone(), encode(&h.keys)]).collect::<Vec<_>>())
}

/// Shortcuts from [`encode_hotkeys`]; damaged ones are left out.
pub(crate) fn decode_hotkeys(s: &str) -> Vec<Hotkey> {
    let parts = decode(s).unwrap_or_default();
    parts
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(|h| Some(Hotkey { command: h[0].clone(), label: h[1].clone(), keys: decode(&h[2])? }))
        .filter(|h| !h.command.is_empty())
        .collect()
}

/// Viewers and editors as text: id, kind, label and masks of each.
pub(crate) fn encode_openers(openers: &[Opener]) -> String {
    let kind = |k: OpenKind| if k == OpenKind::View { "view" } else { "edit" };
    encode(&openers.iter().flat_map(|o| [o.id.as_str(), kind(o.kind), o.label.as_str(), o.masks.as_str()]).collect::<Vec<_>>())
}

/// Viewers and editors from [`encode_openers`]; unknown kinds are left out.
pub(crate) fn decode_openers(s: &str) -> Vec<Opener> {
    let parts = decode(s).unwrap_or_default();
    parts
        .as_chunks::<4>()
        .0
        .iter()
        .filter_map(|c| {
            let kind = match c[1].as_str() {
                "view" => OpenKind::View,
                "edit" => OpenKind::Edit,
                _ => return None,
            };
            Some(Opener { id: c[0].clone(), kind, label: c[2].clone(), masks: c[3].clone() })
        })
        .collect()
}

/// Values as text: name and value of each.
/// Marks as text: name and mark of each.
pub(crate) fn encode_marks(marks: &[(String, ItemMark)]) -> String {
    encode(&marks.iter().flat_map(|(n, m)| [n.as_str(), m.code()]).collect::<Vec<_>>())
}

/// Marks from [`encode_marks`]; unknown marks are left out.
pub(crate) fn decode_marks(s: &str) -> Vec<(String, ItemMark)> {
    decode(s).unwrap_or_default().as_chunks::<2>().0.iter().filter_map(|c| Some((c[0].clone(), ItemMark::of(&c[1])?))).collect()
}

pub(crate) fn encode_values(values: &Values) -> String {
    encode(&values.iter().flat_map(|(k, v)| [k.as_str(), v.as_str()]).collect::<Vec<_>>())
}

/// Values from [`encode_values`].
pub(crate) fn decode_values(s: &str) -> Values {
    decode(s).unwrap_or_default().as_chunks::<2>().0.iter().map(|c| (c[0].clone(), c[1].clone())).collect()
}

/// A form field as text.
fn encode_field(f: &Field) -> String {
    let (kind, choices) = match &f.kind {
        FieldKind::Text => ("text", String::new()),
        FieldKind::Password => ("password", String::new()),
        FieldKind::File => ("file", String::new()),
        FieldKind::Folder => ("folder", String::new()),
        FieldKind::Choice(options) => ("choice", encode(&options.iter().flat_map(|(v, l)| [v.as_str(), l.as_str()]).collect::<Vec<_>>())),
        FieldKind::Check => ("check", String::new()),
        FieldKind::Note => ("note", String::new()),
        FieldKind::Hidden => ("hidden", String::new()),
    };
    let (if_id, if_value) = f.enabled_if.clone().unwrap_or_default();
    encode(&[f.id.as_str(), &f.label, kind, &f.value, &if_id, &if_value, &choices])
}

/// A form field from [`encode_field`].
fn decode_field(s: &str) -> Option<Field> {
    let p = decode(s)?;
    let [id, label, kind, value, if_id, if_value, choices] = <[String; 7]>::try_from(p).ok()?;
    let kind = match kind.as_str() {
        "text" => FieldKind::Text,
        "password" => FieldKind::Password,
        "file" => FieldKind::File,
        "folder" => FieldKind::Folder,
        "choice" => FieldKind::Choice(decode(&choices)?.as_chunks::<2>().0.iter().map(|c| (c[0].clone(), c[1].clone())).collect()),
        "check" => FieldKind::Check,
        "note" => FieldKind::Note,
        "hidden" => FieldKind::Hidden,
        _ => return None,
    };
    let enabled_if = (!if_id.is_empty()).then_some((if_id, if_value));
    Some(Field { id, label, kind, value, enabled_if })
}

/// A reply as text: its kind first, then its parts.
pub(crate) fn encode_reply(r: &Reply) -> String {
    match r {
        Reply::Done => encode(&["done"]),
        Reply::Message(text) => encode(&["message", text]),
        Reply::Mount(m) => encode(&["mount", &m.scheme, &m.authority, &m.folder]),
        Reply::Results(r) => encode(&["results", &r.title, &r.mount.scheme, &r.mount.authority, &r.mount.folder, &r.flat, &r.again, &r.name, &r.refresh]),
        Reply::Panels(p) => encode(&["panels", &p.name, &p.left.scheme, &p.left.authority, &p.left.folder, &p.right.scheme, &p.right.authority, &p.right.folder, &p.refresh]),
        Reply::Form(f) => {
            let mut parts = vec!["form".to_owned(), f.title.clone(), f.ok.clone(), f.command.clone()];
            parts.extend(f.fields.iter().map(encode_field));
            encode(&parts)
        }
    }
}

/// A reply from [`encode_reply`]; `None` when damaged.
pub(crate) fn decode_reply(s: &str) -> Option<Reply> {
    let p = decode(s)?;
    Some(match p.first()?.as_str() {
        "done" => Reply::Done,
        "message" => Reply::Message(p.get(1)?.clone()),
        "mount" => Reply::Mount(Mount { scheme: p.get(1)?.clone(), authority: p.get(2)?.clone(), folder: p.get(3)?.clone() }),
        "results" => Reply::Results(Results {
            title: p.get(1)?.clone(),
            mount: Mount { scheme: p.get(2)?.clone(), authority: p.get(3)?.clone(), folder: p.get(4)?.clone() },
            flat: p.get(5)?.clone(),
            again: p.get(6)?.clone(),
            name: p.get(7)?.clone(),
            refresh: p.get(8)?.clone(),
        }),
        "panels" => Reply::Panels(Panels {
            name: p.get(1)?.clone(),
            left: Mount { scheme: p.get(2)?.clone(), authority: p.get(3)?.clone(), folder: p.get(4)?.clone() },
            right: Mount { scheme: p.get(5)?.clone(), authority: p.get(6)?.clone(), folder: p.get(7)?.clone() },
            refresh: p.get(8)?.clone(),
        }),
        "form" => Reply::Form(Form {
            title: p.get(1)?.clone(),
            ok: p.get(2)?.clone(),
            command: p.get(3)?.clone(),
            fields: p[4..].iter().map(|f| decode_field(f)).collect::<Option<Vec<_>>>()?,
        }),
        _ => return None,
    })
}

/// The root of the connection a value names (the program passes `mount` as
/// the root's path text).
pub fn mount_value(values: &Values) -> Option<PathBuf> {
    values.get("mount").filter(|m| !m.is_empty()).map(|m| crate::text_path(m))
}

/// Which fields of a form are enabled with these values, by id.
///
/// A field with [`Field::enabled_if`] `(id, value)` is enabled while the
/// field `id` has `value`, or one of the values separated by `|`. A
/// [`FieldKind::Choice`] that is disabled counts as its first option, so
/// that what depends on it follows what the user can still pick: with
/// "Sign in with" enabled only for one protocol, its fields for a key stay
/// off for the others even when the key was picked before.
pub fn enabled_fields(fields: &[Field], values: &Values) -> BTreeMap<String, bool> {
    let mut enabled: BTreeMap<String, bool> = fields.iter().map(|f| (f.id.clone(), true)).collect();
    // each round settles one more link of a chain; a loop stops at the limit
    for _ in 0..=fields.len() {
        let value_of = |id: &str| -> Option<&str> {
            let f = fields.iter().find(|f| f.id == id);
            match f.map(|f| (&f.kind, enabled.get(id).copied().unwrap_or(true))) {
                Some((FieldKind::Choice(options), false)) => options.first().map(|(v, _)| v.as_str()),
                _ => values.get(id).map(String::as_str).or(f.map(|f| f.value.as_str())),
            }
        };
        let next: BTreeMap<String, bool> = fields
            .iter()
            .map(|f| {
                let on = f.enabled_if.as_ref().is_none_or(|(id, v)| value_of(id).is_some_and(|have| v.split('|').any(|w| w == have)));
                (f.id.clone(), on)
            })
            .collect();
        if next == enabled {
            break;
        }
        enabled = next;
    }
    enabled
}

/// The text a path is passed as in [`Values`].
pub fn path_value(p: &Path) -> String {
    crate::path_text(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_enabled_by_others() {
        let choice = |id: &str, options: &[&str], cond: Option<(&str, &str)>| Field {
            id: id.into(),
            kind: FieldKind::Choice(options.iter().map(|o| (o.to_string(), o.to_string())).collect()),
            enabled_if: cond.map(|(a, b)| (a.into(), b.into())),
            ..Default::default()
        };
        let text = |id: &str, cond: (&str, &str)| Field { id: id.into(), enabled_if: Some((cond.0.into(), cond.1.into())), ..Default::default() };
        // in an order where the chain must settle over rounds
        let fields = [
            text("key", ("auth", "key")),
            text("password", ("auth", "password")),
            choice("auth", &["password", "key"], Some(("protocol", "sftp"))),
            choice("protocol", &["sftp", "ftps", "ftp"], None),
            text("mode", ("protocol", "ftp|ftps")),
        ];
        let on = |pairs: &[(&str, &str)]| {
            let v: Values = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
            let e = enabled_fields(&fields, &v);
            ["key", "password", "auth", "protocol", "mode"].map(|id| e[id])
        };
        assert_eq!(on(&[("protocol", "sftp"), ("auth", "key")]), [true, false, true, true, false]);
        assert_eq!(on(&[("protocol", "sftp"), ("auth", "password")]), [false, true, true, true, false]);
        // FTP: the sign-in choice is off and counts as "password", whatever was picked
        assert_eq!(on(&[("protocol", "ftp"), ("auth", "key")]), [false, true, false, true, true]);
        assert_eq!(on(&[("protocol", "ftps"), ("auth", "key")]), [false, true, false, true, true]);
        // values not given yet: the fields' own (no protocol: the choice is off)
        assert_eq!(on(&[]), [false, true, false, true, false]);
        // a loop doesn't hang
        let looped = [text("a", ("b", "x")), text("b", ("a", "x"))];
        let _ = enabled_fields(&looped, &Values::new());
    }

    #[test]
    fn encoding_survives_any_text() {
        let parts = ["", "a:b,c", "12:x,", "řádek\nřádek 🦎", "3:abc,"];
        assert_eq!(decode(&encode(&parts)).unwrap(), parts);
        assert_eq!(decode("3:ab,"), None, "damaged");
        assert_eq!(decode("x:"), None);
        assert_eq!(decode(""), Some(vec![]));
    }

    #[test]
    fn replies_round_trip() {
        let form = Reply::Form(Form {
            title: "Připojit".into(),
            ok: "Connect".into(),
            command: "connect".into(),
            fields: vec![
                Field { id: "host".into(), label: "Server:".into(), value: "example.org".into(), ..Default::default() },
                Field {
                    id: "auth".into(),
                    label: "Sign in with:".into(),
                    kind: FieldKind::Choice(vec![("password".into(), "Password".into()), ("key".into(), "Key".into())]),
                    value: "key".into(),
                    enabled_if: None,
                },
                Field { id: "key".into(), label: "Key:".into(), kind: FieldKind::File, enabled_if: Some(("auth".into(), "key".into())), ..Default::default() },
                Field { id: "state".into(), kind: FieldKind::Hidden, value: "1:,".into(), ..Default::default() },
                Field { id: "dir".into(), label: "Look in:".into(), kind: FieldKind::Folder, value: r"C:\Users".into(), ..Default::default() },
            ],
        });
        let results = Reply::Results(Results {
            title: "Hledání: *.txt 🦎".into(),
            name: "*.txt · Dokumenty".into(),
            mount: Mount { scheme: "search".into(), authority: "3".into(), folder: String::new() },
            flat: "3-list".into(),
            again: "find".into(),
            refresh: "refresh".into(),
        });
        let panels = Reply::Panels(Panels {
            name: "Dokumenty ↔ Záloha".into(),
            left: Mount { scheme: "compare".into(), authority: "1-left".into(), folder: "a\\b".into() },
            right: Mount { scheme: "compare".into(), authority: "1-right".into(), folder: String::new() },
            refresh: "again".into(),
        });
        let marks = vec![("a 🦎.txt".to_owned(), ItemMark::Newer), ("b".to_owned(), ItemMark::Missing), ("c".to_owned(), ItemMark::Same), ("LTO001L5".to_owned(), ItemMark::Confirmed)];
        assert_eq!(decode_marks(&encode_marks(&marks)), marks);
        assert_eq!(decode_marks(&encode(&["x", "strange", "y", "only"])), [("y".to_owned(), ItemMark::OnlyHere)]);
        for r in [
            panels,
            Reply::Done,
            Reply::Message("Hotovo, 🦎".into()),
            Reply::Mount(Mount { scheme: "scp".into(), authority: "me@host:22".into(), folder: "home\\me".into() }),
            form,
            results,
        ] {
            assert_eq!(decode_reply(&encode_reply(&r)), Some(r));
        }
        let commands = vec![Command { id: "connect".into(), label: "Connect…".into() }, Command { id: "x".into(), label: "".into() }];
        assert_eq!(decode_commands(&encode_commands(&commands)), commands);
        // the context menu's after them: read by new programs, left out by old ones
        let items = vec![Command { id: "format".into(), label: "Format the tape…".into() }];
        let both = encode_menus(&commands, Some(&items));
        assert_eq!(decode_commands(&both), commands);
        assert_eq!(decode_item_commands(&both), Some(items));
        assert_eq!(decode_item_commands(&encode_menus(&commands, Some(&[]))), Some(Vec::new()));
        assert_eq!(decode_item_commands(&encode_menus(&commands, None)), None);
        assert_eq!(encode_menus(&commands, None), encode_commands(&commands));
        let values: Values = [("a".to_owned(), "1".to_owned()), ("heslo".to_owned(), "p:ss,".to_owned())].into();
        assert_eq!(decode_values(&encode_values(&values)), values);
        let openers = vec![
            Opener { id: "text".into(), kind: OpenKind::View, label: "Prohlížeč 🦎".into(), masks: "*".into() },
            Opener { id: "ini".into(), kind: OpenKind::Edit, label: "INI".into(), masks: "*.ini; *.inf".into() },
        ];
        assert_eq!(decode_openers(&encode_openers(&openers)), openers);
        let hotkeys = vec![
            Hotkey { command: "compare".into(), label: String::new(), keys: vec!["Ctrl+Shift+K".into(), "Alt+F9".into()] },
            Hotkey { command: "a:b,".into(), label: "Porovnat 🦎".into(), keys: Vec::new() },
        ];
        assert_eq!(decode_hotkeys(&encode_hotkeys(&hotkeys)), hotkeys);
        assert_eq!(decode_hotkeys(&encode(&["", "no command", ""])), [], "a shortcut runs a command");
        assert_eq!(decode_hotkeys("damaged"), []);
    }

    #[test]
    fn opener_masks() {
        let o = |masks: &str| Opener { id: String::new(), kind: OpenKind::View, label: String::new(), masks: masks.into() };
        assert!(o("*").matches("cokoli") && o("*.*").matches("bez tečky"));
        assert!(o("*.txt;*.LOG").matches("Zpráva 🦎.TXT") && o("*.txt; *.log").matches("a.log"));
        assert!(!o("*.txt").matches("a.txt.bak") && !o("").matches("a"));
        assert!(o("read?e.*").matches("readme.md") && !o("read?e.*").matches("reade.md"));
        assert!(o("*.tar.gz").matches("a.b.tar.gz"));
    }
}
