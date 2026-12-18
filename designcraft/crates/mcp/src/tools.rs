//! MCP tool definitions (names, descriptions, JSON Schemas) and their implementations on top of a
//! headless [`Backend`].

use serde_json::{Map, Value, json};

use crate::backend::Backend;

/// The result of `tools/call`: MCP content blocks plus the `isError` flag.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolResult {
    pub content: Vec<Value>,
    pub is_error: bool,
}

impl ToolResult {
    pub fn text(t: impl Into<String>) -> Self {
        Self { content: vec![json!({"type": "text", "text": t.into()})], is_error: false }
    }
    pub fn json(v: &Value) -> Self {
        Self::text(serde_json::to_string_pretty(v).unwrap_or_default())
    }
    pub fn error(t: impl Into<String>) -> Self {
        Self { content: vec![json!({"type": "text", "text": t.into()})], is_error: true }
    }
    /// A PNG image block followed by a JSON text block with details.
    pub fn image(png_base64: String, info: &Value) -> Self {
        Self {
            content: vec![
                json!({"type": "image", "data": png_base64, "mimeType": "image/png"}),
                json!({"type": "text", "text": info.to_string()}),
            ],
            is_error: false,
        }
    }
    pub fn to_value(&self) -> Value {
        json!({"content": self.content, "isError": self.is_error})
    }
}

// ---------- schemas ----------

fn num(desc: &str) -> Value {
    json!({"type": "number", "description": desc})
}
fn int(desc: &str) -> Value {
    json!({"type": "integer", "minimum": 0, "description": desc})
}
fn string(desc: &str) -> Value {
    json!({"type": "string", "description": desc})
}
fn boolean(desc: &str) -> Value {
    json!({"type": "boolean", "description": desc})
}
fn params_schema() -> Value {
    json!({"type": "object", "description": "Command parameters (see the `params` field of list_commands)"})
}

/// An object schema. It is closed (`additionalProperties: false`): the server refuses keys it
/// doesn't list, at any depth (see `server::check_arguments`).
fn obj(props: Value, required: &[&str]) -> Value {
    let mut o = json!({"type": "object", "properties": props, "additionalProperties": false});
    if !required.is_empty() {
        o["required"] = json!(required);
    }
    o
}

/// Tools that change state without destroying any.
const NON_DESTRUCTIVE: &[&str] = &["new_document", "open_document", "create_frame", "manage_pages"];
/// Tools that change state, but calling them again with the same arguments changes nothing more.
const IDEMPOTENT: &[&str] = &[
    "set_story_text",
    "save_document",
    "export_png",
    "export_document",
    "render_page",
    "style_text",
    "update_frame",
];

fn tool(name: &str, title: &str, desc: &str, schema: Value, read_only: bool) -> Value {
    let destructive = !read_only && !NON_DESTRUCTIVE.contains(&name);
    let idempotent = read_only || IDEMPOTENT.contains(&name);
    json!({
        "name": name,
        "title": title,
        "description": desc,
        "inputSchema": schema,
        "annotations": {
            "title": title,
            "readOnlyHint": read_only,
            "destructiveHint": destructive,
            "idempotentHint": idempotent,
            "openWorldHint": false,
        },
    })
}

