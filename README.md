# indesignmcp

Connect an **InDesign-style page-layout MCP server** to your AI agent (OpenCode,
Claude Code, Antigravity, or any Model Context Protocol client) and let the agent
build real documents — frames, typography, images, swatches, multi-column layouts —
then render and export them (PDF, PNG, IDML/InDesign interchange, EPUB, PPTX, HTML).

The server itself is the **headless MCP that ships with
[DesignCraft](https://github.com/storytold/designcraft)** (an open-source,
Rust-native desktop-publishing app). This repo is the ready-to-use *setup*: config
snippets, an installer script, and the workflow reference.

> Not affiliated with Adobe. "InDesign" is a trademark of Adobe Inc. The `.indd`
> format is Adobe-proprietary; documents here save as `.designcraft` (native) or
> `.idml` (the official interchange format that InDesign opens directly).

## 🚀 Quick install (everything is included)

The **full headless engine source is bundled** in [`designcraft/`](designcraft/) —
one script builds it and registers the MCP server for you:

```powershell
# Windows (PowerShell)
git clone https://github.com/PCJIRON/indesignmcp
cd indesignmcp
.\install.ps1
```

```bash
# macOS / Linux
git clone https://github.com/PCJIRON/indesignmcp
cd indesignmcp
./install.sh
```

What it does:

1. checks for the Rust toolchain ([rustup.rs](https://rustup.rs) if missing)
2. `cargo build --release -p designcraft-cli` → the headless engine binary
   (first build takes 10–30 min; later builds are incremental)
3. registers the MCP server in your OpenCode config automatically
   (or prints the exact snippet for Claude Code / other clients)

Options: `.\install.ps1 -SkipBuild` (reuse a build), `-SkipConfig` (build only),
`-Root <dir>` (sandbox folder the agent may read/write).

## What you get

One MCP server exposing ~21 high-level tools plus every engine command:

| Area | Tools |
| --- | --- |
| Documents | `new_document`, `open_document`, `save_document`, `inspect_document` |
| Layout | `create_frame`, `update_frame`, `place_image`, `manage_pages` |
| Typography | `style_text`, `set_story_text`, `get_story`, `manage_styles`, `list_fonts` |
| Color | `manage_swatches` |
| Output | `render_page`, `export_document`, `export_png` |
| Power tools | `list_commands`, `execute`, `batch` (300+ engine commands), `find_replace` |

Typical agent workflow:

```
new_document → create_frame / place_image → style_text / manage_styles /
manage_swatches → render_page (visual check) → save_document / export_document
```

Every underlying engine option stays reachable through `list_commands` →
`execute` / `batch`, so the agent is never limited to the happy path.

## Requirements

- **Rust toolchain** ([rustup.rs](https://rustup.rs)) — to build the bundled engine
  (skip with `-SkipBuild` if you already have a `designcraft-cli` binary)
- An MCP client: [OpenCode](https://opencode.ai), Claude Code, …
- The engine itself is **bundled** in this repo at [`designcraft/`](designcraft/)
  (upstream: [storytold/designcraft](https://github.com/storytold/designcraft))

## Install

### OpenCode

Copy the server entry from [`opencode.json`](opencode.json) into the `mcp.servers`
object of your OpenCode config (`~/.config/opencode/opencode.json` on Linux/macOS,
`%USERPROFILE%\.config\opencode\opencode.json` on Windows), adjust the paths, and
restart OpenCode — or run the helper:

```powershell
.\scripts\install-opencode.ps1 -CliPath "C:\path\to\designcraft-cli.exe"
```

### Claude Code

Merge [`claude.mcp.json`](claude.mcp.json) into your project's `.mcp.json`
(or `claude mcp add` with the same command/args).

### The command

```
designcraft-cli mcp --automation-read-root <DIR> --automation-write-root <DIR>
```

- Both roots are **required** — the server refuses to start without them. They
  sandbox file access: the agent can only read/write inside the given folders.
- `--sample` starts the session from the built-in sample magazine document.
- Nothing but JSON-RPC goes to stdout (safe for stdio MCP).

## Security notes

- Treat the write root as the **only** folder the agent may modify.
- The server runs an in-process headless engine: no GUI, no network, no shell.
- Documents are plain files (`.designcraft` is JSON, `.idml` is a zip package) —
  review them like any other artifact.

## Example

Everything in this session's demo — a full newspaper front page
(`NEWS-MAN.designcraft` / `.idml` / `.png`) — was driven entirely through this
MCP server: masthead, barcode (inline SVG), teaser boxes, red pull-quote,
three-column justified body with text wrap, and the bottom sections, each placed
and styled tool-call by tool-call, with `render_page` used for visual checks.

## Repository layout

```
indesignmcp/
├── README.md              ← you are here
├── install.ps1            ← one-command setup (Windows): build + MCP config
├── install.sh             ← one-command setup (macOS/Linux): build + config help
├── opencode.json          ← OpenCode MCP server entry (copy into your config)
├── claude.mcp.json        ← Claude Code MCP server entry (copy into .mcp.json)
├── scripts/
│   └── install-opencode.ps1   ← merges the entry into your OpenCode config
├── designcraft/           ← full headless engine source (builds designcraft-cli)
│   ├── LICENSE-MIT        ← engine: dual MIT / Apache-2.0
│   ├── LICENSE-APACHE
│   └── …crates, assets, docs
└── LICENSE                ← this repo's setup files: MIT
```

## License

- **This repo's setup files** (README, configs, scripts): MIT — see [LICENSE](LICENSE).
- **Bundled engine source** (`designcraft/`): dual **MIT / Apache-2.0**,
  © the DesignCraft contributors (storytold/designcraft) — see
  `designcraft/LICENSE-MIT` and `designcraft/LICENSE-APACHE`. Redistributed
  unmodified; keep both licence files when you redistribute.
