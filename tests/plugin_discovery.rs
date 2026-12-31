//! Run the CLI with isolated settings, tool directories and PATH.
use std::fs;
use std::process::Command;

#[test]
fn enable_offers_only_missing_servers() {
    let temp = std::env::temp_dir().join(format!("ina-discovery-{}", std::process::id()));
    let bin = temp.join("bin");
    let repo = temp.join("repo");
    let cfg = temp.join("config");
    for d in [&bin, &repo, &cfg] {
        fs::create_dir_all(d).unwrap();
    }
    let offers = |plugin: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_ina"))
            .args(["plugin", "enable", plugin]).current_dir(&repo)
            .env("INA_CONFIG_DIR", &cfg).env("INA_DATA_DIR", temp.join("data"))
            .env("HOME", &temp).env("GOBIN", &bin).env("PATH", &bin)
            .output().unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(out.status.success(), "{text}");
        text.contains("Install?")
    };
    fs::copy("/usr/bin/false", bin.join("go")).unwrap();
    assert!(offers("go"));
    fs::copy("/usr/bin/false", bin.join("gopls")).unwrap();
    assert!(!offers("go"));
    fs::remove_file(bin.join("gopls")).unwrap();
    fs::write(cfg.join("config.json5"), "{plugins: {go_command: ['custom']}}").unwrap();
    assert!(!offers("go"));

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        let modules = repo.join("node_modules");
        fs::create_dir_all(modules.join("typescript/lib")).unwrap();
        fs::create_dir_all(modules.join(".bin")).unwrap();
        let pkg = modules.join("typescript/package.json");
        fs::write(&pkg, r#"{"version":"7.0.2"}"#).unwrap();
        fs::copy("/usr/bin/false", modules.join(".bin/tsc")).unwrap();
        assert!(!offers("typescript"));
        fs::write(&pkg, r#"{"version":"5.9.3"}"#).unwrap();
        fs::write(modules.join("typescript/lib/tsserver.js"), "").unwrap();
        assert!(offers("typescript"));
        fs::copy("/usr/bin/false", modules.join(".bin/typescript-language-server")).unwrap();
        assert!(!offers("typescript"));
        fs::write(cfg.join("config.json5"), "{plugins: {project_programs: false}}").unwrap();
        assert!(offers("typescript"));
    }
    fs::remove_dir_all(temp).unwrap();
}