/// All tools, in `tools/list` order.
pub fn tool_definitions() -> Vec<Value> {
    let empty = || obj(json!({}), &[]);
    vec![
        // ----- document lifecycle -----
        tool(
            "new_document",
            "New document",
            "Create a new editable DesignCraft document and make it active. All size parameters (width, height, gutter, margins, bleed, slug) \
             are in points (72 pt = 1 in, 72/25.4 pt = 1 mm); `units` sets the document's ruler units only. sample:true opens the multi-page magazine sample.",
            obj(
                json!({
                    "preset": string("Page size preset, e.g. \"Letter\", \"A4\", \"Tabloid\""),
                    "width": num("Page width (pt)"),
                    "height": num("Page height (pt)"),
                    "pages": {"type": "integer", "minimum": 1, "description": "Number of pages"},
                    "facingPages": boolean("Facing pages (spreads)"),
                    "binding": {"type": "string", "enum": ["leftToRight", "rightToLeft"], "description": "Binding direction"},
                    "columns": {"type": "integer", "minimum": 1, "description": "Column count"},
                    "gutter": num("Column gutter (pt)"),
                    "margins": {"description": "Uniform margin (pt) or {top, bottom, inside, outside}", "anyOf": [{"type": "number"}, {"type": "object"}]},
                    "bleed": {"description": "Bleed on all sides (pt) or [top, bottom, inside, outside]", "anyOf": [{"type": "number"}, {"type": "array", "items": {"type": "number"}}]},
                    "title": string("Document title"),
                    "intent": {"type": "string", "enum": ["print", "web", "mobile"], "description": "Document intent"},
                    "units": {"type": "string", "enum": designcraft_geom::Unit::ALL, "description": "Document ruler units only"},
                    "startPage": {"type": "integer", "minimum": 1, "description": "Number of the first page"},
                    "slug": {"description": "Slug on all sides (pt) or [top, bottom, inside, outside]", "anyOf": [{"type": "number"}, {"type": "array", "items": {"type": "number"}}]},
                    "primaryTextFrame": boolean("Put a primary text frame on the parent page"),
                    "sample": boolean("Open the sample magazine instead"),
                }),
                &[],
            ),
            false,
        ),
        tool(
            "open_document",
            "Open document",
            "Open an existing .designcraft, .idml, or .indd layout file (or .dcraftbook) as the active editable document.",
            obj(json!({"path": string("File path")}), &["path"]),
            false,
        ),
        tool(
            "save_document",
            "Save document",
            "Save the active document in the editable native .designcraft format.",
            obj(json!({"path": string("Destination path (default: the document's current path)")}), &[]),
            false,
        ),
        tool(
            "inspect_document",
            "Inspect document",
            "Summary of the active document: settings, pages (index, name, bounds, margins, columns), spreads with items (id, kind, \
             bounds, fill, stroke, story), stories (id, frames, length in UTF-8 bytes, overset, preview), layers, \
             paragraph/character styles, swatches, and selection.",
            empty(),
            true,
        ),
        // ----- AI-native typography, styling & layout -----
        tool(
            "list_fonts",
            "List fonts",
            "List fonts used in the active document (with family, style, character count, and missing/resolved status). \
             Use `execute` with `font.replace` to swap fonts document-wide.",
            empty(),
            true,
        ),
        tool(
            "style_text",
            "Style text",
            "Directly apply typography, color, and paragraph formatting to a text frame, story, byte range, or matching substring — \
             no mouse clicks or selection juggling needed. Supports fontFamily, fontStyle (e.g. \"Bold\", \"Italic\"), size (pt), \
             color (hex \"#rrggbb\", swatch name, or {c,m,y,k}/{r,g,b}), leading (pt or \"auto\"), tracking, underline, capitalization, \
             align (left|center|right|justified|leftJustified|...), spaceBefore/spaceAfter (pt), indents, hyphenate, and named \
             paragraphStyle/characterStyle.",
            obj(
                json!({
                    "frame": int("Text frame id to style"),
                    "story": int("Story id to style"),
                    "start": int("Start UTF-8 byte offset (default 0)"),
                    "end": int("End UTF-8 byte offset (default end of story)"),
                    "match": string("Optional exact substring to locate and style in the story"),
                    "fontFamily": string("Font family name (e.g. \"Georgia\", \"Inter\")"),
                    "fontStyle": string("Font style/weight (e.g. \"Regular\", \"Bold\", \"Italic\")"),
                    "size": num("Font size in points"),
                    "color": {"description": "Text fill color: hex string (\"#1a365d\"), swatch name, or color object", "anyOf": [{"type": "string"}, {"type": "object"}]},
                    "leading": {"description": "Line spacing in points, or \"auto\"", "anyOf": [{"type": "number"}, {"type": "string"}]},
                    "tracking": num("Letter tracking (1/1000 em)"),
                    "baselineShift": num("Baseline shift in points"),
                    "underline": boolean("Underline text"),
                    "capitalization": {"type": "string", "enum": ["normal", "allCaps", "smallCaps"]},
                    "align": {"type": "string", "enum": ["left", "center", "right", "justified", "leftJustified", "centerJustified", "rightJustified", "fullyJustified"]},
                    "spaceBefore": num("Paragraph space before (pt)"),
                    "spaceAfter": num("Paragraph space after (pt)"),
                    "firstLineIndent": num("First-line indent (pt)"),
                    "leftIndent": num("Left indent (pt)"),
                    "rightIndent": num("Right indent (pt)"),
                    "hyphenate": boolean("Enable hyphenation"),
                    "paragraphStyle": string("Apply a named paragraph style"),
                    "characterStyle": string("Apply a named character style"),
                }),
                &[],
            ),
            false,
        ),
        tool(
            "manage_swatches",
            "Manage swatches",
            "Create, update, or delete named color swatches (hex, RGB, CMYK, or spot) in the active document.",
            obj(
                json!({
                    "action": {"type": "string", "enum": ["create", "edit", "delete"]},
                    "name": string("Swatch name"),
                    "to": string("New name when editing"),
                    "color": {"description": "Hex string (\"#1a365d\"), {r,g,b}, or {c,m,y,k}", "anyOf": [{"type": "string"}, {"type": "object"}]},
                    "spot": boolean("Mark as spot color"),
                }),
                &["action", "name"],
            ),
            false,
        ),
        tool(
            "manage_styles",
            "Manage styles",
            "Create, edit, apply, or delete paragraph and character styles in the active document.",
            obj(
                json!({
                    "kind": {"type": "string", "enum": ["paragraph", "character"]},
                    "action": {"type": "string", "enum": ["create", "edit", "apply", "delete"]},
                    "name": string("Style name"),
                    "rename": string("New style name when editing"),
                    "basedOn": string("Parent style name"),
                    "chars": {"type": "object", "description": "Character attributes (fontFamily, fontStyle, size, fill, tracking, ...)"},
                    "para": {"type": "object", "description": "Paragraph attributes (align, spaceBefore, spaceAfter, hyphenate, ...)"},
                    "frame": int("Optional text frame id when applying"),
                    "story": int("Optional story id when applying"),
                }),
                &["kind", "action", "name"],
            ),
            false,
        ),
        tool(
            "create_frame",
            "Create frame",
            "Create a text, graphic, or shape frame on a spread/page with optional text, columns, fill, stroke, corner radius, and threading.",
            obj(
                json!({
                    "rect": {"type": "array", "items": {"type": "number"}, "minItems": 4, "maxItems": 4, "description": "[x0, y0, x1, y1] in spread points"},
                    "spread": int("Spread index (default 0)"),
                    "content": {"type": "string", "enum": ["text", "graphic", "unassigned"], "description": "Frame content type (default \"text\")"},
                    "text": string("Initial text for a text frame"),
                    "columns": {"type": "integer", "minimum": 1, "description": "Number of text columns"},
                    "gutter": num("Column gutter in points"),
                    "fill": string("Fill swatch name or hex color"),
                    "stroke": string("Stroke swatch name or hex color"),
                    "strokeWeight": num("Stroke weight in points"),
                    "cornerRadius": num("Corner radius in points"),
                    "threadFrom": int("Optional existing text frame id to thread from"),
                }),
                &["rect"],
            ),
            false,
        ),
        tool(
            "update_frame",
            "Update frame",
            "Update an existing frame's fill, stroke, strokeWeight, textWrap, or bounds/position.",
            obj(
                json!({
                    "id": int("Frame/item id"),
                    "fill": string("Fill swatch name or hex color"),
                    "stroke": string("Stroke swatch name or hex color"),
                    "strokeWeight": num("Stroke weight in points"),
                    "rect": {"type": "array", "items": {"type": "number"}, "minItems": 4, "maxItems": 4, "description": "New [x0, y0, x1, y1] bounds in spread points"},
                    "textWrap": {"type": "string", "enum": ["none", "boundingBox", "contour", "jumpObject", "nextColumn"], "description": "Text wrap mode"},
                    "wrapOffset": num("Text wrap offset in points"),
                }),
                &["id"],
            ),
            false,
        ),
        tool(
            "manage_pages",
            "Manage pages",
            "Insert, delete, or configure pages (margins, columns, gutter) in the active document.",
            obj(
                json!({
                    "action": {"type": "string", "enum": ["insert", "delete", "margins"]},
                    "count": {"type": "integer", "minimum": 1, "description": "Number of pages to insert"},
                    "at": int("Page index (0-based) for insert or delete"),
                    "page": int("Page index (0-based) for margins"),
                    "margins": {"description": "Uniform margin (pt) or {top, bottom, inside, outside}", "anyOf": [{"type": "number"}, {"type": "object"}]},
                    "columns": {"type": "integer", "minimum": 1, "description": "Column count"},
                    "gutter": num("Column gutter (pt)"),
                }),
                &["action"],
            ),
            false,
        ),
        tool(
            "find_replace",
            "Find and replace",
            "Find and replace text across the active document or a specific story.",
            obj(
                json!({
                    "find": string("Text or pattern to search for"),
                    "replace": string("Replacement text"),
                    "story": int("Optional story id to restrict search"),
                    "caseSensitive": boolean("Case-sensitive match"),
                    "wholeWord": boolean("Whole-word match"),
                    "grep": boolean("Treat `find` as a GREP regular expression"),
                }),
                &["find", "replace"],
            ),
            false,
        ),
        // ----- stories & media -----
        tool(
            "get_story",
            "Get story",
            "Full text of a story plus its length, frames, paragraph count, line count and overset position (UTF-8 byte offsets). \
             Identify it by `story` id or by a text `frame` id (default: the selection).",
            obj(json!({"story": int("Story id"), "frame": int("Text frame id")}), &[]),
            true,
        ),
        tool(
            "set_story_text",
            "Set story text",
            "Replace the whole text of a story (keeps the first paragraph's and character's formatting). Use \\n for paragraph breaks. \
             Identify the story by `story` id or by a text `frame` id.",
            obj(json!({"story": int("Story id"), "frame": int("Text frame id"), "text": string("New text")}), &["text"]),
            false,
        ),
        tool(
            "place_image",
            "Place image",
            "Place an image (PNG, JPEG, WebP, GIF, TIFF, PDF, AI with PDF compatibility, EPS) from a file `path` or `base64` data. \
             Goes into `frame` (or a new frame at x, y with optional width).",
            obj(
                json!({
                    "path": string("Image file path"),
                    "base64": string("Image bytes, base64 (alternative to path)"),
                    "name": string("Name for base64 images"),
                    "frame": int("Frame id to place into"),
                    "spread": int("Spread index for a new frame (default 0)"),
                    "x": num("Left of the new frame (spread pt)"),
                    "y": num("Top of the new frame (spread pt)"),
                    "width": num("Width of the new frame (pt); height follows aspect ratio"),
                }),
                &[],
            ),
            false,
        ),
        // ----- visual verification & multi-format export -----
        tool(
            "render_page",
            "Render page",
            "Render one page of the active document and return it as a PNG image so you can visually inspect the layout. \
             Optionally also write it to `path`.",
            obj(
                json!({
                    "page": {"type": "integer", "minimum": 0, "description": "Page index, 0-based (default 0)"},
                    "scale": num("Pixels per point (default 1 = 72 ppi)"),
                    "bleed": boolean("Include the bleed area"),
                    "path": string("Also write the PNG here"),
                }),
                &[],
            ),
            false,
        ),
        tool(
            "export_png",
            "Export PNG",
            "Export one page as a PNG (or JPEG if the path ends in .jpg) file. Returns the path and pixel size.",
            obj(
                json!({
                    "path": string("Destination file"),
                    "page": {"type": "integer", "minimum": 0, "description": "Page index, 0-based (default 0)"},
                    "scale": num("Pixels per point (default 2)"),
                }),
                &["path"],
            ),
            false,
        ),
        tool(
            "export_document",
            "Export document",
            "Export the active document directly to PDF (including PDF/X-4, PDF/X-1a, PDF/A-2b), PNG, JPEG, editable PowerPoint (.pptx), \
             EPUB, IDML, HTML, or a collected Package folder.",
            obj(
                json!({
                    "format": {"type": "string", "enum": ["pdf", "png", "jpeg", "pptx", "epub", "idml", "html", "package"]},
                    "path": string("Destination file path (or folder path for package)"),
                    "pages": {"description": "1-based page range, e.g. \"1-3,5\" or [1,3]", "anyOf": [{"type": "string"}, {"type": "array"}]},
                    "standard": {"type": "string", "enum": ["none", "x4", "x1a", "a2b"], "description": "PDF standard"},
                    "bleed": boolean("Include document bleed"),
                    "marks": boolean("Include printer marks (PDF)"),
                    "ppi": num("Resolution in PPI for PNG/JPEG (72..1200)"),
                    "quality": {"type": "integer", "minimum": 1, "maximum": 100, "description": "JPEG quality (1..100)"},
                    "embedFonts": boolean("Embed fonts (PPTX/EPUB)"),
                    "title": string("Document title metadata"),
                    "author": string("Document author metadata"),
                }),
                &["format", "path"],
            ),
            false,
        ),
        // ----- full engine command escape hatch -----
        tool(
            "list_commands",
            "List commands",
            "List all DesignCraft engine commands: id, label, category, parameter description, and whether it can run right now. \
             All engine options are preserved and can be invoked via `execute` or `batch`.",
            obj(
                json!({
                    "filter": string("Case-insensitive substring matched against id, label and menu path"),
                    "enabledOnly": boolean("Only commands that can run right now"),
                }),
                &[],
            ),
            true,
        ),
        tool(
            "execute",
            "Execute command",
            "Run any DesignCraft engine command by id with JSON params (discover ids and params with `list_commands`). \
             All lengths and coordinates are in points (72 pt = 1 in) in spread space.",
            obj(json!({"command": string("Command id, e.g. frame.create"), "params": params_schema()}), &["command"]),
            false,
        ),
        tool(
            "batch",
            "Execute commands",
            "Run several engine commands in order, stopping at the first error. Later steps can reference earlier results via \
             \"$N.path\" (0-based) or \"$last.path\". Give `commands` array or `script` text.",
            obj(
                json!({
                    "commands": {
                        "type": "array",
                        "minItems": 1,
                        "description": "Commands to run in order",
                        "items": obj(json!({"command": string("Command id"), "params": params_schema()}), &["command"]),
                    },
                    "script": string("Alternative to `commands`: lines of `command.id {json params}` (# comments allowed)"),
                }),
                &[],
            ),
            false,
        ),
    ]
}

