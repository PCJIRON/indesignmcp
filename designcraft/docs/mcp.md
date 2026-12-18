# DesignCraft Headless MCP Server

`designcraft-cli mcp` is a standalone, zero-GUI [Model Context Protocol](https://modelcontextprotocol.io) (MCP) server over stdio (newline-delimited JSON-RPC 2.0). It is designed for agentic AI tools—**Antigravity**, **Claude Code**, and **OpenCode**—to create, edit, style, visually inspect, and export print-grade documents directly from natural-language instructions.

## Build & Install

With Rust and Cargo installed, build and install `designcraft-cli` from the repository root:

```sh
cargo install --path apps/designcraft-cli --locked
```

This installs `designcraft-cli` into `~/.cargo/bin` (Windows: `%USERPROFILE%\.cargo\bin`).

## Configure in Your Agentic AI Client

### Antigravity

Add `designcraft` to your Antigravity MCP configuration (`mcp_config.json`):

```json
{
  "mcpServers": {
    "designcraft": {
      "command": "designcraft-cli",
      "args": ["mcp"]
    }
  }
}
```

### Claude Code

```sh
claude mcp add designcraft -- designcraft-cli mcp
```

### OpenCode

Add `designcraft` to `opencode.json`:

```json
{
  "mcp": {
    "designcraft": {
      "type": "local",
      "command": ["designcraft-cli", "mcp"],
      "enabled": true
    }
  }
}
```

> [!TIP]
> If `designcraft-cli` is not on your `PATH`, replace `"designcraft-cli"` with the full path to the binary (e.g. `C:\Users\<you>\.cargo\bin\designcraft-cli.exe`).
> To optionally confine file reads and writes to specific folders, pass `--automation-read-root <DIR>` and `--automation-write-root <DIR>`.

## AI-Native MCP Tools

- **Document Lifecycle:** `new_document`, `open_document` (`.designcraft`, `.idml`, `.indd`), `save_document` (editable `.designcraft`), `inspect_document`
- **Typography & Color:** `list_fonts`, `style_text` (apply `fontFamily`, `fontStyle`, `size`, `color`, `leading`, `tracking`, `align`, `spaceBefore`/`spaceAfter`, `paragraphStyle`/`characterStyle` directly to a frame, story, byte range, or matching substring), `manage_swatches`, `manage_styles`
- **Layout & Content:** `create_frame`, `update_frame`, `manage_pages`, `find_replace`, `get_story`, `set_story_text`, `place_image`
- **Visual Verification & Export:** `render_page` (returns a PNG preview), `export_png`, `export_document` (`pdf` with PDF/X-4 / PDF/X-1a / PDF/A-2b, `png`, `jpeg`, `pptx`, `epub`, `idml`, `html`, `package`)
- **Full Engine Access:** `list_commands`, `execute`, `batch` (preserves every underlying DesignCraft engine command and option)
