//! What Settings → Plugins lists: every plugin installed, every official
//! plugin (from the list in the program's repository), and the plugins of
//! the repositories the user added, each once, with where it comes from
//! (official or custom), whether it is installed, and whether it is on.
//!
//! [`rows`] makes the list from what is known; [`read_catalog`] reads what
//! isn't on this computer (the official list, the repositories' own
//! descriptions, the newest releases), in the background ([`start_catalog`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use eframe::egui;
use sal_plugin_api::host::Source;

use crate::update::{self, Official, Release};

/// An installed plugin, as the list needs it.
#[derive(Debug, Clone, PartialEq)]
pub struct Installed {
    pub id: String,
    /// Its name and description in the language in use.
    pub name: String,
    pub description: String,
    pub version: String,
    pub interface: u32,
    /// Its DLL.
    pub file: PathBuf,
    /// Where it says newer versions are published.
    pub updates: Option<Source>,
}

impl Installed {
    /// From a plugin found at start (or installed since).
    pub fn of(f: &super::Found) -> Installed {
        Installed {
            id: f.info.id.clone(),
            name: f.tr(&f.info.name),
            description: f.tr(&f.info.description),
            version: f.info.version.clone(),
            interface: f.info.interface,
            file: f.file.clone(),
            updates: f.info.updates.clone(),
        }
    }

    /// Its folder in `plugins`.
    pub fn dir(&self) -> &Path {
        self.file.parent().unwrap_or(Path::new("."))
    }

    /// Its folder's name ("ftp").
    pub fn folder(&self) -> String {
        self.dir().file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }
}

/// Where a plugin comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// On the official list, published where the list says.
    Official,
    /// From a repository the user added, or copied by hand.
    Custom,
}

/// What a plugin in the list is doing.
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    /// Installed and running.
    On,
    /// Installed and turned off.
    Off,
    /// Turned on, but it couldn't start: why.
    Failed(String),
    /// Uninstalled: it goes at the next start.
    Uninstalling,
    NotInstalled,
    /// A plugin file that can't be used: why.
    Broken(String),
    /// A repository the user added whose plugin can't be listed: why.
    RepoError(String),
}

/// A plugin in the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// What the selection remembers: the plugin's id; `file:<path>` for a
    /// file that can't be used, `repo:<owner/name>` for a repository that
    /// can't be read.
    pub key: String,
    pub id: String,
    pub name: String,
    pub description: String,
    /// `None` for a file that can't be used.
    pub origin: Option<Origin>,
    pub installed: Option<Installed>,
    /// The file that can't be used.
    pub broken_file: Option<PathBuf>,
    pub state: State,
    /// Where its releases are; `None` when nowhere (copied by hand).
    pub source: Option<Source>,
    /// The repository the user added it from.
    pub added: Option<String>,
    /// The signing key its repository publishes; empty for none.
    pub key_pub: String,
}

impl Row {
    /// Whether it is on this computer (a file that can't be used counts).
    pub fn is_installed(&self) -> bool {
        self.installed.is_some() || self.broken_file.is_some()
    }

    /// Its folder in `plugins`, when it is installed in one.
    pub fn folder(&self, plugins: &Path) -> Option<String> {
        let dir = match (&self.installed, &self.broken_file) {
            (Some(i), _) => i.dir().to_path_buf(),
            (None, Some(f)) if f.is_dir() => f.clone(),
            (None, Some(f)) => f.parent()?.to_path_buf(),
            _ => return None,
        };
        // only a folder of its own, not the plugins folder itself
        (dir.parent() == Some(plugins)).then(|| dir.file_name().map(|n| n.to_string_lossy().into_owned())).flatten()
    }
}