// ---------- implementation ----------

type Args = Map<String, Value>;

fn req_str<'a>(a: &'a Args, k: &str) -> Result<&'a str, String> {
    a.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or_else(|| format!("missing string argument `{k}`"))
}

fn exec(b: &mut dyn Backend, cmd: &str, params: Value) -> Result<Value, String> {
    b.call("engine.execute", json!({"command": cmd, "params": params}))
}

/// The given keys of `a` that are present, as a JSON object.
fn pick(a: &Args, keys: &[&str]) -> Value {
    Value::Object(keys.iter().filter_map(|k| a.get(*k).filter(|v| !v.is_null()).map(|v| (k.to_string(), v.clone()))).collect())
}

/// Page omission selects a default, but an explicitly supplied null must reach validation.
fn page_params(a: &Args, keys: &[&str]) -> Value {
    let mut p = pick(a, keys);
    if let Some(page) = a.get("page") {
        p["page"] = page.clone();
    }
    p
}

fn command_params(v: Option<&Value>) -> Result<Value, String> {
    match v {
        None | Some(Value::Null) => Ok(json!({})),
        Some(v @ Value::Object(_)) => Ok(v.clone()),
        Some(_) => Err("`params` must be an object".into()),
    }
}

fn filter_commands(all: Value, a: &Args) -> Value {
    let needle = a.get("filter").and_then(Value::as_str).map(str::to_lowercase).filter(|s| !s.is_empty());
    let enabled_only = a.get("enabledOnly").and_then(Value::as_bool).unwrap_or(false);
    let Value::Array(list) = all else { return all };
    let hit = |c: &Value| {
        if enabled_only && c.get("enabled").and_then(Value::as_bool) == Some(false) {
            return false;
        }
        let Some(n) = &needle else { return true };
        let field = |k: &str| c.get(k).and_then(Value::as_str).unwrap_or("").to_lowercase();
        let menu = c
            .get("menu")
            .and_then(Value::as_array)
            .map(|m| m.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" "))
            .unwrap_or_default()
            .to_lowercase();
        field("id").contains(n) || field("label").contains(n) || menu.contains(n)
    };
    Value::Array(list.into_iter().filter(hit).collect())
}

