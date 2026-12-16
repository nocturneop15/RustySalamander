//! Settings → Plugins: one list of every plugin (installed or not, official
//! or from a repository the user added), and the selected plugin on the
//! right: what it is, Install / Update / Uninstall, on or off, and its
//! settings (the files it opens, its shortcuts, its state).
//!
//! The list comes from [`crate::plugins::list`]; what isn't on this
//! computer is read from GitHub when the tab is first shown, and again on
//! Refresh. A plugin installed for the first time is loaded at once; an
//! update of one, and an uninstall, take effect at the next start.

use std::collections::BTreeSet;
use std::path::PathBuf;

use eframe::egui::{self, RichText, Ui};
use sal_core::config::{Config, Uninstall};
use sal_core::encoding::{display_path, format_size};
use sal_ui::layout;

use crate::i18n::{tr, trf};
use crate::plugins::list::{self, Catalog, CatalogJob, Installed, ManifestJob, Origin, Row, State};
use crate::update::{self, Install, Progress, Target, Update};

/// The width of the list on the left.
const LIST_WIDTH: f32 = 360.0;

/// A plugin's settings, as the program knows them (for the right side).
pub struct Details {
    pub id: String,
    /// The viewers and editors it registers, one line each.
    pub openers: Vec<String>,
    /// What it says about itself while it runs.
    pub status: String,
    /// Its commands that can have keys.
    pub keys: Vec<KeyRow>,
    /// Every command has the plugin's own keys.
    pub keys_default: bool,
}

/// A plugin's command and its keys, each with what else it is bound to.
pub struct KeyRow {
    pub command: String,
    pub label: String,
    pub keys: Vec<(String, Vec<String>)>,
}

/// What the program tells the tab each frame.
pub struct Env {
    pub installed: Vec<Installed>,
    pub broken: Vec<(PathBuf, String)>,
    pub running: Vec<String>,
    pub errors: Vec<(String, String)>,
    pub details: Vec<Details>,
    pub plugins_dir: Option<PathBuf>,
    /// The language names are shown in.
    pub lang: String,
    /// A plugin command whose next key is being recorded: (plugin, command).
    pub recording: Option<(String, String)>,
    /// How tall the list may be.
    pub height: f32,
}

/// What the program does after the tab is drawn.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// Plugins were turned on or off, or uninstalled: start and stop them.
    PluginsChanged,
    /// A plugin was installed into this folder: load it.
    Installed(PathBuf),
    KeyRemove(String, String, String),
    KeyRecord(String, String),
    KeyReset(String),
    Restart,
    Open(String),
}

/// The tab's state, kept while the program runs.
#[derive(Default)]
pub struct PluginDialog {
    selected: Option<String>,
    catalog: Option<Catalog>,
    reading: Option<CatalogJob>,
    /// Installs and updates started here, by plugin id.
    jobs: Vec<(String, Install)>,
    /// Installs already handed to the program to load.
    loaded: BTreeSet<String>,
    /// A plugin from a repository the user added, waiting for a yes.
    confirm_install: Option<String>,
    /// Uninstall asked for: the plugin's key, and whether what it saved goes too.
    confirm_uninstall: Option<(String, bool)>,
    /// Plugins whose saved settings are not to be brought back on install.
    no_restore: BTreeSet<String>,
    /// "Add repository…": what is typed, the repository being read, why it
    /// can't be added.
    adding: Option<Adding>,
    /// Why the last action failed (an install refused before it started).
    problem: Option<(String, String)>,
}

#[derive(Default)]
struct Adding {
    text: String,
    job: Option<(String, ManifestJob)>,
    error: Option<String>,
}

impl PluginDialog {
    /// Use `c` as what was read from GitHub.
    #[cfg(test)]
    pub fn catalog_for_test(&mut self, c: Catalog) {
        self.catalog = Some(c);
        self.reading = None;
    }

    /// The plugin selected (its list key).
    #[cfg(test)]
    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    /// Start reading what is on GitHub.
    fn read(&mut self, ctx: &egui::Context, cfg: &Config, env: &Env) {
        self.reading = Some(list::start_catalog(ctx, env.installed.clone(), cfg.plugin_repos.clone(), env.plugins_dir.clone()));
    }