/// What the list is made from.
#[derive(Default)]
pub struct Inputs<'a> {
    pub installed: &'a [Installed],
    /// Files that can't be used, and why.
    pub broken: &'a [(PathBuf, String)],
    /// The ids of the plugins running.
    pub running: &'a [String],
    /// Plugins that are on but couldn't start: (id, why).
    pub errors: &'a [(String, String)],
    pub disabled: &'a [String],
    /// The folders of plugins uninstalled, going at the next start.
    pub uninstalling: &'a [String],
    /// The official plugins; empty when the list couldn't be read.
    pub official: &'a [Official],
    /// The repositories the user added, and the plugin each describes.
    pub repos: &'a [(String, Result<Official, String>)],
    /// The language names are shown in.
    pub lang: &'a str,
}

/// The list: installed plugins first, then the others, by name.
pub fn rows(i: &Inputs) -> Vec<Row> {
    let mut out = Vec::new();
    let official = |id: &str| i.official.iter().find(|o| o.id == id);
    let from_repo = |id: &str| i.repos.iter().find_map(|(repo, m)| m.as_ref().ok().filter(|m| m.id == id).map(|m| (repo.clone(), m.clone())));
    for p in i.installed {
        // official when the list has it and it is published where the list
        // says; with no list, when it is published in the program's repository
        let o = official(&p.id).filter(|o| p.updates.as_ref().is_some_and(|u| u.repo.eq_ignore_ascii_case(o.repo())));
        let on_list = i.official.is_empty() && p.updates.as_ref().is_some_and(|u| u.repo.eq_ignore_ascii_case(update::REPO));
        let added = from_repo(&p.id);
        let (origin, source) = match (o, on_list) {
            (Some(o), _) => (Origin::Official, Some(Source { repo: o.repo().to_owned(), tag: o.tag(), changelog: o.changelog.clone() })),
            (None, true) => (Origin::Official, p.updates.clone()),
            (None, false) => (Origin::Custom, p.updates.clone().or_else(|| added.as_ref().map(|(repo, m)| Source { repo: repo.clone(), tag: m.tag(), changelog: m.changelog.clone() }))),
        };
        let state = if i.uninstalling.contains(&p.folder()) {
            State::Uninstalling
        } else if i.disabled.contains(&p.id) {
            State::Off
        } else if let Some((_, why)) = i.errors.iter().find(|(id, _)| *id == p.id) {
            State::Failed(why.clone())
        } else if i.running.contains(&p.id) {
            State::On
        } else {
            State::Off
        };
        out.push(Row {
            key: p.id.clone(),
            id: p.id.clone(),
            name: p.name.clone(),
            description: p.description.clone(),
            origin: Some(origin),
            installed: Some(p.clone()),
            broken_file: None,
            state,
            source,
            added: if origin == Origin::Custom { added.as_ref().map(|(r, _)| r.clone()) } else { None },
            key_pub: if origin == Origin::Custom { added.map(|(_, m)| m.key).unwrap_or_default() } else { String::new() },
        });
    }
    for (file, why) in i.broken {
        out.push(Row {
            key: format!("file:{}", file.display()),
            id: String::new(),
            name: file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            description: String::new(),
            origin: None,
            installed: None,
            broken_file: Some(file.clone()),
            state: State::Broken(why.clone()),
            source: None,
            added: None,
            key_pub: String::new(),
        });
    }
    let have = |out: &[Row], id: &str| out.iter().any(|r| r.id == id);
    for o in i.official {
        if have(&out, &o.id) {
            continue;
        }
        out.push(Row {
            key: o.id.clone(),
            id: o.id.clone(),
            name: update::in_language(&o.name, i.lang),
            description: update::in_language(&o.description, i.lang),
            origin: Some(Origin::Official),
            installed: None,
            broken_file: None,
            state: State::NotInstalled,
            source: Some(Source { repo: o.repo().to_owned(), tag: o.tag(), changelog: o.changelog.clone() }),
            added: None,
            key_pub: String::new(),
        });
    }
    for (repo, m) in i.repos {
        let problem = |why: String| Row {
            key: format!("repo:{repo}"),
            id: String::new(),
            name: repo.clone(),
            description: String::new(),
            origin: Some(Origin::Custom),
            installed: None,
            broken_file: None,
            state: State::RepoError(why),
            source: None,
            added: Some(repo.clone()),
            key_pub: String::new(),
        };
        match m {
            // installed: shown above, with this repository
            Ok(m) if out.iter().any(|r| r.id == m.id && r.added.as_deref() == Some(repo.as_str())) => {}
            Ok(m) if have(&out, &m.id) => out.push(problem(crate::i18n::trf("Its plugin has the id \"{id}\" of another plugin in the list.", &[("id", &m.id)]))),
            Ok(m) => out.push(Row {
                key: m.id.clone(),
                id: m.id.clone(),
                name: update::in_language(&m.name, i.lang),
                description: update::in_language(&m.description, i.lang),
                origin: Some(Origin::Custom),
                installed: None,
                broken_file: None,
                state: State::NotInstalled,
                source: Some(Source { repo: repo.clone(), tag: m.tag(), changelog: m.changelog.clone() }),
                added: Some(repo.clone()),
                key_pub: m.key.clone(),
            }),
            Err(e) => out.push(problem(e.clone())),
        }
    }
    out.sort_by_cached_key(|r| (!r.is_installed(), matches!(r.state, State::RepoError(_)), r.name.to_lowercase()));
    out
}