fn batch(b: &mut dyn Backend, a: &Args) -> Result<ToolResult, String> {
    use designcraft_engine::script;
    let steps = match (a.get("commands").and_then(Value::as_array), a.get("script").and_then(Value::as_str)) {
        (Some(c), _) if !c.is_empty() => script::parse(&Value::Array(c.clone()).to_string())?,
        (_, Some(t)) => script::parse(t)?,
        _ => return Err("give a non-empty `commands` array or `script` text".into()),
    };
    if steps.is_empty() {
        return Err("the script has no steps".into());
    }
    let report = script::run(&steps, |id, p| exec(b, id, p));
    let v = report.to_json();
    Ok(if report.failed.is_some() { ToolResult { is_error: true, ..ToolResult::json(&v) } } else { ToolResult::json(&v) })
}

/// The story id from `story` or the text frame `frame` (else the selection).
fn story_id(b: &mut dyn Backend, a: &Args) -> Result<Value, String> {
    if let Some(s) = a.get("story").filter(|v| v.is_u64()) {
        return Ok(s.clone());
    }
    let r = exec(b, "story.get", pick(a, &["frame"]))?;
    r.get("id").cloned().ok_or_else(|| "no story found (give `story` or a text `frame`)".into())
}

fn render_page(b: &mut dyn Backend, a: &Args) -> Result<ToolResult, String> {
    let r = b.call("ui.render", page_params(a, &["page", "scale", "bleed"]))?;
    let b64 = r.get("pngBase64").and_then(Value::as_str).ok_or("renderer returned no image")?.to_string();
    let path = a.get("path").and_then(Value::as_str);
    if let Some(path) = path {
        let png = designcraft_engine::cmd::base64_decode(&b64);
        b.write_file(path, &png)?;
    }
    Ok(ToolResult::image(b64, &json!({"width": r.get("width"), "height": r.get("height"), "path": path})))
}

