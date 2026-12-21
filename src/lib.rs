//! Recent Projects: a tool window listing the projects OpenIDEA has opened
//! recently. Double-click (or Enter) opens one.

use openidea_plugin::views::{Body, View, ViewEvent, Viewport, Views};
use openidea_plugin::{Error, Event, Invocation, Plugin, host, register_plugin};
use serde::Deserialize;
use std::collections::BTreeMap;

const VIEW: &str = "projects";
const NEW_WINDOW_KEY: &str = "open-in-new-window";
const REMOVED_KEY: &str = "removed";
// The plugin API has no call for recent projects, so this reads the IDE's own
// file. Its format is undocumented and may change between releases. The path
// must stay in step with the fs.read grant in plugin.toml.
const RECENT_FILE: &str = "~/Library/Application Support/ai.l0ng.openidea/recent.json";
const TILE_COLORS: [&str; 8] =
    ["#a855f7", "#3b82f6", "#84a84f", "#d946ef", "#f97316", "#14b8a6", "#ef4444", "#eab308"];

const STYLE: &str = r#"
html, body { margin: 0; height: 100%; }
[hidden] { display: none !important; }
body { display: flex; flex-direction: column; font-family: var(--openidea-font-ui); font-size: var(--openidea-font-size); }
#top { display: flex; align-items: center; gap: 4px; margin: 6px 8px; }
#search { flex: 1; min-width: 0; height: var(--openidea-h-field, 26px); padding: 0 8px; box-sizing: border-box;
  color: var(--openidea-fg); background: var(--openidea-bg-input); border: 1px solid var(--openidea-border);
  border-radius: var(--openidea-radius-control, 4px); font: inherit; outline: none; }
