//! Script plugins.
//!
//! A plugin is a folder in `<config>/plugins/` with a `plugin.toml`:
//!
//! ```toml
//! name = "Weather"
//! command = "python weather.py"     # run inside the plugin folder
//!
//! [[actions]]
//! id = "temp"
//! name = "Temperature"
//! icon = "sun"                      # Lucide name (optional)
//! poll = 60                         # ask for a new title every 60 s (optional)
//! ```
//!
//! For every event the command is started once and gets one JSON line on stdin:
//! `{"event":"press"|"poll","action":"temp","param":"…"}`.
//! It may answer with one JSON line on stdout: `{"title":"21°","icon":"sun"}`.
//! Keys use the action `plugin.run` with the parameter `<folder>/<action> [param]`.

use serde::Deserialize;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Deserialize)]
pub struct PluginAction {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub poll: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub actions: Vec<PluginAction>,
}

#[derive(Debug, Clone)]
pub struct Plugin {
    /// Folder name, used in key parameters.
    pub id: String,
    pub dir: PathBuf,
    pub manifest: Manifest,
}

/// What a plugin answered; shown on its keys.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Reply {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
}

pub fn dir() -> PathBuf {
    crate::profile::store::config_dir().join("plugins")
}

/// All plugins with a valid manifest, sorted by name.
pub fn load_all() -> Vec<Plugin> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir()).into_iter().flatten().flatten() {
        let path = e.path();
        let Ok(text) = std::fs::read_to_string(path.join("plugin.toml")) else { continue };
        match toml::from_str::<Manifest>(&text) {
            Ok(manifest) => out.push(Plugin { id: e.file_name().to_string_lossy().into_owned(), dir: path, manifest }),
            Err(err) => log::warn!("plugin {}: {err}", path.display()),
        }
    }
    out.sort_by_key(|p| p.manifest.name.to_lowercase());
    out
}

/// `load_all`, re-read at most every few seconds (for the UI).
pub fn cached() -> Vec<Plugin> {
    static C: OnceLock<Mutex<(Option<Instant>, Vec<Plugin>)>> = OnceLock::new();
    let mut c = C.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    if c.0.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
        *c = (Some(Instant::now()), load_all());
    }
    c.1.clone()
}

/// Split a key parameter `plugin/action rest` into its parts.
pub fn parse(spec: &str) -> Option<(&str, &str, &str)> {
    let spec = spec.trim();
    let (target, rest) = spec.split_once(char::is_whitespace).unwrap_or((spec, ""));
    let (plugin, action) = target.split_once('/')?;
    (!plugin.is_empty() && !action.is_empty()).then_some((plugin, action, rest.trim()))
}

fn shell(cmd: &str) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new("cmd");
        c.arg("/C").raw_arg(cmd).creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        c
    }
    #[cfg(not(windows))]
    {
        let mut c = Command::new("sh");
        c.arg("-c").arg(cmd);
        c
    }
}

const TIMEOUT: Duration = Duration::from_secs(10);

/// Run one event through a plugin and return its answer (if any).
pub fn call(spec: &str, event: &str) -> Result<Reply, String> {
    call_in(&load_all(), spec, event)
}

fn call_in(plugins: &[Plugin], spec: &str, event: &str) -> Result<Reply, String> {
    let (plugin, action, param) = parse(spec).ok_or_else(|| format!("plugin: bad parameter \"{spec}\""))?;
    let p = plugins.iter().find(|p| p.id == plugin).ok_or_else(|| format!("plugin \"{plugin}\" not found"))?;
    let mut child = shell(&p.manifest.command)
        .current_dir(&p.dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{}: {e}", p.manifest.name))?;
    let msg = serde_json::json!({ "event": event, "action": action, "param": param });
    if let Some(mut stdin) = child.stdin.take() {
        let _ = writeln!(stdin, "{msg}");
    }
    let mut stdout = child.stdout.take().expect("piped");
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stdout.read_to_string(&mut s);
        s
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() < TIMEOUT => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                return Err(format!("{}: timeout", p.manifest.name));
            }
        }
    }
    let out = reader.join().unwrap_or_default();
    let line = out.lines().rev().find(|l| l.trim_start().starts_with('{'));
    Ok(line.and_then(|l| serde_json::from_str(l).ok()).unwrap_or_default())
}

