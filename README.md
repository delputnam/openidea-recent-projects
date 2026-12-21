# Recent Projects for OpenIDEA

A tool window for [OpenIDEA](https://github.com/l0ng-ai/openidea) that keeps your
recent projects in the sidebar, styled like the IDE's own Recent Projects popup.

- Lists recent projects, most recently opened first, with branch and path.
- Search box; arrow keys and Enter work.
- Double-click opens a project. The options button (⋮) beside the search box
  chooses whether that uses a new window or the current one.
- Each row has a ⋮ menu: **Open**, **Open in New Window**, **Copy Path**,
  **Remove from List**.
- **Remove from List** hides a project in this tool window only: OpenIDEA's own
  Recent Projects popup still lists it. Opening the project again shows it
  again, and **Show Removed Projects** in the options menu brings them all back.
- Refreshes on its own when the recent-projects list changes.

macOS only for now: it reads
`~/Library/Application Support/ai.l0ng.openidea/recent.json`.

## Install

1. Download the `.oiplugin` file from the latest
   [release](https://github.com/delputnam/openidea-recent-projects/releases).
2. In OpenIDEA: **Settings › Plugins › Install Plugin from Disk…** and pick the file.
3. Approve the permissions. The package is unsigned, so OpenIDEA shows a warning.
4. Open **Recent Projects** from the left tool window stripe, or run
   **Recent Projects: Show** from Find Action.

Tool window layout is stored per project in OpenIDEA. To have the window open in
every project, arrange it once and use
**Window › Tool Window Layouts › Save Current Layout as…**.

## Permissions

| Capability | Why |
| --- | --- |
| `fs.read` on `recent.json` | The plugin API has no call for recent projects, so the plugin reads the IDE's own file. |
| `events` | Watches that file so the list refreshes. |
| `clipboard` | Copy Path. |
| `storage` | Remembers the double-click window choice and removed projects. |

## Caveats

- `recent.json` is undocumented; an OpenIDEA update could change its format.
- The project that is currently open is listed too.
- Tile colours are picked by the plugin and won't match the IDE's.

## Develop

Needs Rust with the `wasm32-wasip2` target and the `openidea-plugin` tool:

```sh
cargo install --locked --git https://github.com/l0ng-ai/openidea ide-host --bin openidea-plugin
```

```sh
cargo test               # logic, against the SDK's mock host
openidea-plugin build    # → dist/plugin.wasm, validated like an install
openidea-plugin link     # load this folder in the IDE (Settings › Plugins)
openidea-plugin pack     # → <id>-<version>.oiplugin
```

Built against OpenIDEA 0.1.62.

## License

MIT. See [LICENSE](LICENSE).