    /// Draw the tab; `cfg` is changed in place (plugins turned on or off,
    /// uninstalled, repositories added, keys pinned).
    pub fn show(&mut self, ui: &mut Ui, cfg: &mut Config, env: &Env) -> Vec<Act> {
        let mut acts = Vec::new();
        if self.catalog.is_none() && self.reading.is_none() {
            self.read(ui.ctx(), cfg, env);
        }
        if let Some(c) = self.reading.as_ref().and_then(|j| j.lock().unwrap().take()) {
            self.catalog = Some(c);
            self.reading = None;
        }
        self.poll_adding(ui.ctx(), cfg, env);
        // installs that finished: loaded once
        for (id, job) in &self.jobs {
            if let Progress::Installed { dir, .. } = &*job.lock().unwrap() {
                if self.loaded.insert(id.clone()) {
                    acts.push(Act::Installed(dir.clone()));
                }
            }
        }
        let uninstalling: Vec<String> = cfg.uninstall_plugins.iter().map(|u| u.folder.clone()).collect();
        let no_list = Vec::new();
        let official = self.catalog.as_ref().and_then(|c| c.official.as_ref()).and_then(|o| o.as_ref().ok()).unwrap_or(&no_list);
        let no_repos = Vec::new();
        let repos = self.catalog.as_ref().map(|c| &c.repos).unwrap_or(&no_repos);
        let rows = list::rows(&list::Inputs {
            installed: &env.installed,
            broken: &env.broken,
            running: &env.running,
            errors: &env.errors,
            disabled: &cfg.disabled_plugins,
            uninstalling: &uninstalling,
            official,
            repos,
            lang: &env.lang,
        });
        if !self.selected.as_ref().is_some_and(|s| rows.iter().any(|r| r.key == *s)) {
            self.selected = rows.first().map(|r| r.key.clone());
        }
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(LIST_WIDTH, env.height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(LIST_WIDTH);
                self.show_list(ui, cfg, env, &rows);
            });
            // a line as tall as the list: a separator would take all the
            // height there is, and the dialog window, sized to its content,
            // would grow with it frame after frame
            let (rect, _) = ui.allocate_exact_size(egui::vec2(layout::GAP, env.height), egui::Sense::hover());
            ui.painter().vline(rect.center().x, rect.y_range(), ui.visuals().widgets.noninteractive.bg_stroke);
            ui.vertical(|ui| {
                egui::ScrollArea::vertical().id_salt("plugin_details").max_height(env.height).auto_shrink([false, true]).show(ui, |ui| {
                    match rows.iter().find(|r| Some(&r.key) == self.selected.as_ref()) {
                        Some(row) => self.show_details(ui, cfg, env, row, &mut acts),
                        None => {
                            ui.label(RichText::new(tr("No plugins found.")).weak());
                        }
                    }
                });
            });
        });
        acts
    }

    /// The list, what is being read, and Add repository / Refresh.
    fn show_list(&mut self, ui: &mut Ui, cfg: &mut Config, env: &Env, rows: &[Row]) {
        let list_h = (env.height - 120.0).max(160.0);
        // drawn like a file panel: a header, striped rows, the selected one
        // highlighted across the whole row, which a click anywhere selects
        let row_h = crate::app::row_height(ui);
        let font = egui::TextStyle::Body.resolve(ui.style());
        let width_of = |texts: &[&str]| texts.iter().map(|t| ui.fonts(|f| f.layout_no_wrap(t.to_string(), font.clone(), egui::Color32::WHITE).size().x)).fold(0.0, f32::max).ceil() + 2.0;
        let widths = [
            width_of(&[tr("Source"), tr("Official"), tr("Custom")]),
            width_of(&[tr("Installed"), tr("yes"), tr("no"), tr("until restart")]),
            width_of(&[tr("Active"), tr("on"), tr("off"), tr("error")]),
        ];
        let mut picked = None;
        ui.push_id("plugin_list", |ui| {
            egui_extras::TableBuilder::new(ui)
                .striped(true)
                .resizable(false)
                .auto_shrink([false, true])
                .sense(egui::Sense::click())
                .max_scroll_height(list_h)
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(egui_extras::Column::remainder().clip(true))
                .column(egui_extras::Column::exact(widths[0]))
                .column(egui_extras::Column::exact(widths[1]))
                .column(egui_extras::Column::exact(widths[2]))
                .header(row_h, |mut h| {
                    for title in [tr("Name"), tr("Source"), tr("Installed"), tr("Active")] {
                        h.col(|ui| {
                            ui.add(egui::Label::new(RichText::new(title).strong()).selectable(false));
                        });
                    }
                })
                .body(|body| {
                    body.rows(row_h, rows.len(), |mut row| {
                        let r = &rows[row.index()];
                        let selected = self.selected.as_deref() == Some(r.key.as_str());
                        row.set_selected(selected);
                        let (source, installed, active) = columns(r);
                        for text in [r.name.as_str(), source, installed, active] {
                            row.col(|ui| {
                                let color = if selected { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
                                ui.add(egui::Label::new(RichText::new(text).color(color)).truncate().selectable(false));
                            });
                        }
                        if row.response().clicked() {
                            picked = Some(r.key.clone());
                        }
                    });
                });
        });
        if let Some(key) = picked {
            if self.selected.as_ref() != Some(&key) {
                self.confirm_install = None;
                self.confirm_uninstall = None;
            }
            self.selected = Some(key);
        }
        ui.add_space(layout::GAP_SMALL);
        match (&self.reading, self.catalog.as_ref().and_then(|c| c.official.as_ref())) {
            (Some(_), _) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(tr("Looking for plugins on GitHub…")).small());
                });
            }
            (None, Some(Err(e))) => {
                ui.colored_label(ui.visuals().warn_fg_color, RichText::new(trf("The list of official plugins couldn't be read: {error}", &[("error", e)])).small());
            }
            (None, Some(Ok(_))) if self.catalog.as_ref().is_some_and(|c| c.cached) => {
                ui.label(RichText::new(tr("GitHub can't be reached: the official plugins as they were last time.")).small().weak());
            }
            _ => {}
        }
        ui.horizontal(|ui| {
            if ui.button(tr("Add repository…")).on_hover_text(tr("List the plugin of a GitHub repository that isn't an official one")).clicked() {
                self.adding = Some(Adding::default());
            }
            if ui.add_enabled(self.reading.is_none(), egui::Button::new(tr("Refresh"))).on_hover_text(tr("Look for plugins and their new versions on GitHub again")).clicked() {
                self.read(ui.ctx(), cfg, env);
            }
        });
        let mut cancel = false;
        if let Some(adding) = &mut self.adding {
            ui.add_space(layout::GAP_SMALL);
            layout::group_frame(ui.style()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(tr("The repository on GitHub, as owner/name or its address:"));
                let busy = adding.job.is_some();
                let field = ui.add_enabled(!busy, layout::text_field(&mut adding.text).hint_text("owner/name").desired_width(f32::INFINITY));
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if let Some(e) = &adding.error {
                    ui.colored_label(ui.visuals().error_fg_color, RichText::new(e.as_str()).small());
                }
                if busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(tr("Reading the repository…")).small());
                    });
                }
                let mut add = enter;
                ui.horizontal(|ui| {
                    add |= ui.add_enabled(!busy && !adding.text.trim().is_empty(), egui::Button::new(tr("Add"))).clicked();
                    cancel = ui.button(tr("Cancel")).clicked();
                });
                if add && !busy {
                    match update::parse_repo(&adding.text) {
                        None => adding.error = Some(tr("That isn't a GitHub repository: type owner/name, or its address.").to_owned()),
                        Some(repo) if cfg.plugin_repos.iter().any(|r| r.eq_ignore_ascii_case(&repo)) => adding.error = Some(trf("{repo} is in the list already.", &[("repo", &repo)])),
                        Some(repo) => {
                            adding.error = None;
                            adding.job = Some((repo.clone(), list::start_manifest(ui.ctx(), repo)));
                        }
                    }
                }
            });
        }
        if cancel {
            self.adding = None;
        }
        ui.add_space(layout::GAP_SMALL);
        if let Some(dir) = &env.plugins_dir {
            ui.label(RichText::new(trf("Plugins are installed in {dir}.", &[("dir", &display_path(dir))])).small().weak());
        }
    }

    /// A repository being added: in the list once it reads.
    fn poll_adding(&mut self, ctx: &egui::Context, cfg: &mut Config, env: &Env) {
        let Some(adding) = &mut self.adding else { return };
        let Some((repo, job)) = &adding.job else { return };
        let Some(r) = job.lock().unwrap().take() else { return };
        let repo = repo.clone();
        adding.job = None;
        match r {
            Ok(m) => {
                cfg.plugin_repos.push(repo);
                self.adding = None;
                self.selected = Some(m.id.clone());
                // its releases too
                self.read(ctx, cfg, env);
            }
            Err(e) => adding.error = Some(trf("{repo} can't be added: {error}", &[("repo", &repo), ("error", &e)])),
        }
    }

    /// The selected plugin.
    fn show_details(&mut self, ui: &mut Ui, cfg: &mut Config, env: &Env, row: &Row, acts: &mut Vec<Act>) {
        ui.label(RichText::new(row.name.as_str()).heading());
        if !row.description.is_empty() {
            ui.label(row.description.as_str());
        }
        if let Some(i) = &row.installed {
            ui.label(RichText::new(trf("Version {version} · interface {interface}", &[("version", &i.version), ("interface", &i.interface)])).small().weak())
                .on_hover_text(display_path(&i.file));
        }
        match (&row.origin, &row.source, &row.added) {
            (Some(Origin::Official), Some(s), _) => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("Official plugin, from")).small());
                    repo_link(ui, &s.repo, acts);
                });
            }
            (Some(Origin::Custom), source, added) => {
                let repo = added.clone().or_else(|| source.as_ref().map(|s| s.repo.clone()));
                match repo {
                    Some(repo) => {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(tr("Custom plugin, from")).small());
                            repo_link(ui, &repo, acts);
                        });
                        let signed = cfg.plugin_keys.contains_key(&repo) || !row.key_pub.is_empty();
                        let text = if signed {
                            tr("Not checked by RustySalamander. Its repository signs its releases: each download is checked against that signature.")
                        } else {
                            tr("Not checked by RustySalamander, and not signed: install it only if you trust whoever publishes it.")
                        };
                        ui.label(RichText::new(text).small().color(ui.visuals().warn_fg_color));
                    }
                    None if row.is_installed() => {
                        ui.label(RichText::new(tr("Custom plugin, copied into the plugins folder by hand; it isn't updated.")).small());
                    }
                    None => {}
                }
            }
            _ => {}
        }
        ui.add_space(layout::GAP);
        match &row.state {
            State::Broken(why) => {
                if let Some(f) = &row.broken_file {
                    ui.label(RichText::new(display_path(f)).small());
                }
                ui.colored_label(ui.visuals().warn_fg_color, trf("It can't be used: {why}", &[("why", why)]));
                ui.add_space(layout::GAP);
                self.uninstall_controls(ui, cfg, env, row, acts);
            }
            State::RepoError(why) => {
                ui.colored_label(ui.visuals().warn_fg_color, trf("Its plugin can't be listed: {why}", &[("why", why)]));
                ui.add_space(layout::GAP);
                self.remove_repo_button(ui, cfg, row);
            }
            State::NotInstalled => {
                self.install_controls(ui, cfg, env, row, acts);
                ui.add_space(layout::GAP);
                self.remove_repo_button(ui, cfg, row);
            }
            State::Uninstalling => {
                ui.label(tr("Uninstalled: it is removed when RustySalamander starts again."));
                if ui.button(tr("Keep it")).on_hover_text(tr("Don't uninstall it after all; it is turned on again")).clicked() {
                    if let Some(folder) = env.plugins_dir.as_deref().and_then(|p| row.folder(p)) {
                        cfg.uninstall_plugins.retain(|u| u.folder != folder);
                    }
                    acts.push(Act::PluginsChanged);
                }
            }
            State::On | State::Off | State::Failed(_) => {
                let mut on = !cfg.disabled_plugins.contains(&row.id);
                if ui.checkbox(&mut on, tr("Turned on")).on_hover_text(tr("A plugin that is off changes nothing; this applies at once")).changed() {
                    if on {
                        cfg.disabled_plugins.retain(|d| *d != row.id);
                    } else {
                        cfg.disabled_plugins.push(row.id.clone());
                    }
                    acts.push(Act::PluginsChanged);
                }
                self.update_controls(ui, cfg, row, acts);
                ui.add_space(layout::GAP_SMALL);
                self.uninstall_controls(ui, cfg, env, row, acts);
                ui.add_space(layout::GAP);
                match &row.state {
                    State::Failed(e) => {
                        ui.colored_label(ui.visuals().warn_fg_color, RichText::new(e.as_str()).small());
                    }
                    State::Off => {
                        ui.label(RichText::new(tr("Turn it on to see its settings.")).weak());
                    }
                    _ => {
                        if let Some(d) = env.details.iter().find(|d| d.id == row.id) {
                            settings(ui, d, env, acts);
                        }
                    }
                }
            }
        }
    }

    /// Install, for a plugin not installed: its newest release, the question
    /// for one from a repository the user added, and how it goes.
    fn install_controls(&mut self, ui: &mut Ui, cfg: &mut Config, env: &Env, row: &Row, acts: &mut Vec<Act>) {
        let job = self.jobs.iter().find(|(id, _)| *id == row.id).map(|(_, j)| j.lock().unwrap().clone());
        if let Some(p) = &job {
            if progress(ui, p, acts) {
                return;
            }
        }
        let release = self.catalog.as_ref().and_then(|c| c.releases.get(&row.id));
        let release = match release {
            None if self.reading.is_some() => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tr("Looking for its newest version…"));
                });
                return;
            }
            None | Some(Ok(None)) => {
                ui.label(RichText::new(tr("It has no release for this version of RustySalamander yet.")).weak());
                return;
            }
            Some(Err(e)) => {
                ui.colored_label(ui.visuals().warn_fg_color, trf("Its releases can't be read: {error}", &[("error", e)]));
                return;
            }
            Some(Ok(Some(r))) => r.clone(),
        };
        ui.horizontal(|ui| {
            ui.label(trf("Version {version}", &[("version", &release.version)]));
            if ui.link(tr("Release page")).on_hover_text(release.page.as_str()).clicked() {
                acts.push(Act::Open(release.page.clone()));
            }
        });
        if let Err(why) = crate::plugins::program_fits(&release.program_min, &release.program_max) {
            ui.colored_label(ui.visuals().warn_fg_color, trf("This version can't be installed here: it {why}.", &[("why", &why)]));
            return;
        }
        let Some(plugins) = env.plugins_dir.clone() else { return };
        let saved = plugins.join(update::UNINSTALLED).join(&row.id);
        if saved.is_dir() {
            let mut restore = !self.no_restore.contains(&row.id);
            if ui.checkbox(&mut restore, tr("Bring back what it saved before it was uninstalled")).changed() {
                if restore {
                    self.no_restore.remove(&row.id);
                } else {
                    self.no_restore.insert(row.id.clone());
                }
            }
        }
        if let Some((id, why)) = &self.problem {
            if *id == row.id {
                ui.colored_label(ui.visuals().error_fg_color, why.as_str());
            }
        }
        let custom = row.origin == Some(Origin::Custom);
        let mut start = false;
        if self.confirm_install.as_deref() == Some(row.key.as_str()) {
            layout::group_frame(ui.style()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let repo = row.added.clone().unwrap_or_default();
                ui.label(trf("{name} isn't an official plugin: RustySalamander hasn't checked it. A plugin runs inside RustySalamander with all its rights. Install it from {repo}?", &[("name", &row.name), ("repo", &repo)]));
                layout::before_buttons(ui);
                // the safe answer is the default
                match layout::buttons(ui, &[(tr("Install"), ""), (tr("Cancel"), "")], Some(1)) {
                    Some(0) => start = true,
                    Some(_) => self.confirm_install = None,
                    None => {}
                }
            });
        } else {
            let label = if matches!(job, Some(Progress::Failed(_))) { tr("Try again") } else { tr("Install") };
            if ui.button(label).on_hover_text(tr("Downloads it and turns it on; no restart is needed")).clicked() {
                if custom && !matches!(job, Some(Progress::Failed(_))) {
                    self.confirm_install = Some(row.key.clone());
                } else {
                    start = true;
                }
            }
        }
        if start {
            self.confirm_install = None;
            self.problem = None;
            let Some(source) = row.source.clone() else { return };
            // a repository that signs: its key kept at the first install, and
            // every later one checked against it
            let key = match (cfg.plugin_keys.get(&source.repo), custom && !row.key_pub.is_empty()) {
                // an official plugin: signed by RustySalamander
                _ if row.origin == Some(crate::plugins::list::Origin::Official) => update::OFFICIAL_KEY.to_owned(),
                (Some(pinned), true) if pinned.trim() != row.key_pub.trim() => {
                    self.problem = Some((row.id.clone(), trf("The signing key of {repo} isn't the one it had when a plugin was first installed from it. It isn't installed: the repository may be in someone else's hands. Remove the repository and add it again only if you know why the key changed.", &[("repo", &source.repo)])));
                    return;
                }
                (Some(pinned), _) => pinned.clone(),
                (None, true) => {
                    cfg.plugin_keys.insert(source.repo.clone(), row.key_pub.trim().to_owned());
                    row.key_pub.trim().to_owned()
                }
                (None, false) => String::new(),
            };
            let u = Update {
                target: Target::Plugin { id: row.id.clone(), name: row.name.clone(), dir: plugins.join(&row.id) },
                current: String::new(),
                release,
                repo: source.repo,
                changelog: source.changelog,
                key,
            };
            let restore = saved.is_dir() && !self.no_restore.contains(&row.id);
            self.jobs.retain(|(id, _)| *id != row.id);
            self.loaded.remove(&row.id);
            self.jobs.push((row.id.clone(), update::install_plugin(ui.ctx(), u, restore)));
        }
    }

    /// Update to a newer version, for an installed plugin that has one.
    fn update_controls(&mut self, ui: &mut Ui, cfg: &Config, row: &Row, acts: &mut Vec<Act>) {
        let (Some(i), Some(source)) = (&row.installed, &row.source) else { return };
        if let Some((_, job)) = self.jobs.iter().find(|(id, _)| *id == row.id) {
            let p = job.lock().unwrap().clone();
            if progress(ui, &p, acts) {
                return;
            }
        }
        let Some(Ok(Some(release))) = self.catalog.as_ref().and_then(|c| c.releases.get(&row.id)) else { return };
        let newer = semver::Version::parse(&release.version).ok().zip(semver::Version::parse(&i.version).ok()).is_some_and(|(r, i)| r > i);
        if !newer {
            return;
        }
        if let Err(why) = crate::plugins::program_fits(&release.program_min, &release.program_max) {
            ui.label(RichText::new(trf("Version {version} is out, but it {why}.", &[("version", &release.version), ("why", &why)])).small().weak());
            return;
        }
        let mut start = false;
        ui.horizontal(|ui| {
            start = ui.button(trf("Update to {version}", &[("version", &release.version)])).on_hover_text(tr("Downloads it; it is installed when RustySalamander starts again. What the plugin saved stays.")).clicked();
            if ui.link(tr("Release page")).on_hover_text(release.page.as_str()).clicked() {
                acts.push(Act::Open(release.page.clone()));
            }
        });
        if start {
            let u = Update {
                target: Target::Plugin { id: row.id.clone(), name: row.name.clone(), dir: i.dir().to_path_buf() },
                current: i.version.clone(),
                release: release.clone(),
                repo: source.repo.clone(),
                changelog: source.changelog.clone(),
                key: if row.origin == Some(crate::plugins::list::Origin::Official) { update::OFFICIAL_KEY.to_owned() } else { cfg.plugin_keys.get(&source.repo).cloned().unwrap_or_default() },
            };
            self.jobs.retain(|(id, _)| *id != row.id);
            self.jobs.push((row.id.clone(), update::install(ui.ctx(), u, update::How::InPlace)));
        }
    }

    /// Uninstall…, and the question it asks.
    fn uninstall_controls(&mut self, ui: &mut Ui, cfg: &mut Config, env: &Env, row: &Row, acts: &mut Vec<Act>) {
        let Some(folder) = env.plugins_dir.as_deref().and_then(|p| row.folder(p)) else {
            if row.is_installed() {
                ui.label(RichText::new(tr("It isn't in a folder of its own in the plugins folder: remove its file by hand.")).small().weak());
            }
            return;
        };
        match &mut self.confirm_uninstall {
            Some((key, delete)) if *key == row.key => {
                let mut answer = None;
                layout::group_frame(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(trf("Uninstall {name}? It is turned off now and removed when RustySalamander starts again.", &[("name", &row.name)]));
                    ui.checkbox(delete, tr("Also delete what it saved (servers, passwords it keeps, its shortcuts)"));
                    if !*delete {
                        ui.label(RichText::new(tr("What it saved is kept, and comes back if it is installed again.")).small().weak());
                    }
                    layout::before_buttons(ui);
                    // the safe answer is the default
                    answer = layout::buttons(ui, &[(tr("Uninstall"), ""), (tr("Cancel"), "")], Some(1));
                });
                match answer {
                    Some(0) => {
                        let delete = *delete;
                        cfg.uninstall_plugins.retain(|u| u.folder != folder);
                        cfg.uninstall_plugins.push(Uninstall { folder, delete });
                        self.confirm_uninstall = None;
                        acts.push(Act::PluginsChanged);
                    }
                    Some(_) => self.confirm_uninstall = None,
                    None => {}
                }
            }
            _ => {
                if ui.button(tr("Uninstall…")).clicked() {
                    self.confirm_uninstall = Some((row.key.clone(), false));
                }
            }
        }
    }

    /// Remove repository, for a plugin from a repository the user added
    /// that isn't installed (an installed one is uninstalled first).
    fn remove_repo_button(&mut self, ui: &mut Ui, cfg: &mut Config, row: &Row) {
        let Some(repo) = row.added.clone().filter(|_| !row.is_installed()) else { return };
        if ui.button(tr("Remove repository")).on_hover_text(trf("Stop listing the plugin of {repo}", &[("repo", &repo)])).clicked() {
            cfg.plugin_repos.retain(|r| *r != repo);
            cfg.plugin_keys.remove(&repo);
            if let Some(c) = &mut self.catalog {
                c.repos.retain(|(r, _)| *r != repo);
            }
        }
    }
}