/// What was read from GitHub for the list.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    /// The official plugins; an error when neither GitHub nor the copy kept
    /// last time could be read.
    pub official: Option<Result<Vec<Official>, String>>,
    /// The official list is the copy from last time (GitHub can't be reached).
    pub cached: bool,
    /// Each repository the user added, and the plugin it describes.
    pub repos: Vec<(String, Result<Official, String>)>,
    /// The newest release of each plugin, by id: for one installed, only a
    /// newer one (`None`: it is up to date); an error when its repository
    /// couldn't be read.
    pub releases: BTreeMap<String, Result<Option<Release>, String>>,
}

/// Read the official list (or the copy kept in `plugins`), the
/// descriptions of the repositories `repos`, and the newest release of
/// every plugin listed: `official`, `manifest` and `list` fetch the texts,
/// each repository's release list read once.
pub fn read_catalog(
    installed: &[Installed],
    repos: &[String],
    plugins: Option<&Path>,
    official: &mut dyn FnMut() -> Result<update::Signed, String>,
    manifest: &mut dyn FnMut(&str) -> Result<String, String>,
    list: &mut dyn FnMut(&str) -> Result<String, String>,
) -> Catalog {
    let (official, cached) = update::official_cached(plugins, official);
    let repos: Vec<(String, Result<Official, String>)> = repos.iter().map(|r| (r.clone(), manifest(r).and_then(|text| update::parse_manifest(&text, r)))).collect();
    let none = Vec::new();
    let inputs = Inputs { installed, official: official.as_ref().unwrap_or(&none), repos: &repos, ..Default::default() };
    let mut lists: BTreeMap<String, Result<String, String>> = BTreeMap::new();
    let mut releases = BTreeMap::new();
    for row in rows(&inputs) {
        let Some(source) = row.source.as_ref().filter(|_| !row.id.is_empty()) else { continue };
        let json = lists.entry(source.repo.to_ascii_lowercase()).or_insert_with(|| list(&source.repo)).clone();
        let current = row.installed.as_ref().map(|i| i.version.as_str()).unwrap_or("0.0.0-0");
        let id = row.id.clone();
        let r = json.and_then(|json| update::newest(&json, &source.tag, current, &|name| update::plugin_zip(&id, name)));
        releases.insert(row.id, r);
    }
    Catalog { official: Some(official), cached, repos, releases }
}

/// A [`Catalog`] being read.
pub type CatalogJob = Arc<Mutex<Option<Catalog>>>;