#search:focus { border-color: var(--openidea-focus-ring); }
#list { flex: 1; overflow-y: auto; padding: 0 4px 4px; outline: none; }
.row { display: flex; align-items: center; gap: 10px; padding: 6px 8px; border-radius: 6px; cursor: default; }
.row:hover { background: var(--openidea-bg-hover); }
.row.sel { background: var(--openidea-bg-selected); }
.row.gone { opacity: 0.55; }
.tile { flex: none; width: 24px; height: 24px; border-radius: 5px; display: flex; align-items: center;
  justify-content: center; color: #fff; font-size: 10px; font-weight: 700; }
.text { min-width: 0; flex: 1; }
.line { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.name { color: var(--openidea-fg-strong); }
.branch, .path { color: var(--openidea-fg-muted); }
.branch { margin-left: 8px; font-size: 0.9em; }
.branch svg { width: 11px; height: 11px; vertical-align: -1px; margin-right: 3px; }
.path { font-size: 0.9em; margin-top: 1px; }
.more { flex: none; visibility: hidden; width: 22px; height: 22px; padding: 0; border: 0; border-radius: 4px;
  background: none; color: var(--openidea-fg-muted); font: inherit; font-weight: 700; cursor: default; }
.row:hover .more, .row.sel .more, #options-button { visibility: visible; }
.more:hover { background: var(--openidea-bg-toolbar-hover, var(--openidea-bg-hover)); color: var(--openidea-fg); }
.menu { position: fixed; z-index: 1; min-width: 170px; padding: 4px; border-radius: 6px;
  background: var(--openidea-bg-elevated); border: 1px solid var(--openidea-border); box-shadow: 0 4px 14px rgba(0, 0, 0, 0.35); }
.menu div[data-op] { padding: 4px 10px 4px 26px; position: relative; border-radius: 4px; white-space: nowrap; cursor: default; }
.menu div[data-op]:hover { background: var(--openidea-bg-selected); color: var(--openidea-fg-strong); }
.menu .heading { padding: 4px 10px 2px; color: var(--openidea-fg-muted); font-size: 0.9em; white-space: nowrap; }
.menu div[data-op].on::before { content: "\2713"; position: absolute; left: 9px; }
.menu .ico { position: absolute; left: 7px; top: 50%; width: 14px; height: 14px; margin-top: -7px; }
.menu div[data-op].danger, .menu div[data-op].danger:hover { color: var(--openidea-danger); }
.menu .sep { height: 1px; margin: 4px 6px; background: var(--openidea-border); }
"#;

const SCRIPT: &str = r#"
const list = document.getElementById('list');
const search = document.getElementById('search');
const rowMenu = document.getElementById('menu');
const options = document.getElementById('options');
const rows = () => [...list.querySelectorAll('.row')].filter(r => !r.hidden);
const select = row => {
  list.querySelectorAll('.row.sel').forEach(r => r.classList.remove('sel'));
  if (row) { row.classList.add('sel'); row.scrollIntoView({ block: 'nearest' }); }
};
let shown = null;
let menuRow = null;
const closeMenu = () => { if (shown) shown.hidden = true; shown = null; menuRow = null; };
const showMenu = (menu, button) => {
  closeMenu();
  shown = menu;
  menu.hidden = false;
  const at = button.getBoundingClientRect();
  const size = menu.getBoundingClientRect();
  const below = at.bottom + size.height <= window.innerHeight;
  menu.style.top = Math.max(0, below ? at.bottom : at.top - size.height) + 'px';
  menu.style.left = Math.max(0, Math.min(at.right - size.width, window.innerWidth - size.width)) + 'px';
};
const open = row => { if (row) openidea.postMessage('open:' + row.dataset.path); };
const move = step => {
  const visible = rows();
  const at = visible.findIndex(r => r.classList.contains('sel'));
  select(visible[Math.max(0, Math.min(visible.length - 1, at + step))]);
};
rowMenu.addEventListener('click', e => {
  const item = e.target.closest('[data-op]');
  if (item && menuRow) openidea.postMessage(item.dataset.op + ':' + menuRow.dataset.path);
  if (item) closeMenu();
});
options.addEventListener('click', e => {
  const item = e.target.closest('[data-op]');
  if (item) { openidea.postMessage(item.dataset.op + ':' + (item.dataset.arg || '')); closeMenu(); }
});
document.getElementById('options-button').addEventListener('click', e => {
  if (shown === options) closeMenu(); else showMenu(options, e.currentTarget);
});
document.addEventListener('mousedown', e => { if (shown && !e.target.closest('.menu, .more')) closeMenu(); });
list.addEventListener('scroll', closeMenu);
list.addEventListener('click', e => {
  const button = e.target.closest('.more');
  const row = e.target.closest('.row');
  if (!button) select(row);
  else if (menuRow === row) closeMenu();
  else { select(row); showMenu(rowMenu, button); menuRow = row; }
});
list.addEventListener('dblclick', e => { if (!e.target.closest('.more')) open(e.target.closest('.row')); });
document.addEventListener('keydown', e => {
  if (e.key === 'Escape') closeMenu();
  else if (e.key === 'ArrowDown') { move(1); e.preventDefault(); }
  else if (e.key === 'ArrowUp') { move(-1); e.preventDefault(); }
  else if (e.key === 'Enter') { open(list.querySelector('.row.sel')); e.preventDefault(); }
});
search.addEventListener('input', () => {
  const q = search.value.trim().toLowerCase();
  closeMenu();
  list.querySelectorAll('.row').forEach(r => { r.hidden = !r.dataset.search.includes(q); });
  select(rows()[0]);
});
"#;

const BRANCH_ICON: &str = r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5"><circle cx="4.5" cy="3.5" r="1.75"/><circle cx="4.5" cy="12.5" r="1.75"/><circle cx="11.5" cy="5.5" r="1.75"/><path d="M4.5 5.25v5.5M11.5 7.25c0 2.5-7 1.5-7 3.5"/></svg>"#;

const FOLDER_ICON: &str = r#"<svg class="ico" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-linejoin="round"><path d="M1.5 4A1.5 1.5 0 0 1 3 2.5h3l1.75 2H13A1.5 1.5 0 0 1 14.5 6v6a1.5 1.5 0 0 1-1.5 1.5H3A1.5 1.5 0 0 1 1.5 12z"/></svg>"#;
const COPY_ICON: &str = r#"<svg class="ico" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-linecap="round"><rect x="2.5" y="4.5" width="8" height="9" rx="1.5"/><path d="M5 7.5h3M5 10h3M5.5 2.5h6A1.5 1.5 0 0 1 13 4v7"/></svg>"#;
const CLOSE_ICON: &str = r#"<svg class="ico" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-linecap="round"><path d="M3.5 3.5l9 9M12.5 3.5l-9 9"/></svg>"#;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Recent {
    path: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    opened_at_ms: f64,
    #[serde(default)]
    branch: Option<String>,
    #[serde(default)]
    missing: bool,
}

impl Recent {
    fn label(&self) -> &str {
        match self.name.as_deref() {
            Some(name) if !name.is_empty() => name,
            _ => self.path.rsplit('/').find(|part| !part.is_empty()).unwrap_or(&self.path),
        }
    }

    fn row(&self) -> String {
        let label = self.label();
        let path = tilde(&self.path);
        let branch = match self.branch.as_deref().filter(|b| !b.is_empty()) {
            Some(b) => format!(r#"<span class="branch">{BRANCH_ICON}{}</span>"#, escape(b)),
            None => String::new(),
        };
        let gone = if self.missing { " gone" } else { "" };
        let note = if self.missing { " (missing)" } else { "" };
        format!(
            concat!(
                r#"<div class="row{gone}" data-path="{key}" data-search="{search}" title="{key}">"#,
                r#"<div class="tile" style="background:{color}">{initials}</div>"#,
                r#"<div class="text"><div class="line"><span class="name">{name}</span>{branch}</div>"#,
                r#"<div class="line path">{path}{note}</div></div>"#,
                r#"<button class="more" title="More actions">&#8942;</button></div>"#
            ),
            gone = gone,
            key = escape(&self.path),
            search = escape(&format!("{label} {path}").to_lowercase()),
            color = tile_color(label),
            initials = escape(&initials(label)),
            name = escape(label),
            branch = branch,
            path = escape(&path),
            note = note,
        )
    }
}

/// Up to two letters: the first of the first and of the last word, as the
/// IDE's own Recent Projects popup shows them.
fn initials(name: &str) -> String {
    let mut words = name.split(|c: char| !c.is_alphanumeric()).filter_map(|word| word.chars().next());
    let first = words.next();
    first.into_iter().chain(words.last()).flat_map(char::to_uppercase).collect()
}

/// A colour that stays the same for a name across renders.
fn tile_color(name: &str) -> &'static str {
    let hash = name.bytes().fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    TILE_COLORS[hash as usize % TILE_COLORS.len()]
}

/// The plugin can't ask for the home directory, so it is recognised by shape.
fn tilde(path: &str) -> String {
    for root in ["/Users/", "/home/"] {
        if let Some((_user, below)) = path.strip_prefix(root).and_then(|rest| rest.split_once('/')) {
            return format!("~/{below}");
        }
    }
    path.to_owned()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Most recently opened first.
fn parse_recent(json: &str) -> Result<Vec<Recent>, Error> {
    let mut projects: Vec<Recent> =
        serde_json::from_str(json).map_err(|e| Error::Failed(format!("recent.json has an unexpected format: {e}")))?;
    projects.sort_by(|a, b| b.opened_at_ms.total_cmp(&a.opened_at_ms));
    Ok(projects)
}

fn page(projects: &[Recent], new_window: bool, removed: usize) -> String {
    let rows: String = projects.iter().map(Recent::row).collect();
    let body = match (projects.is_empty(), removed) {
        (false, _) => rows,
        (true, 0) => r#"<div class="empty">No recent projects yet.</div>"#.to_owned(),
        (true, _) => r#"<div class="empty">Every recent project is removed from this list.</div>"#.to_owned(),
    };
    let on = |active: bool| if active { " on" } else { "" };
    let restore = if removed > 0 { r#"<div data-op="restore">Show Removed Projects</div>"# } else { "" };
    format!(
        concat!(
            r#"<style>{style}</style><div id="top"><input id="search" type="search" placeholder="Search projects">"#,
            r#"<button id="options-button" class="more" title="Options">&#8942;</button></div>"#,
            r#"<div id="list" tabindex="0">{body}</div>"#,
            r#"<div id="menu" class="menu" hidden><div data-op="open-here">{folder}Open</div>"#,
            r#"<div data-op="open-new">{folder}Open in New Window</div>"#,
            r#"<div data-op="copy">{copy}Copy Path</div><div class="sep"></div>"#,
            r#"<div class="danger" data-op="remove">{close}Remove from List</div></div>"#,
            r#"<div id="options" class="menu" hidden><div class="heading">Double-click opens in</div>"#,
            r#"<div class="{new}" data-op="set-window" data-arg="new">New Window</div>"#,
            r#"<div class="{this}" data-op="set-window" data-arg="this">This Window</div>"#,
            r#"<div class="sep"></div>{restore}<div data-op="refresh">Refresh</div></div><script>{script}</script>"#
        ),
        style = STYLE,
        body = body,
        new = on(new_window).trim_start(),
        this = on(!new_window).trim_start(),
        restore = restore,
        folder = FOLDER_ICON,
        copy = COPY_ICON,
        close = CLOSE_ICON,
        script = SCRIPT,
    )
}

pub struct Main {
    recent_file: String,
}

impl Default for Main {
    fn default() -> Self {
        Self { recent_file: RECENT_FILE.to_owned() }
    }
}

impl Main {
    fn new_window() -> bool {
        // New window by default: opening in the current window replaces the
        // project that is open there.
        !matches!(host::storage::get(NEW_WINDOW_KEY), Ok(Some(v)) if v == "false")
    }

    fn projects(&self) -> Result<Vec<Recent>, Error> {
        match host::fs::read_file(&self.recent_file) {
            Ok(json) => parse_recent(&json),
            Err(Error::NotFound(_)) => Ok(Vec::new()),
            Err(e) => Err(e),
        }
    }

    /// Removed projects, each with the time it had last been opened when it
    /// was removed. The IDE keeps its list in memory and rewrites the file
    /// from it, so an entry deleted from the file would come back; removal is
    /// remembered here instead, and opening the project again shows it again.
    fn removed() -> Result<BTreeMap<String, f64>, Error> {
        match host::storage::get(REMOVED_KEY)? {
            Some(json) => serde_json::from_str(&json)
                .map_err(|e| Error::Failed(format!("the stored list of removed projects is unreadable: {e}"))),
            None => Ok(BTreeMap::new()),
        }
    }

    fn remove(&self, path: &str) -> Result<(), Error> {
        let projects = self.projects()?;
        let mut removed = Self::removed()?;
        removed.retain(|kept, _| projects.iter().any(|p| p.path == *kept));
        if let Some(project) = projects.iter().find(|p| p.path == path) {
            removed.insert(project.path.clone(), project.opened_at_ms);
        }
        let json = serde_json::to_string(&removed).map_err(|e| Error::Failed(e.to_string()))?;
        host::storage::set(REMOVED_KEY, &json)
    }
}

impl Plugin for Main {
    fn run_command(&mut self, id: &str, _ctx: &Invocation, _arg: Option<&str>) -> Result<Option<String>, Error> {
        match id {
            "show" => {
                host::reveal_view(VIEW)?;
                Ok(None)
            }
            _ => Err(format!("unknown command {id}").into()),
        }
    }

    fn handle_events(&mut self, events: &[Event], _ctx: &Invocation) {
        if events.iter().any(|e| matches!(e, Event::WatchedFilesChanged(_))) {
            host::refresh_view(VIEW);
        }
    }
}

impl Views for Main {
    fn render(&mut self, _view: &str, _viewport: Option<Viewport>, _ctx: &Invocation) -> Result<View, Error> {
        // A watch belongs to the window it was asked from and ends with it, so
        // each window's view asks again when it renders.
        let watch = host::watch_paths(&[&self.recent_file]);
        let mut projects = self.projects()?;
        let removed = Self::removed();
        let listed = projects.len();
        if let Ok(removed) = &removed {
            projects.retain(|p| !removed.get(&p.path).is_some_and(|at| *at >= p.opened_at_ms));
        }
        let view = View::new(Body::Html(page(&projects, Self::new_window(), listed - projects.len())));
        Ok(match (removed, watch) {
            (Err(e), _) => view.status(&format!("Showing removed projects too: {e}")),
            (Ok(_), Err(e)) => view.status(&format!("Auto-refresh off: {e}")),
            (Ok(_), Ok(())) => view,
        })
    }

    fn handle(&mut self, view: &str, event: ViewEvent, _ctx: &Invocation) -> Result<(), Error> {
        match event {
            // The page sends "<op>:<project path>".
            ViewEvent::Message(text) => match text.split_once(':') {
                Some(("open", path)) => host::open_project(path, Self::new_window()),
                Some(("open-here", path)) => host::open_project(path, false),
                Some(("open-new", path)) => host::open_project(path, true),
                Some(("copy", path)) => host::copy_to_clipboard(path),
                Some(("set-window", choice)) => {
                    host::storage::set(NEW_WINDOW_KEY, if choice == "this" { "false" } else { "true" })?;
                    host::refresh_view(view);
                    Ok(())
                }
                Some(("remove", path)) => {
                    self.remove(path)?;
                    host::refresh_view(view);
                    Ok(())
                }
                Some(("restore", _)) => {
                    host::storage::delete(REMOVED_KEY)?;
                    host::refresh_view(view);
                    Ok(())
                }
                Some(("refresh", _)) => {
                    host::refresh_view(view);
                    Ok(())
                }
                _ => Ok(()),
            },
            _ => Ok(()),
        }
    }
}

register_plugin!(Main, views);

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    const FILE: &str = "/cfg/recent.json";
    const SAMPLE: &str = r#"[
        {"path": "/Users/me/p/older", "name": "older", "openedAtMs": 1.0, "branch": "main", "missing": false},
        {"path": "/p/a<b>", "name": "newer & \"odd\"", "openedAtMs": 2.5, "branch": null, "missing": false},
        {"path": "/p/gone/", "openedAtMs": 0.5, "missing": true, "someFutureField": 1}
    ]"#;

    fn setup(recent: Option<&str>) -> (MockHost, Main) {
        let host = MockHost::install().with_capabilities(&["fs.read:/cfg", "storage", "events", "clipboard"]);
        if let Some(text) = recent {
            host.add_external_file(FILE, text);
        }
        (host, Main { recent_file: FILE.to_owned() })
    }

    fn html(view: View) -> String {
        match view.body {
            Body::Html(html) => html,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn lists_projects_most_recent_first_with_escaped_text() {
        let (host, mut plugin) = setup(Some(SAMPLE));
        let view = plugin.render(VIEW, None, &host.invocation()).unwrap();
        assert_eq!(view.status, None);
        let html = html(view);
        let at = |needle: &str| html.find(needle).unwrap_or_else(|| panic!("{needle} not in {html}"));
        let (newer, older, gone) = (
            at(r#"<span class="name">newer &amp; &quot;odd&quot;</span>"#),
            at(r#"<span class="name">older</span>"#),
            at(r#"<span class="name">gone</span>"#),
        );
        assert!(newer < older && older < gone);
        at(r#"data-path="/p/a&lt;b&gt;""#);
        at(r#"<div class="line path">~/p/older</div>"#);
        at("</svg>main</span>");
        at(r#"<div class="line path">/p/gone/ (missing)</div>"#);
        assert_eq!(html.matches(r#"<button class="more""#).count(), 3);
        at(r#"<div class="on" data-op="set-window" data-arg="new">New Window</div>"#);
        at(r#"<div class="" data-op="set-window" data-arg="this">This Window</div>"#);
        assert!(!html.contains("a<b>"));
    }

    #[test]
    fn menu_messages_open_in_the_chosen_window_or_copy_the_path() {
        let (host, mut plugin) = setup(Some(SAMPLE));
        let ctx = host.invocation();
        for message in ["open-here:/p/a", "open-new:/p/b", "copy:/p/c:d", "unknown:/p/e", "no-separator"] {
            plugin.handle(VIEW, ViewEvent::Message(message.into()), &ctx).unwrap();
        }
        assert_eq!(host.opened_projects(), [("/p/a".to_owned(), false), ("/p/b".to_owned(), true)]);
        assert_eq!(host.clipboard().as_deref(), Some("/p/c:d"));
    }

    #[test]
    fn initials_and_home_shortening() {
        let cases = [("reports", "R"), ("simple-nameserver-host-rules", "SR"), ("tld_specs", "TS"), (".dot", "D")];
        for (name, expected) in cases {
            assert_eq!(initials(name), expected, "{name}");
        }
        let paths = [("/Users/me/a/b", "~/a/b"), ("/home/me/a", "~/a"), ("/Users/me", "/Users/me"), ("/opt/x", "/opt/x")];
        for (path, expected) in paths {
            assert_eq!(tilde(path), expected, "{path}");
        }
    }

    #[test]
    fn rendering_watches_the_file_and_a_change_refreshes_the_view() {
        let (host, mut plugin) = setup(Some(SAMPLE));
        let ctx = host.invocation();
        plugin.render(VIEW, None, &ctx).unwrap();
        assert_eq!(host.watched_paths(), [FILE]);
        plugin.handle_events(&[Event::WatchedFilesChanged(Default::default())], &ctx);
        assert_eq!(host.refreshed_views(), [VIEW]);
    }

    #[test]
    fn a_refused_watch_is_reported_in_the_status() {
        let host = MockHost::install().with_capabilities(&["fs.read:/cfg", "storage"]);
        host.add_external_file(FILE, SAMPLE);
        let mut plugin = Main { recent_file: FILE.to_owned() };
        let view = plugin.render(VIEW, None, &host.invocation()).unwrap();
        assert!(view.status.unwrap().contains("Auto-refresh off"));
    }

    #[test]
    fn a_missing_or_empty_file_is_a_message() {
        for recent in [None, Some("[]")] {
            let (host, mut plugin) = setup(recent);
            let view = plugin.render(VIEW, None, &host.invocation()).unwrap();
            let html = html(view);
            assert!(html.contains(r#"<div class="empty">No recent projects yet.</div>"#));
            assert!(html.contains(r#"id="options-button""#), "the options stay reachable");
        }
    }

    #[test]
    fn an_unreadable_format_is_an_error() {
        let (host, mut plugin) = setup(Some(r#"{"projects": []}"#));
        let err = plugin.render(VIEW, None, &host.invocation()).unwrap_err();
        assert!(matches!(err, Error::Failed(m) if m.contains("unexpected format")));
    }

    #[test]
    fn a_removed_project_stays_hidden_until_it_is_opened_again_or_restored() {
        let (host, mut plugin) = setup(Some(SAMPLE));
        let ctx = host.invocation();
        let older = r#"<span class="name">older</span>"#;
        let restore = r#"data-op="restore""#;
        let shows = |plugin: &mut Main| {
            let page = html(plugin.render(VIEW, None, &ctx).unwrap());
            (page.contains(older), page.contains(restore), page.matches(r#"<button class="more" title="More"#).count())
        };
        assert_eq!(shows(&mut plugin), (true, false, 3));

        plugin.handle(VIEW, ViewEvent::Message("remove:/Users/me/p/older".into()), &ctx).unwrap();
        plugin.handle(VIEW, ViewEvent::Message("remove:/p/not-listed".into()), &ctx).unwrap();
        assert_eq!(shows(&mut plugin), (false, true, 2));

        host.add_external_file(FILE, &SAMPLE.replace(r#""openedAtMs": 1.0"#, r#""openedAtMs": 9.0"#));
        assert_eq!(shows(&mut plugin), (true, false, 3));

        plugin.handle(VIEW, ViewEvent::Message("remove:/p/gone/".into()), &ctx).unwrap();
        assert_eq!(shows(&mut plugin), (true, true, 2));
        plugin.handle(VIEW, ViewEvent::Message("restore:".into()), &ctx).unwrap();
        assert_eq!(shows(&mut plugin), (true, false, 3));

        for path in ["/Users/me/p/older", "/p/a<b>", "/p/gone/"] {
            plugin.handle(VIEW, ViewEvent::Message(format!("remove:{path}")), &ctx).unwrap();
        }
        let page = html(plugin.render(VIEW, None, &ctx).unwrap());
        assert!(page.contains("Every recent project is removed from this list.") && page.contains(restore));
    }

    #[test]
    fn an_unreadable_removed_list_is_reported_and_not_overwritten() {
        let (host, mut plugin) = setup(Some(SAMPLE));
        let ctx = host.invocation();
        host::storage::set(REMOVED_KEY, "not json").unwrap();
        let view = plugin.render(VIEW, None, &ctx).unwrap();
        assert!(view.status.as_deref().unwrap().contains("Showing removed projects too"));
        assert_eq!(html(view).matches(r#"<button class="more" title="More"#).count(), 3);
        plugin.handle(VIEW, ViewEvent::Message("remove:/p/gone/".into()), &ctx).unwrap_err();
        assert_eq!(host::storage::get(REMOVED_KEY).unwrap().as_deref(), Some("not json"));
    }

    #[test]
    fn the_double_click_window_follows_the_option_and_is_shown_checked() {
        let (host, mut plugin) = setup(Some(SAMPLE));
        let ctx = host.invocation();
        plugin.handle(VIEW, ViewEvent::Message("open:/p/newer".into()), &ctx).unwrap();
        plugin.handle(VIEW, ViewEvent::Message("set-window:this".into()), &ctx).unwrap();
        plugin.handle(VIEW, ViewEvent::Message("open:/p/older".into()), &ctx).unwrap();
        let page = html(plugin.render(VIEW, None, &ctx).unwrap());
        assert!(page.contains(r#"<div class="on" data-op="set-window" data-arg="this">"#));
        plugin.handle(VIEW, ViewEvent::Message("set-window:new".into()), &ctx).unwrap();
        plugin.handle(VIEW, ViewEvent::Message("open:/p/again".into()), &ctx).unwrap();
        plugin.handle(VIEW, ViewEvent::Message("refresh:".into()), &ctx).unwrap();
        assert_eq!(
            host.opened_projects(),
            [("/p/newer".to_owned(), true), ("/p/older".to_owned(), false), ("/p/again".to_owned(), true)]
        );
        assert_eq!(host.refreshed_views(), [VIEW, VIEW, VIEW]);
    }
}