/// Latest answers per key parameter, shared by the press runner and the poller.
fn replies() -> &'static Mutex<HashMap<String, Reply>> {
    static R: OnceLock<Mutex<HashMap<String, Reply>>> = OnceLock::new();
    R.get_or_init(Default::default)
}

pub fn reply(spec: &str) -> Option<Reply> {
    replies().lock().unwrap_or_else(|e| e.into_inner()).get(spec.trim()).cloned()
}

fn store(spec: &str, r: Reply) -> bool {
    let mut map = replies().lock().unwrap_or_else(|e| e.into_inner());
    if r == Reply::default() || map.get(spec) == Some(&r) {
        return false;
    }
    map.insert(spec.to_owned(), r);
    true
}

/// Press a plugin key: run it and remember the answer.
pub fn press(spec: &str, wake: &dyn Fn()) -> Result<(), String> {
    let r = call(spec, "press")?;
    if store(spec.trim(), r) {
        wake();
    }
    Ok(())
}

/// Polls the plugin keys that ask for it, in the background.
#[derive(Clone, Default)]
pub struct Poller(Arc<Mutex<Vec<String>>>);

impl Poller {
    pub fn spawn(wake: impl Fn() + Send + 'static) -> Self {
        let p = Poller::default();
        let watched = p.0.clone();
        std::thread::Builder::new()
            .name("bismuth-plugins".into())
            .spawn(move || {
                let mut last: HashMap<String, Instant> = HashMap::new();
                let mut plugins = load_all();
                let mut loaded = Instant::now();
                loop {
                    std::thread::sleep(Duration::from_secs(1));
                    if loaded.elapsed() > Duration::from_secs(10) {
                        plugins = load_all();
                        loaded = Instant::now();
                    }
                    let specs = watched.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    for spec in specs {
                        let Some((pl, ac, _)) = parse(&spec) else { continue };
                        let poll = plugins
                            .iter()
                            .find(|p| p.id == pl)
                            .and_then(|p| p.manifest.actions.iter().find(|a| a.id == ac))
                            .map_or(0, |a| a.poll);
                        if poll == 0 || last.get(&spec).is_some_and(|t| t.elapsed() < Duration::from_secs(poll)) {
                            continue;
                        }
                        last.insert(spec.clone(), Instant::now());
                        match call_in(&plugins, &spec, "poll") {
                            Ok(r) => {
                                if store(&spec, r) {
                                    wake();
                                }
                            }
                            Err(e) => log::warn!("{e}"),
                        }
                    }
                }
            })
            .expect("spawn plugin thread");
        p
    }

    /// Set which key parameters are on screen.
    pub fn watch(&self, specs: Vec<String>) {
        let mut cur = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if *cur != specs {
            *cur = specs;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_specs() {
        assert_eq!(parse("weather/temp Berlin"), Some(("weather", "temp", "Berlin")));
        assert_eq!(parse(" obs/scene "), Some(("obs", "scene", "")));
        assert_eq!(parse("nothing"), None);
    }

    #[test]
    fn runs_a_script() {
        #[cfg(windows)]
        let cmd = "echo {\"title\":\"hi\"}";
        #[cfg(not(windows))]
        let cmd = "echo '{\"title\":\"hi\"}'";
        let manifest: Manifest =
            toml::from_str(&format!("name = \"T\"\ncommand = '{cmd}'\n[[actions]]\nid = \"a\"\nname = \"A\"\n")).unwrap();
        let p = Plugin { id: "t".into(), dir: std::env::temp_dir(), manifest };
        let r = call_in(&[p], "t/a", "press");
        assert_eq!(r.unwrap().title.as_deref(), Some("hi"));
    }
}