/// The Source, Installed and Active columns of a row.
fn columns(r: &Row) -> (&'static str, &'static str, &'static str) {
    let source = match r.origin {
        Some(Origin::Official) => tr("Official"),
        Some(Origin::Custom) => tr("Custom"),
        None => "–",
    };
    let installed = match r.state {
        State::Uninstalling => tr("until restart"),
        _ if r.is_installed() => tr("yes"),
        _ => tr("no"),
    };
    let active = match r.state {
        State::On => tr("on"),
        State::Off | State::Uninstalling => tr("off"),
        State::Failed(_) | State::Broken(_) => tr("error"),
        State::NotInstalled | State::RepoError(_) => "–",
    };
    (source, installed, active)
}

/// The repository as a link to its page.
fn repo_link(ui: &mut Ui, repo: &str, acts: &mut Vec<Act>) {
    let page = format!("https://github.com/{repo}");
    if ui.link(RichText::new(repo).small()).on_hover_text(page.as_str()).clicked() {
        acts.push(Act::Open(page));
    }
}

/// How an install or update goes; `true` while nothing else is to be
/// offered (it runs, or it is done).
fn progress(ui: &mut Ui, p: &Progress, acts: &mut Vec<Act>) -> bool {
    match p {
        Progress::Downloading { done, total } => {
            ui.label(trf("Downloading… {done} of {total}", &[("done", &format_size(*done)), ("total", &format_size(*total))]));
            ui.add(egui::ProgressBar::new(if *total > 0 { *done as f32 / *total as f32 } else { 0.0 }).rounding(0.0));
            true
        }
        Progress::Unpacking => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tr("Unpacking…"));
            });
            true
        }
        Progress::Installed { restored, .. } => {
            ui.label(tr("Installed."));
            if !restored.is_empty() {
                ui.label(RichText::new(trf("Brought back: {files}", &[("files", &restored.join(", "))])).small().weak());
            }
            true
        }
        Progress::Staged => {
            ui.horizontal(|ui| {
                ui.label(tr("Downloaded. It is installed when RustySalamander starts again."));
                if ui.button(tr("Restart now")).on_hover_text(tr("Closes and starts RustySalamander again")).clicked() {
                    acts.push(Act::Restart);
                }
            });
            true
        }
        Progress::Failed(e) => {
            ui.colored_label(ui.visuals().error_fg_color, trf("It failed: {error}", &[("error", e)]));
            false
        }
        Progress::Done { .. } => false,
    }
}