/// Read the catalog on a thread ([`read_catalog`] from GitHub; the tests
/// stay offline).
pub fn start_catalog(ctx: &egui::Context, installed: Vec<Installed>, repos: Vec<String>, plugins: Option<PathBuf>) -> CatalogJob {
    let out: CatalogJob = Arc::new(Mutex::new(None));
    let (slot, ctx) = (out.clone(), ctx.clone());
    std::thread::spawn(move || {
        let c = if cfg!(test) {
            let offline = || Err::<String, String>("offline (a test)".into());
            read_catalog(&installed, &repos, plugins.as_deref(), &mut || Err("offline (a test)".into()), &mut |_| offline(), &mut |_| offline())
        } else {
            read_catalog(&installed, &repos, plugins.as_deref(), &mut update::official_list, &mut update::manifest, &mut update::releases)
        };
        crate::debuglog::write(format!("plugin catalog: official {:?} (kept copy: {}), repositories {:?}", c.official.as_ref().map(|o| o.as_ref().map(Vec::len)), c.cached, c.repos.iter().map(|(r, m)| (r, m.as_ref().map(|m| &m.id))).collect::<Vec<_>>()));
        *slot.lock().unwrap() = Some(c);
        ctx.request_repaint();
    });
    out
}

/// The plugin a repository describes, being read.
pub type ManifestJob = Arc<Mutex<Option<Result<Official, String>>>>;

