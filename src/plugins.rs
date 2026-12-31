//! Which plugins there are, which are on, and `ina plugin`.

use std::collections::BTreeSet;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::Arc;

use ina_plugin::{Plugin, Project, Registry, Tool, tools};

use serde_json::json;

use crate::config;
use crate::settings::File;
use crate::settings::schema::{Config, Schema};

/// Every plugin built into Ina: a new one is a crate in `plugins/` and a line here.
pub fn built_in() -> Vec<Box<dyn Plugin>> {
    vec![Box::new(ina_plugin_go::Go), Box::new(ina_plugin_typescript::TypeScript)]
}

/// A plugin's own folder.
pub fn home(plugin: &str) -> PathBuf {
    let data = std::env::var_os("INA_DATA_DIR").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share/ina"));
    data.join("plugins").join(plugin)
}

/// The settings, for these plugins.
pub fn settings(plugins: &[Box<dyn Plugin>]) -> File {
    File::new(Schema::new(plugins, &config::dir().join("themes")), &config::dir())
}

/// The names of the plugins that are on.
pub fn enabled(c: &Config) -> BTreeSet<String> {
    c.plugins.iter().filter(|p| p.1.on).map(|p| p.0.clone()).collect()
}

pub fn load(plugins: &[Box<dyn Plugin>], on: &BTreeSet<String>) -> Registry {
    Registry::load(plugins.iter().map(|p| &**p).filter(|p| on.contains(p.name())))
}

fn tools_of(p: &dyn Plugin) -> Vec<Arc<dyn Tool>> {
    Registry::load([p]).all::<dyn Tool>().map(|t| t.1).collect()
}

/// The same discovery context for the Settings offer, the install button and the CLI.
pub struct ToolCheck {
    pub plugin: &'static str,
    pub tool: Arc<dyn Tool>,
    project: Project,
    custom_command: bool,
}

impl ToolCheck {
    pub fn new(plugin: &'static str, tool: Arc<dyn Tool>, project: Project, cfg: &Config) -> Self {
        let custom_command = cfg.plugins.get(plugin).is_some_and(|p| !p.command.is_empty());
        Self { plugin, tool, project, custom_command }
    }

    pub fn needed(&self) -> bool {
        if self.tool.installed(&self.project.home) {
            return false;
        }
        let Some(server) = self.tool.server() else { return true };
        !self.custom_command && server.find(&self.project).is_err()
    }

    pub fn install(&self) -> Result<(), String> {
        self.tool.install(&self.project.home)
    }
}

const USAGE: &str = "ina plugin list
ina plugin enable <name> [--yes | --no-install]
ina plugin disable <name>";

/// Runs `ina plugin ...`, to its exit code.
pub fn command(args: &[String], plugins: &[Box<dyn Plugin>], input: &mut impl BufRead, out: &mut impl Write) -> i32 {
    match run(args, plugins, input, out) {
        Ok(()) => 0,
        Err(e) => {
            writeln!(out, "{e}").ok();
            1
        }
    }
}

fn run(args: &[String], plugins: &[Box<dyn Plugin>], input: &mut impl BufRead, out: &mut impl Write) -> Result<(), String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let io = |e: std::io::Error| e.to_string();
    let mut file = settings(plugins);
    let cfg = file.schema.config(&file.values);
    let on = enabled(&cfg);
    let find = |name: &str| {
        plugins.iter().find(|p| p.name() == name).ok_or_else(|| {
            format!("There is no plugin {name:?}. There are: {}", plugins.iter().map(|p| p.name()).collect::<Vec<_>>().join(", "))
        })
    };
    match args[..] {
        ["list"] => {
            for p in plugins {
                let own = tools_of(&**p).iter().any(|t| t.installed(&home(p.name())));
                writeln!(out, "{:3}  {:12} {}{}", if on.contains(p.name()) { "on" } else { "off" }, p.name(), p.description(),
                    if own { " (own program installed)" } else { "" }).map_err(io)?;
            }
        }
        ["enable", name] | ["enable", name, "--yes" | "--no-install"] => {
            let p = find(name)?;
            let home = home(name);
            file.set(&format!("plugins.{name}"), &json!(true))?;
            writeln!(out, "{name} is on.").map_err(io)?;
            let dir = std::env::current_dir().map_err(io)?;
            let root = crate::git::root(&dir).unwrap_or_else(|| dir.clone());
            // No editor file here. Start the same ancestor search in the invocation directory.
            let project = Project { root, file: dir.join(".ina-probe"), trusted: cfg.project_programs, home: home.clone() };
            for tool in tools_of(&**p) {
                let t = ToolCheck::new(p.name(), tool, project.clone(), &cfg);
                if !t.needed() {
                    continue;
                }
                let yes = match args.get(2) {
                    Some(&"--yes") => true,
                    Some(_) => false,
                    None => {
                        write!(out, "It can install {}\nInstall? [y/N] ", t.tool.describe()).and_then(|()| out.flush()).map_err(io)?;
                        let mut line = String::new();
                        input.read_line(&mut line).map_err(io)?;
                        matches!(line.trim(), "y" | "Y" | "yes")
                    }
                };
                if yes {
                    t.install().map_err(|e| format!("{name} is on, but installing failed: {e}"))?;
                    writeln!(out, "Installed in {}", home.display()).map_err(io)?;
                } else {
                    writeln!(out, "Not installed. Run this again to change that.").map_err(io)?;
                }
            }
        }
        ["disable", name] => {
            find(name)?;
            file.set(&format!("plugins.{name}"), &json!(false))?;
            // `name` is a built-in plugin's, so this is always a folder of Ina's own.
            tools::remove(&home(name))?;
            writeln!(out, "{name} is off.").map_err(io)?;
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}
