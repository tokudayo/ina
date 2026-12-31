//! TypeScript and JavaScript, through the project's native server or an LSP adapter for tsserver.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ina_plugin::{LanguageServer, Launch, Plugin, Project, Registry, Tool, tools};

const VERSION: &str = "7.0.2";
const URL: &str = "https://registry.npmjs.org/@typescript/typescript-darwin-arm64/-/typescript-darwin-arm64-7.0.2.tgz";
/// npm's `dist.integrity` for it, in hex.
const SHA512: &str = "828c336abf4cc12fda456a7a7f76b8294ab34630198ceb2618d08ce8b713817ba6f9d05f82c05530df8082f38209b82e5f289c93a2c986906ccf131e6c9f2cc8";

const ADAPTER_URL: &str = "https://registry.npmjs.org/typescript-language-server/-/typescript-language-server-5.3.0.tgz";
const ADAPTER_SHA512: &str = "e69ba87f164780574062d7cda66c0202f82d698820f30ad49c7df49bb65edd0ba0b8877944d45a74a012a4ea720f14f251d005e751638537639ed2f0fc4b9671";

pub struct TypeScript;

impl Plugin for TypeScript {
    fn name(&self) -> &'static str {
        "typescript"
    }

    fn title(&self) -> &'static str {
        "TypeScript"
    }

    fn description(&self) -> &'static str {
        "Errors, hover, definitions, references and symbols for TypeScript and JavaScript"
    }

    fn register(&self, r: &mut Registry) {
        r.add::<dyn LanguageServer>(Arc::new(Server));
        if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            r.add::<dyn Tool>(Arc::new(Own));
        }
    }
}

struct Server;

impl LanguageServer for Server {
    fn name(&self) -> &'static str {
        "typescript"
    }

    fn language(&self, file: &Path) -> Option<&'static str> {
        Some(match file.extension()?.to_str()? {
            "ts" | "mts" | "cts" => "typescript",
            "tsx" => "typescriptreact",
            "js" | "mjs" | "cjs" => "javascript",
            "jsx" => "javascriptreact",
            _ => return None,
        })
    }

    fn watches(&self, file: &Path) -> bool {
        self.language(file).is_some()
            || file.file_name().and_then(|n| n.to_str()).is_some_and(|n| n == "package.json" || n == "jsconfig.json" || (n.starts_with("tsconfig") && n.ends_with(".json")))
    }

    /// The project's own, then Ina's, then one on PATH.
    fn find(&self, p: &Project) -> Result<Launch, String> {
        let mut note = String::new();
        if p.trusted {
            for dir in p.folders() {
                let modules = dir.join("node_modules");
                // The first copy above the file is the one the project's build uses there.
                if let Some(v) = version(&modules.join("typescript/package.json")) {
                    let bin = modules.join(".bin/tsc");
                    if major(&v) >= 7 && bin.is_file() {
                        return Ok(launch(bin, &v));
                    }
                    if (1..7).contains(&major(&v)) {
                        let server = modules.join("typescript/lib/tsserver.js");
                        if !server.is_file() {
                            return Err(format!("TypeScript {v} is missing tsserver.js. Check project dependencies"));
                        }
                        return adapter(p, &server, &v);
                    }
                    note = format!(" (project uses {v})");
                    break;
                }
            }
        }
        if native_installed(&p.home) {
            return Ok(launch(binary(&p.home), &format!("{VERSION}{note}")));
        }
        if let Some(bin) = tools::which("tsc")
            && let Some(v) = bin.canonicalize().ok().and_then(|b| b.ancestors().find_map(|a| (a.file_name()? == "typescript").then(|| version(&a.join("package.json")))?))
            && major(&v) >= 7
        {
            return Ok(launch(bin, &format!("{v}{note}")));
        }
        Err(format!("no TypeScript server{note}: install it in Settings → Plugins"))
    }
}

fn adapter_script(home: &Path) -> PathBuf {
    home.join("adapter/package/lib/cli.mjs")
}

fn adapter(p: &Project, server: &Path, version: &str) -> Result<Launch, String> {
    let local = p.folders().map(|d| d.join("node_modules/.bin/typescript-language-server")).find(|b| b.is_file());
    let script = adapter_script(&p.home);
    let (program, mut args) = if let Some(bin) = local {
        (bin, vec![])
    } else if script.is_file() {
        let node = tools::which("node").ok_or("TypeScript support needs Node.js 20+ on PATH")?;
        (node, vec![script.to_string_lossy().into_owned()])
    } else if let Some(bin) = tools::which("typescript-language-server") {
        (bin, vec![])
    } else {
        return Err(format!("TypeScript {version} needs typescript-language-server. Install in Settings → Plugins"));
    };
    args.push("--stdio".into());
    Ok(Launch {
        program, args, label: format!("typescript {version}"),
        initialization_options: Some(serde_json::json!({"tsserver": {"path": server}, "disableAutomaticTypingAcquisition": true})),
    })
}