fn style_text(b: &mut dyn Backend, a: &Args) -> Result<Value, String> {
    let sid = story_id(b, a)?;
    let story_info = exec(b, "story.get", json!({"story": sid}))?;
    let text = story_info.get("text").and_then(Value::as_str).unwrap_or("");
    let (anchor, focus) = if let Some(needle) = a.get("match").and_then(Value::as_str) {
        let pos = text.find(needle).ok_or_else(|| format!("substring `{needle}` not found in story"))?;
        (pos, pos + needle.len())
    } else {
        let start = a.get("start").and_then(Value::as_u64).map_or(0, |n| n as usize);
        let end = a.get("end").and_then(Value::as_u64).map_or(text.len(), |n| n as usize);
        (start.min(text.len()), end.min(text.len()))
    };
    exec(b, "text.select", json!({"story": sid, "anchor": anchor, "focus": focus}))?;

    if let Some(ps) = a.get("paragraphStyle").and_then(Value::as_str) {
        exec(b, "style.paragraph.apply", json!({"name": ps}))?;
    }
    if let Some(cs) = a.get("characterStyle").and_then(Value::as_str) {
        exec(b, "style.character.apply", json!({"name": cs}))?;
    }

    let mut char_attrs = Map::new();
    for k in ["fontFamily", "fontStyle", "size", "tracking", "baselineShift", "underline", "capitalization"] {
        if let Some(v) = a.get(k).filter(|v| !v.is_null()) {
            char_attrs.insert(k.to_string(), v.clone());
        }
    }
    if let Some(color) = a.get("color").filter(|v| !v.is_null()) {
        char_attrs.insert("fill".into(), color.clone());
    }
    if let Some(leading) = a.get("leading").filter(|v| !v.is_null()) {
        let l = match leading {
            Value::String(s) if s.eq_ignore_ascii_case("auto") => json!({"kind": "auto"}),
            Value::Number(n) => json!({"kind": "points", "value": n}),
            other => other.clone(),
        };
        char_attrs.insert("leading".into(), l);
    }
    if !char_attrs.is_empty() {
        exec(b, "type.char", json!({"attrs": Value::Object(char_attrs)}))?;
    }

    let mut para_attrs = Map::new();
    for k in ["align", "spaceBefore", "spaceAfter", "firstLineIndent", "leftIndent", "rightIndent", "hyphenate"] {
        if let Some(v) = a.get(k).filter(|v| !v.is_null()) {
            para_attrs.insert(k.to_string(), v.clone());
        }
    }
    if !para_attrs.is_empty() {
        exec(b, "type.para", json!({"attrs": Value::Object(para_attrs)}))?;
    }

    Ok(json!({"story": sid, "anchor": anchor, "focus": focus, "styled": true}))
}