/// Read the [`update::MANIFEST`] of `repo` on a thread.
pub fn start_manifest(ctx: &egui::Context, repo: String) -> ManifestJob {
    let out: ManifestJob = Arc::new(Mutex::new(None));
    let (slot, ctx) = (out.clone(), ctx.clone());
    std::thread::spawn(move || {
        let text = if cfg!(test) { Err("offline (a test)".to_owned()) } else { update::manifest(&repo) };
        *slot.lock().unwrap() = Some(text.and_then(|t| update::parse_manifest(&t, &repo)));
        ctx.request_repaint();
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use sal_plugin_api::abi;

    fn installed(id: &str, repo: Option<&str>, version: &str) -> Installed {
        Installed {
            id: id.into(),
            name: id.to_uppercase(),
            description: format!("{id} does things"),
            version: version.into(),
            interface: abi::VERSION,
            file: PathBuf::from(format!(r"C:\rs\plugins\{id}\{id}.spl")),
            updates: repo.map(|r| Source { repo: r.into(), tag: format!("{id}-v"), changelog: "CHANGELOG.md".into() }),
        }
    }

    fn official(id: &str, repo: &str) -> Official {
        Official { id: id.into(), name: [("en".to_owned(), format!("{id} (en)")), ("cs".to_owned(), format!("{id} (cs)"))].into(), repo: repo.into(), ..Default::default() }
    }

    /// Each plugin once: official or custom by where it is published,
    /// installed or not, on, off, failed or going; files that can't be used
    /// and repositories that can't be read too; installed ones first.
    #[test]
    fn the_list() {
        let inst = [
            installed("ftp", Some(update::REPO), "0.1.0"),
            installed("search", Some(update::REPO), "0.5.0"),
            // official id, but published elsewhere: not the official one
            installed("scp", Some("someone/scp-fork"), "9.0.0"),
            installed("mine", Some("me/mine"), "1.0.0"),
            installed("hand", None, "1.0.0"),
            installed("broken-start", Some(update::REPO), "1.0.0"),
            installed("going", Some(update::REPO), "1.0.0"),
        ];
        let off = [official("ftp", ""), official("search", ""), official("scp", ""), official("viewer", ""), official("lto", "me/RustySalamander-LTOCatalog"), official("broken-start", ""), official("going", "")];
        let manifest = |id: &str, key: &str| Ok(Official { id: id.into(), name: [("en".to_owned(), format!("{id} from a repo"))].into(), key: key.into(), ..Default::default() });
        let repos = [
            ("me/mine".to_owned(), manifest("mine", "KEY")),
            ("me/other".to_owned(), manifest("other", "")),
            ("me/clash".to_owned(), manifest("viewer", "")),
            ("me/gone".to_owned(), Err("rustysalamander-plugin.toml: 404".to_owned())),
        ];
        let broken = [(PathBuf::from(r"C:\rs\plugins\bad\bad.spl"), "not a RustySalamander plugin".to_owned())];
        let i = Inputs {
            installed: &inst,
            broken: &broken,
            running: &["ftp".into(), "scp".into(), "mine".into(), "hand".into(), "going".into()],
            errors: &[("broken-start".into(), "7z.dll is missing".into())],
            disabled: &["search".into()],
            uninstalling: &["going".into()],
            official: &off,
            repos: &repos,
            lang: "cs",
        };
        let rows = rows(&i);
        let show: Vec<(String, Option<Origin>, bool, State)> = rows.iter().map(|r| (r.key.clone(), r.origin, r.is_installed(), r.state.clone())).collect();
        let (of, cu) = (Some(Origin::Official), Some(Origin::Custom));
        let s = |k: &str, o: Option<Origin>, inst: bool, st: State| (k.to_owned(), o, inst, st);
        assert_eq!(
            show,
            [
                s(r"file:C:\rs\plugins\bad\bad.spl", None, true, State::Broken("not a RustySalamander plugin".into())),
                s("broken-start", of, true, State::Failed("7z.dll is missing".into())),
                s("ftp", of, true, State::On),
                s("going", of, true, State::Uninstalling),
                s("hand", cu, true, State::On),
                s("mine", cu, true, State::On),
                s("scp", cu, true, State::On),
                s("search", of, true, State::Off),
                s("lto", of, false, State::NotInstalled),
                s("other", cu, false, State::NotInstalled),
                s("viewer", of, false, State::NotInstalled),
                s("repo:me/clash", cu, false, State::RepoError("Its plugin has the id \"viewer\" of another plugin in the list.".into())),
                s("repo:me/gone", cu, false, State::RepoError("rustysalamander-plugin.toml: 404".into())),
            ]
        );
        let row = |k: &str| rows.iter().find(|r| r.key == k).unwrap();
        assert_eq!(row("viewer").name, "viewer (cs)", "named in the language in use");
        assert_eq!(row("lto").source.as_ref().unwrap().repo, "me/RustySalamander-LTOCatalog", "the list says where it is published");
        assert_eq!(row("lto").source.as_ref().unwrap().tag, "lto-v");
        let mine = row("mine");
        assert_eq!((mine.added.as_deref(), mine.key_pub.as_str()), (Some("me/mine"), "KEY"), "installed from a repository the user added");
        assert_eq!((row("other").added.as_deref(), row("other").source.as_ref().unwrap().repo.as_str()), (Some("me/other"), "me/other"));
        assert!(row("hand").source.is_none() && row("hand").added.is_none(), "copied by hand: published nowhere");
        assert_eq!(row("scp").added, None);
        // folders: only one of its own in the plugins folder
        let plugins = Path::new(r"C:\rs\plugins");
        assert_eq!(row("ftp").folder(plugins).as_deref(), Some("ftp"));
        assert_eq!(row(r"file:C:\rs\plugins\bad\bad.spl").folder(plugins).as_deref(), Some("bad"));
        assert_eq!(row("viewer").folder(plugins), None);
        let mut loose = row("ftp").clone();
        loose.installed.as_mut().unwrap().file = PathBuf::from(r"C:\rs\plugins\loose.spl");
        assert_eq!(loose.folder(plugins), None, "a plugin file loose in the plugins folder");

        // the official list unreadable: an installed plugin from the program's repository still counts as official
        let i = Inputs { installed: &inst, official: &[], ..Default::default() };
        let rows = super::rows(&i);
        assert_eq!(rows.iter().find(|r| r.id == "ftp").unwrap().origin, Some(Origin::Official));
        assert_eq!(rows.iter().find(|r| r.id == "mine").unwrap().origin, Some(Origin::Custom));
        assert_eq!(rows.len(), inst.len(), "nothing else known");
    }

    /// The catalog reads each repository's releases once, offers the
    /// newest release of each plugin not installed and a newer one of each
    /// installed, and keeps the official list for when GitHub can't be
    /// reached.
    #[test]
    fn the_catalog() {
        let now = abi::VERSION;
        let program_repo = format!(
            r#"[
            {{"tag_name": "ftp-v0.2.0", "draft": false, "html_url": "f", "assets": [{{"name": "ftp-0.2.0-api{now}.zip", "browser_download_url": "fz", "size": 5}}]}},
            {{"tag_name": "viewer-v0.7.0", "draft": false, "html_url": "v", "assets": [{{"name": "viewer-0.7.0-api{now}.zip", "browser_download_url": "vz", "size": 4}}]}}
        ]"#
        );
        let mine_repo = format!(r#"[{{"tag_name": "mine-v1.0.0", "draft": false, "html_url": "m", "assets": [{{"name": "mine-1.0.0-api{now}.zip", "browser_download_url": "mz", "size": 3}}]}}]"#);
        let official_text = "serial = 1\nexpires = \"2999-12-31\"\n\n[[plugin]]\nid = \"ftp\"\nname = { en = \"FTP\" }\n\n[[plugin]]\nid = \"viewer\"\nname = { en = \"Viewer\" }\n";
        let t = tempfile::tempdir().unwrap();
        let plugins = t.path().join("plugins");
        std::fs::create_dir_all(&plugins).unwrap();
        let inst = [installed("ftp", Some(update::REPO), "0.1.0")];
        let mut asked = Vec::new();
        let c = read_catalog(
            &inst,
            &["me/mine".into(), "me/broken".into()],
            Some(&plugins),
            &mut || Ok(update::tests::signed(official_text)),
            &mut |repo| if repo == "me/mine" { Ok("id = \"mine\"\nname = { en = \"Mine\" }".into()) } else { Err("404".into()) },
            &mut |repo| {
                asked.push(repo.to_owned());
                Ok(if repo == "me/mine" { mine_repo.clone() } else { program_repo.clone() })
            },
        );
        assert_eq!(asked, [update::REPO, "me/mine"], "each repository once");
        assert!(!c.cached);
        assert_eq!(c.official.as_ref().unwrap().as_ref().unwrap().len(), 2);
        assert_eq!(c.repos[0].1.as_ref().unwrap().id, "mine");
        assert!(c.repos[1].1.as_ref().unwrap_err().contains("404"));
        let version = |id: &str| c.releases[id].as_ref().unwrap().as_ref().map(|r| r.version.clone());
        assert_eq!(version("ftp").as_deref(), Some("0.2.0"), "a newer release of an installed plugin");
        assert_eq!(version("viewer").as_deref(), Some("0.7.0"));
        assert_eq!(version("mine").as_deref(), Some("1.0.0"));
        // up to date
        let inst = [installed("ftp", Some(update::REPO), "0.2.0")];
        let c = read_catalog(&inst, &[], Some(&plugins), &mut || Err("offline".into()), &mut |_| unreachable!(), &mut |_| Ok(program_repo.clone()));
        assert_eq!(c.releases["ftp"], Ok(None));
        assert!(c.cached, "the copy from last time");
        assert!(c.releases.contains_key("viewer"), "the kept list still offers the official plugins");
        // GitHub can't be reached: errors for each, the kept list still there
        let c = read_catalog(&inst, &[], Some(&plugins), &mut || Err("offline".into()), &mut |_| unreachable!(), &mut |_| Err("offline".into()));
        assert_eq!(c.releases["viewer"], Err("offline".into()));
        // nothing kept, nothing read
        let c = read_catalog(&inst, &[], None, &mut || Err("offline".into()), &mut |_| unreachable!(), &mut |_| Err("offline".into()));
        assert_eq!(c.official, Some(Err("offline".into())));
        assert_eq!(c.releases.keys().collect::<Vec<_>>(), ["ftp"]);
    }
}
