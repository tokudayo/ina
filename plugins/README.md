# Language plugins

Open a Go, TypeScript or JavaScript file and click **Set up…** in the status bar, or open **Settings → Plugins**. Turn on the plugin and choose **Install** if you need Ina’s tools. The setup link stays hidden once you’ve explicitly turned the plugin off. Use **F12** for a definition and **⇧F12** for references.

Go uses `gopls`. TypeScript selects a server when the first matching file opens in a worktree. It looks for the nearest installed `typescript` package up to the worktree root.

- **TypeScript 5 and 6** use the project’s `tsserver.js` through `typescript-language-server`. Ina looks for the adapter in the project, then its own installation, then on PATH. Ina’s adapter requires Node.js 20 or newer on PATH.
- **TypeScript 7+** uses the project’s native `tsc --lsp`.
- **No project TypeScript** uses Ina’s native server, then a compatible `tsc` on PATH.

Settings and `ina plugin enable` only offer a managed server when discovery fails and no custom command is configured. Settings checks the active worktree. The CLI starts in the current directory and looks up to the Git worktree root. Discovery does not launch the server.

On Apple silicon Macs, the TypeScript installation includes both the adapter and the native fallback. Ina verifies the downloads and stores them in its own data directory. Project dependencies stay unchanged.

In `~/.config/ina/config.json5`, set `plugins.project_programs` to `false` to skip project programs. An explicit command such as `plugins: { typescript: true, typescript_command: ["my-server", "--stdio"] }` takes precedence over discovery.

## Adding a plugin

1. Add a crate under this directory that depends on `ina-plugin` and implements its `Plugin` trait. The [Go plugin](go/src/lib.rs) is a working example.
2. Add the crate to the root Cargo dependencies and register it in `built_in` in [src/plugins.rs](../src/plugins.rs).
3. Keep tool discovery and installation in the plugin. Registration and language matching run on the UI thread. Do filesystem and process work in server discovery, respect `Project::trusted`, and use `tools::replace` when installing a verified download.