/// A running plugin's settings: the files it opens, its shortcuts.
fn settings(ui: &mut Ui, d: &Details, env: &Env, acts: &mut Vec<Act>) {
    if !d.status.is_empty() {
        ui.label(RichText::new(d.status.as_str()).small().weak());
    }
    if !d.openers.is_empty() {
        ui.add_space(layout::GAP_SMALL);
        ui.label(RichText::new(tr("Opens")).strong());
        for o in &d.openers {
            ui.label(RichText::new(o.as_str()).small());
        }
    }
    if d.keys.is_empty() {
        return;
    }
    ui.add_space(layout::GAP);
    // as a section of Settings → Keyboard shortcuts
    layout::group_frame(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(tr("Shortcuts")).size(ui.text_style_height(&egui::TextStyle::Body) * 1.15).strong());
        ui.label(RichText::new(tr("Keys for this plugin's commands. The program's shortcuts win over a plugin's; of two plugins, the one listed first wins.")).small().weak());
        ui.separator();
        let warn = ui.visuals().error_fg_color;
        layout::table_grid(("plugin_keys", d.id.as_str())).striped(true).num_columns(2).min_col_width(200.0).show(ui, |ui| {
            ui.label(RichText::new(tr("Command")).small().weak());
            ui.label(RichText::new(tr("Shortcuts (click to remove)")).small().weak());
            ui.end_row();
            for row in &d.keys {
                ui.label(row.label.as_str());
                ui.horizontal(|ui| {
                    for (b, others) in &row.keys {
                        let mut text = RichText::new(format!("{b} ×")).monospace();
                        let tip = if others.is_empty() {
                            tr("Click to remove").to_owned()
                        } else {
                            text = text.color(warn);
                            format!(
                                "{}\n{}\n{}",
                                trf("Also bound to: {list}", &[("list", &others.join(", "))]),
                                tr("The program's shortcuts win over a plugin's; of two plugins, the one listed first wins."),
                                tr("Click to remove")
                            )
                        };
                        if ui.add(egui::Button::new(text).small()).on_hover_text(tip).clicked() {
                            acts.push(Act::KeyRemove(d.id.clone(), row.command.clone(), b.clone()));
                        }
                    }
                    if row.keys.is_empty() {
                        ui.weak(tr("none"));
                    }
                    if env.recording.as_ref().is_some_and(|(p, c)| *p == d.id && *c == row.command) {
                        ui.label(RichText::new(tr("press keys… (Esc cancels)")).italics());
                    } else if ui.small_button(tr("+ Add…")).on_hover_text(tr("Record a custom shortcut")).clicked() {
                        acts.push(Act::KeyRecord(d.id.clone(), row.command.clone()));
                    }
                });
                ui.end_row();
            }
        });
    });
    ui.add_space(layout::GAP);
    if ui.add_enabled(!d.keys_default, egui::Button::new(tr("Reset this plugin's shortcuts"))).clicked() {
        acts.push(Act::KeyReset(d.id.clone()));
    }
}