fn manage_swatches(b: &mut dyn Backend, a: &Args) -> Result<Value, String> {
    let action = req_str(a, "action")?;
    let name = req_str(a, "name")?;
    match action {
        "create" => exec(b, "swatch.create", pick(a, &["name", "color", "spot"])),
        "edit" => exec(b, "swatch.options", pick(a, &["name", "to", "color", "spot"])),
        "delete" => exec(b, "swatch.delete", json!({"name": name})),
        other => Err(format!("unknown swatch action `{other}`")),
    }
}

fn manage_styles(b: &mut dyn Backend, a: &Args) -> Result<Value, String> {
    let kind = req_str(a, "kind")?;
    let action = req_str(a, "action")?;
    let prefix = match kind {
        "paragraph" => "style.paragraph",
        "character" => "style.character",
        other => return Err(format!("unknown style kind `{other}`")),
    };
    match action {
        "create" => exec(b, &format!("{prefix}.create"), pick(a, &["name", "basedOn", "chars", "para"])),
        "edit" => exec(b, &format!("{prefix}.edit"), pick(a, &["name", "rename", "basedOn", "chars", "para"])),
        "delete" => exec(b, &format!("{prefix}.delete"), json!({"name": req_str(a, "name")?})),
        "apply" => {
            if a.contains_key("story") || a.contains_key("frame") {
                let sid = story_id(b, a)?;
                let info = exec(b, "story.get", json!({"story": sid}))?;
                let len = info.get("length").and_then(Value::as_u64).unwrap_or(0);
                exec(b, "text.select", json!({"story": sid, "anchor": 0, "focus": len}))?;
            }
            exec(b, &format!("{prefix}.apply"), json!({"name": req_str(a, "name")?}))
        }
        other => Err(format!("unknown style action `{other}`")),
    }
}