fn launch(program: PathBuf, version: &str) -> Launch {
    Launch { initialization_options: None, program, args: vec!["--lsp".into(), "--stdio".into()], label: format!("typescript {version}") }
}

fn version(package: &Path) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(package).ok()?).ok()?;
    v["version"].as_str().map(str::to_owned)
}

fn major(version: &str) -> u32 {
    version.split('.').next().and_then(|m| m.parse().ok()).unwrap_or(0)
}

fn binary(home: &Path) -> PathBuf {
    home.join("package/lib/tsc")
}

fn native_installed(home: &Path) -> bool {
    binary(home).is_file() && version(&home.join("package/package.json")).as_deref() == Some(VERSION)
}

struct Own;

impl Tool for Own {
    fn server(&self) -> Option<&dyn LanguageServer> {
        Some(&Server)
    }

    fn describe(&self) -> String {
        format!("typescript-language-server for older projects (requires Node.js 20+) and TypeScript {VERSION} for projects without TypeScript (30 MB total), from\n  {ADAPTER_URL}\n  {URL}")
    }

    fn installed(&self, home: &Path) -> bool {
        native_installed(home) && adapter_script(home).is_file() && version(&home.join("adapter/package/package.json")).as_deref() == Some("5.3.0")
    }

    fn install(&self, home: &Path) -> Result<(), String> {
        let install_adapter = |dir: &Path| tools::fetch_tar(ADAPTER_URL, ADAPTER_SHA512, 8 << 20, dir);
        if native_installed(home) {
            return tools::replace(&home.join("adapter"), install_adapter);
        }
        tools::replace(home, |dir| {
            tools::fetch_tar(URL, SHA512, 64 << 20, dir)?;
            let adapter = dir.join("adapter");
            std::fs::create_dir(&adapter).map_err(|e| e.to_string())?;
            install_adapter(&adapter)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_copy_selects_the_protocol_and_untrusted_projects_use_neither() {
        let d = std::env::temp_dir().join(format!("ina-ts-{}", std::process::id()));
        tools::remove(&d).unwrap();
        let (root, home) = (d.join("repo"), d.join("home"));
        let put = |at: PathBuf, v: &str| {
            std::fs::create_dir_all(at.join("node_modules/.bin")).unwrap();
            std::fs::create_dir_all(at.join("node_modules/typescript")).unwrap();
            std::fs::write(at.join("node_modules/.bin/tsc"), "").unwrap();
            std::fs::write(at.join("node_modules/typescript/package.json"), format!(r#"{{"version":"{v}"}}"#)).unwrap();
        };
        put(root.clone(), "7.0.2");
        put(root.join("apps/web"), "7.1.0");
        put(root.join("apps/old"), "5.9.3");
        // Above the worktree, so never used.
        put(d.clone(), "7.9.9");
        let at = |f: &str, trusted| Project { root: root.clone(), file: root.join(f), trusted, home: home.clone() };
        assert_eq!(Server.find(&at("apps/web/src/a.ts", true)).unwrap().label, "typescript 7.1.0");
        assert_eq!(Server.find(&at("lib/a.ts", true)).unwrap().program, root.join("node_modules/.bin/tsc"));
        // A hoisted adapter must use the nested project's compiler, even with Ina's fallback installed.
        let adapter = root.join("node_modules/.bin/typescript-language-server");
        std::fs::write(&adapter, "").unwrap();
        std::fs::create_dir_all(home.join("package/lib")).unwrap();
        std::fs::write(home.join("package/lib/tsc"), "").unwrap();
        std::fs::write(home.join("package/package.json"), format!(r#"{{"version":"{VERSION}"}}"#)).unwrap();
        assert!(Server.find(&at("apps/old/a.ts", true)).unwrap_err().contains("tsserver.js"));
        for v in ["5.9.3", "6.0.3"] {
            put(root.join("apps/old"), v);
            let server = root.join("apps/old/node_modules/typescript/lib/tsserver.js");
            std::fs::create_dir_all(server.parent().unwrap()).unwrap();
            std::fs::write(&server, "").unwrap();
            let l = Server.find(&at("apps/old/a.ts", true)).unwrap();
            assert_eq!(l.program, adapter);
            assert_eq!(l.args, ["--stdio"]);
            assert_eq!(l.label, format!("typescript {v}"));
            assert_eq!(l.initialization_options.unwrap()["tsserver"]["path"], serde_json::json!(server));
            assert_eq!(Server.find(&at("apps/old/a.ts", false)).unwrap().program, binary(&home));
        }
        assert_eq!(Server.find(&at("lib/a.ts", false)).unwrap().program, binary(&home), "an untrusted project's isn't run");
        tools::remove(&d).unwrap();
    }
}
