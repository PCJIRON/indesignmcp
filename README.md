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

- `designcraft-cli` — build it from the upstream repo:

  ```powershell
  git clone https://github.com/storytold/designcraft
  cd designcraft
  cargo build --release -p designcraft-cli
  ```

  (or use a nightly/release binary from the upstream project)

- An MCP client: [OpenCode](https://opencode.ai), Claude Code, …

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
├── opencode.json          ← OpenCode MCP server entry (copy into your config)
├── claude.mcp.json        ← Claude Code MCP server entry (copy into .mcp.json)
├── scripts/
│   └── install-opencode.ps1   ← merges the entry into your OpenCode config
└── LICENSE                ← MIT
```

## License

MIT — see [LICENSE](LICENSE). The MCP server itself comes from DesignCraft;
check its own licence before redistributing binaries.