fn create_frame(b: &mut dyn Backend, a: &Args) -> Result<Value, String> {
    let mut p = pick(a, &["rect", "spread", "content", "text", "columns", "gutter"]);
    if p.get("content").is_none() {
        p["content"] = json!("text");
    }
    let created = exec(b, "frame.create", p)?;
    let id = created.get("id").cloned().ok_or("frame.create returned no id")?;
    if let Some(fill) = a.get("fill").filter(|v| !v.is_null()) {
        exec(b, "object.fill", json!({"ids": [id], "swatch": fill}))?;
    }
    if a.contains_key("stroke") || a.contains_key("strokeWeight") {
        let mut sp = json!({"ids": [id]});
        if let Some(s) = a.get("stroke").filter(|v| !v.is_null()) {
            sp["swatch"] = s.clone();
        }
        if let Some(w) = a.get("strokeWeight").filter(|v| !v.is_null()) {
            sp["weight"] = w.clone();
        }
        exec(b, "object.stroke", sp)?;
    }
    if let Some(r) = a.get("cornerRadius").filter(|v| !v.is_null()) {
        exec(b, "object.cornerOptions", json!({"ids": [id], "radius": r}))?;
    }
    if let Some(from) = a.get("threadFrom").filter(|v| !v.is_null()) {
        exec(b, "text.thread", json!({"from": from, "to": id}))?;
    }
    Ok(created)
}

fn update_frame(b: &mut dyn Backend, a: &Args) -> Result<Value, String> {
    let id = a.get("id").filter(|v| v.is_u64()).ok_or("missing integer `id`")?.clone();
    if let Some(fill) = a.get("fill").filter(|v| !v.is_null()) {
        exec(b, "object.fill", json!({"ids": [id], "swatch": fill}))?;
    }
    if a.contains_key("stroke") || a.contains_key("strokeWeight") {
        let mut sp = json!({"ids": [id]});
        if let Some(s) = a.get("stroke").filter(|v| !v.is_null()) {
            sp["swatch"] = s.clone();
        }
        if let Some(w) = a.get("strokeWeight").filter(|v| !v.is_null()) {
            sp["weight"] = w.clone();
        }
        exec(b, "object.stroke", sp)?;
    }
    if let Some(mode) = a.get("textWrap").filter(|v| !v.is_null()) {
        let mut wp = json!({"ids": [id], "mode": mode});
        if let Some(off) = a.get("wrapOffset").filter(|v| !v.is_null()) {
            wp["offset"] = off.clone();
        }
        exec(b, "object.textWrap", wp)?;
    }
    if let Some(rect) = a.get("rect").and_then(Value::as_array).filter(|r| r.len() == 4) {
        let (x0, y0, x1, y1) = (
            rect[0].as_f64().ok_or("rect[0] must be number")?,
            rect[1].as_f64().ok_or("rect[1] must be number")?,
            rect[2].as_f64().ok_or("rect[2] must be number")?,
            rect[3].as_f64().ok_or("rect[3] must be number")?,
        );
        exec(b, "transform.bounds", json!({"ids": [id], "x": x0, "y": y0, "width": (x1 - x0).abs(), "height": (y1 - y0).abs()}))?;
    }
    Ok(json!({"id": id, "updated": true}))
}

fn manage_pages(b: &mut dyn Backend, a: &Args) -> Result<Value, String> {
    match req_str(a, "action")? {
        "insert" => exec(b, "layout.pages.insert", pick(a, &["count", "at"])),
        "delete" => exec(b, "layout.pages.delete", pick(a, &["at"])),
        "margins" => exec(b, "layout.marginsAndColumns", pick(a, &["page", "margins", "columns", "gutter"])),
        other => Err(format!("unknown page action `{other}`")),
    }
}

fn export_document(b: &mut dyn Backend, a: &Args) -> Result<Value, String> {
    let format = req_str(a, "format")?;
    req_str(a, "path")?;
    match format {
        "pdf" => exec(b, "file.exportPdf", pick(a, &["path", "pages", "standard", "bleed", "marks", "title", "author"])),
        "png" => exec(b, "file.exportPng", pick(a, &["path", "pages", "ppi", "bleed"])),
        "jpeg" => exec(b, "file.exportJpeg", pick(a, &["path", "pages", "ppi", "quality", "bleed"])),
        "pptx" => exec(b, "file.exportPptx", pick(a, &["path", "pages", "embedFonts", "title", "author"])),
        "epub" => exec(b, "file.exportEpub", pick(a, &["path", "embedFonts", "title", "author"])),
        "idml" => exec(b, "file.exportIdml", pick(a, &["path"])),
        "html" => exec(b, "file.exportHtml", pick(a, &["path", "title"])),
        "package" => exec(b, "file.package", pick(a, &["path"])),
        other => Err(format!("unknown export format `{other}`")),
    }
}

fn dispatch(b: &mut dyn Backend, name: &str, a: &Args) -> Result<ToolResult, String> {
    let j = |v: Value| Ok(ToolResult::json(&v));
    match name {
        "list_commands" => {
            let all = b.call("engine.commands", json!({}))?;
            let list = filter_commands(all, a);
            j(json!({"count": list.as_array().map_or(0, Vec::len), "commands": list}))
        }
        "execute" => {
            let cmd = req_str(a, "command")?;
            let params = command_params(a.get("params"))?;
            j(exec(b, cmd, params)?)
        }
        "batch" => batch(b, a),
        "inspect_document" => j(b.call("document.inspect", json!({}))?),
        "list_fonts" => j(exec(b, "font.list", json!({}))?),
        "style_text" => j(style_text(b, a)?),
        "manage_swatches" => j(manage_swatches(b, a)?),
        "manage_styles" => j(manage_styles(b, a)?),
        "create_frame" => j(create_frame(b, a)?),
        "update_frame" => j(update_frame(b, a)?),
        "manage_pages" => j(manage_pages(b, a)?),
        "find_replace" => {
            let mut p = pick(a, &["find", "story", "caseSensitive", "wholeWord", "grep"]);
            p["change"] = json!(req_str(a, "replace")?);
            j(exec(b, "find.change", p)?)
        }
        "get_story" => j(exec(b, "story.get", pick(a, &["story", "frame"]))?),
        "set_story_text" => {
            let text = a.get("text").and_then(Value::as_str).ok_or("missing string argument `text`")?.to_string();
            let sid = story_id(b, a)?;
            exec(b, "story.setText", json!({"story": sid, "text": text}))?;
            j(exec(b, "story.get", json!({"story": sid}))?)
        }
        "new_document" => {
            if a.get("sample").and_then(Value::as_bool) == Some(true) {
                return j(exec(b, "file.newSample", json!({}))?);
            }
            let mut p = a.clone();
            p.remove("sample");
            j(exec(b, "file.new", Value::Object(p))?)
        }
        "open_document" => j(b.call("app.open", json!({"path": req_str(a, "path")?}))?),
        "save_document" => j(exec(b, "file.save", pick(a, &["path"]))?),
        "place_image" => {
            if !a.contains_key("path") && !a.contains_key("base64") {
                return Err("give `path` or `base64`".into());
            }
            j(exec(b, "file.place", pick(a, &["path", "base64", "name", "frame", "spread", "x", "y", "width"]))?)
        }
        "render_page" => render_page(b, a),
        "export_png" => {
            req_str(a, "path")?;
            j(b.call("app.export", page_params(a, &["path", "page", "scale"]))?)
        }
        "export_document" => j(export_document(b, a)?),
        other => Err(format!("unknown tool `{other}` (see tools/list)")),
    }
}

/// Run one tool. Failures (unknown tool, bad arguments, command errors) come back as an
/// `isError` result so the model can read and correct them.
pub fn call_tool(b: &mut dyn Backend, name: &str, args: &Value) -> ToolResult {
    let empty = Map::new();
    let a = match args {
        Value::Object(o) => o,
        Value::Null => &empty,
        _ => return ToolResult::error("tool arguments must be a JSON object"),
    };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| dispatch(b, name, a))) {
        Ok(Ok(r)) => r,
        Ok(Err(e)) => ToolResult::error(format!("{name}: {e}")),
        Err(payload) => ToolResult::error(format!("{name}: internal error: {}", designcraft_engine::guard::panic_message(payload.as_ref()))),
    }
}
