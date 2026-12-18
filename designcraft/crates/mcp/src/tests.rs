use designcraft_engine::cmd::{base64_decode, base64_encode};
use serde_json::{Value, json};

use crate::{Backend, Headless, PROTOCOL_VERSION, Server, tool_definitions};

fn server() -> Server {
    Server::new(Box::new(Headless::with_document()))
}

fn rpc(s: &mut Server, id: u64, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string();
    let reply = s.handle_line(&line).expect("reply");
    let v: Value = serde_json::from_str(&reply).expect("reply is JSON");
    assert_eq!(v["jsonrpc"], "2.0");
    assert_eq!(v["id"], id);
    v
}

fn call(s: &mut Server, name: &str, args: Value) -> Value {
    let v = rpc(s, 99, "tools/call", json!({"name": name, "arguments": args}));
    assert!(v.get("error").is_none(), "{v}");
    v["result"].clone()
}

/// Call a tool that must succeed; returns its JSON text payload.
fn ok(s: &mut Server, name: &str, args: Value) -> Value {
    let r = call(s, name, args);
    assert_eq!(r["isError"], false, "{name}: {r}");
    serde_json::from_str(&text_of(&r)).unwrap_or(Value::Null)
}

fn text_of(result: &Value) -> String {
    result["content"].as_array().unwrap().iter().filter(|c| c["type"] == "text").map(|c| c["text"].as_str().unwrap().to_string()).collect()
}

fn image_of(result: &Value) -> Vec<u8> {
    let img = result["content"].as_array().unwrap().iter().find(|c| c["type"] == "image").expect("image block");
    assert_eq!(img["mimeType"], "image/png");
    base64_decode(img["data"].as_str().unwrap())
}

fn tmp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("designcraft-mcp-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";

// ---------- protocol ----------

#[test]
fn framing_basics() {
    let mut s = server();
    assert_eq!(s.handle_line("   "), None);
    assert_eq!(s.handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#), None);
    assert!(s.is_initialized());
    let v: Value = serde_json::from_str(&s.handle_line("{not json").unwrap()).unwrap();
    assert_eq!(v["error"]["code"], -32700);
    assert_eq!(v["id"], Value::Null);
    let v: Value = serde_json::from_str(&s.handle_line(r#"{"jsonrpc":"2.0","id":"abc","method":"nope"}"#).unwrap()).unwrap();
    assert_eq!(v["error"]["code"], -32601);
    assert_eq!(v["id"], "abc");
    let v: Value = serde_json::from_str(&s.handle_line(r#"{"jsonrpc":"2.0","id":3}"#).unwrap()).unwrap();
    assert_eq!(v["error"]["code"], -32600);
    assert_eq!(s.handle_line(r#"{"jsonrpc":"2.0","id":9,"result":{}}"#), None);
    assert_eq!(rpc(&mut s, 4, "ping", json!({}))["result"], json!({}));
    let v: Value = serde_json::from_str(
        &s.handle_line(r#"[{"jsonrpc":"2.0","id":1,"method":"ping"},{"jsonrpc":"2.0","method":"notifications/initialized"}]"#).unwrap(),
    )
    .unwrap();
    assert_eq!(v.as_array().unwrap().len(), 1);
    // tools/call without a name is a protocol error, not a tool error.
    assert_eq!(rpc(&mut s, 5, "tools/call", json!({}))["error"]["code"], -32602);
}

#[test]
fn serve_survives_invalid_utf8_line() {
    let mut s = server();
    let mut input = Vec::new();
    input.extend_from_slice(json!({"jsonrpc":"2.0","id":1,"method":"ping"}).to_string().as_bytes());
    input.extend_from_slice(b"\n\xff\xfe not utf-8\n");
    input.extend_from_slice(json!({"jsonrpc":"2.0","id":2,"method":"ping"}).to_string().as_bytes());
    input.extend_from_slice(b"\n\r\n");
    input.extend_from_slice(json!({"jsonrpc":"2.0","id":3,"method":"ping"}).to_string().as_bytes());
    input.extend_from_slice(b"\r\n");
    let mut out = Vec::new();
    let res = s.serve(input.as_slice(), &mut out);
    assert!(res.is_ok(), "serve stopped: {res:?}");
    let lines: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lines.len(), 4, "{lines:?}");
    assert_eq!(lines[0]["id"], 1);
    assert_eq!(lines[1]["error"]["code"], -32700);
    assert!(lines[1]["id"].is_null());
    assert_eq!(lines[2]["id"], 2);
    assert_eq!(lines[3]["id"], 3);
}

#[test]
fn serve_rejects_an_over_long_line_and_keeps_serving() {
    let mut s = server();
    let mut input = vec![b'x'; 4 << 20];
    input.push(b'\n');
    input.extend_from_slice(json!({"jsonrpc":"2.0","id":7,"method":"ping"}).to_string().as_bytes());
    input.push(b'\n');
    let mut out = Vec::new();
    s.serve(input.as_slice(), &mut out).unwrap();
    let lines: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0]["error"]["code"], -32600);
    assert_eq!(lines[1]["id"], 7);
}

#[test]
fn serve_discards_the_rest_of_an_over_long_line_without_a_newline() {
    let mut s = server();
    let mut input = vec![b'x'; (4 << 20) + 10];
    input.push(b'\n');
    input.extend_from_slice(json!({"jsonrpc":"2.0","id":8,"method":"ping"}).to_string().as_bytes());
    input.push(b'\n');
    let mut out = Vec::new();
    s.serve(input.as_slice(), &mut out).unwrap();
    let lines: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0]["error"]["code"], -32600);
    assert_eq!(lines[1]["id"], 8);
}

#[test]
fn serve_stops_at_eof_in_an_over_long_line() {
    let mut s = server();
    let input = vec![b'x'; (4 << 20) + 10];
    let mut out = Vec::new();
    s.serve(input.as_slice(), &mut out).unwrap();
    let lines: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0]["error"]["code"], -32600);
}

#[test]
fn protocol_round_trip_over_serve() {
    let mut s = server();
    let input = [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":PROTOCOL_VERSION,"capabilities":{},"clientInfo":{"name":"t","version":"0"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"list_commands","arguments":{"filter":"frame.create"}}}),
        json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"execute","arguments":{"command":"frame.create","params":{"rect":[36,36,300,200],"content":"text","text":"Hi"}}}}),
        json!({"jsonrpc":"2.0","id":5,"method":"resources/read","params":{"uri":"designcraft://document"}}),
    ]
    .map(|v| v.to_string())
    .join("\n");
    let mut out = Vec::new();
    s.serve(input.as_bytes(), &mut out).unwrap();
    let lines: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lines.len(), 5, "one reply per request, none for the notification");
    assert_eq!(lines[0]["result"]["protocolVersion"], PROTOCOL_VERSION);
    assert_eq!(lines[0]["result"]["serverInfo"]["name"], "designcraft");
    assert!(lines[0]["result"]["capabilities"]["tools"].is_object());
    assert!(lines[0]["result"]["instructions"].as_str().unwrap().contains("headless"));
    let tools = lines[1]["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), tool_definitions().len());
    let listed: Value = serde_json::from_str(&text_of(&lines[2]["result"])).unwrap();
    assert_eq!(listed["count"], 1);
    assert_eq!(listed["commands"][0]["id"], "frame.create");
    let created: Value = serde_json::from_str(&text_of(&lines[3]["result"])).unwrap();
    assert!(created["id"].is_u64() && created["story"].is_u64(), "{created}");
    let doc: Value = serde_json::from_str(lines[4]["result"]["contents"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(doc["stories"][0]["preview"], "Hi");
}

#[test]
fn initialize_negotiates_version() {
    let mut s = server();
    let v = rpc(&mut s, 1, "initialize", json!({"protocolVersion": "2024-11-05"}));
    assert_eq!(v["result"]["protocolVersion"], "2024-11-05");
    let v = rpc(&mut s, 2, "initialize", json!({"protocolVersion": "1999-01-01"}));
    assert_eq!(v["result"]["protocolVersion"], PROTOCOL_VERSION);
}

#[test]
fn tool_definitions_are_well_formed() {
    let defs = tool_definitions();
    let mut names = std::collections::HashSet::new();
    for t in &defs {
        let name = t["name"].as_str().unwrap();
        assert!(names.insert(name), "duplicate tool {name}");
        assert!(name.chars().all(|c| c.is_ascii_lowercase() || c == '_'), "{name}");
        assert!(t["description"].as_str().unwrap().len() > 20, "{name} needs a description");
        assert_eq!(t["inputSchema"]["type"], "object", "{name}");
        for r in t["inputSchema"]["required"].as_array().into_iter().flatten() {
            assert!(t["inputSchema"]["properties"].get(r.as_str().unwrap()).is_some(), "{name}: required `{r}` not in properties");
        }
    }
    for want in [
        "list_commands",
        "execute",
        "batch",
        "inspect_document",
        "list_fonts",
        "style_text",
        "manage_swatches",
        "manage_styles",
        "create_frame",
        "update_frame",
        "manage_pages",
        "find_replace",
        "get_story",
        "set_story_text",
        "new_document",
        "open_document",
        "save_document",
        "render_page",
        "export_png",
        "export_document",
        "place_image",
    ] {
        assert!(names.contains(want), "missing tool {want}");
    }
    // Every tool is dispatched (no "unknown tool" for listed names).
    let mut s = server();
    for name in names {
        let r = call(&mut s, name, json!({}));
        assert!(!text_of(&r).contains("unknown tool"), "{name} not dispatched");
    }
}

#[test]
fn tools_that_write_files_are_not_read_only() {
    // Tools that write a file when given `path` must not advertise `readOnlyHint: true`.
    for name in ["render_page", "export_png", "export_document"] {
        let definition = tool_definitions().into_iter().find(|v| v["name"] == name).unwrap();
        assert!(definition["inputSchema"]["properties"].get("path").is_some(), "{name} takes a path");
        assert_eq!(definition["annotations"]["readOnlyHint"], false, "{name} writes files");
    }
}

// ---------- layout through the tools ----------

#[test]
fn builds_a_small_layout_and_renders_it() {
    let mut s = server();
    let d = ok(&mut s, "new_document", json!({"width": 400, "height": 300, "margins": 24, "title": "Flyer"}));
    assert_eq!(d["index"], 1);
    let f = ok(&mut s, "execute", json!({"command": "frame.create", "params": {"rect": [24, 24, 376, 150], "content": "text"}}));
    let (frame, story) = (f["id"].as_u64().unwrap(), f["story"].as_u64().unwrap());
    let st = ok(&mut s, "set_story_text", json!({"frame": frame, "text": "Summer Fair\nSaturday in the park"}));
    assert_eq!(st["id"], story);
    assert_eq!(st["paragraphs"], 2);
    ok(&mut s, "execute", json!({"command": "selection.set", "params": {"ids": [frame]}}));
    ok(&mut s, "execute", json!({"command": "type.char", "params": {"size": 28}}));
    let got = ok(&mut s, "get_story", json!({"story": story}));
    assert_eq!(got["text"], "Summer Fair\nSaturday in the park");
    assert!(got["lines"].as_u64().unwrap() >= 2);

    let r = call(&mut s, "render_page", json!({"page": 0, "scale": 1}));
    assert_eq!(r["isError"], false, "{r}");
    let png = image_of(&r);
    assert!(png.starts_with(PNG_MAGIC));
    let info: Value = serde_json::from_str(&text_of(&r)).unwrap();
    assert_eq!((info["width"].as_u64(), info["height"].as_u64()), (Some(400), Some(300)));
    // The page isn't blank: dark text pixels on white paper.
    let img = image::load_from_memory(&png).unwrap().to_rgba8();
    assert_eq!(img.dimensions(), (400, 300));
    assert!(img.pixels().any(|p| p.0[0] < 128 && p.0[3] > 200), "no text was drawn");

    let doc = ok(&mut s, "inspect_document", json!({}));
    assert_eq!(doc["title"], "Flyer");
    assert_eq!(doc["spreads"][0]["items"][0]["id"], frame);
}

#[test]
fn ai_native_tools_style_build_and_export_pdf() {
    let mut s = server();
    let dir = tmp("ai-native");
    std::fs::create_dir_all(&dir).unwrap();
    let dcraft = dir.join("flyer.designcraft");
    let pdf = dir.join("flyer.pdf");

    ok(&mut s, "new_document", json!({"preset": "Letter", "title": "AI Flyer"}));
    ok(&mut s, "manage_swatches", json!({"action": "create", "name": "Brand Navy", "color": "#1a365d"}));
    let frame = ok(
        &mut s,
        "create_frame",
        json!({"rect": [72, 72, 540, 240], "content": "text", "text": "Quarterly Report\nPrepared by DesignCraft MCP."}),
    );
    let fid = frame["id"].as_u64().unwrap();
    ok(
        &mut s,
        "style_text",
        json!({
            "frame": fid,
            "match": "Quarterly Report",
            "size": 28,
            "color": "Brand Navy",
            "align": "center",
            "spaceAfter": 12
        }),
    );
    ok(&mut s, "find_replace", json!({"find": "Report", "replace": "Briefing", "story": frame["story"]}));
    assert_eq!(ok(&mut s, "get_story", json!({"frame": fid}))["text"], "Quarterly Briefing\nPrepared by DesignCraft MCP.");
    let fonts = ok(&mut s, "list_fonts", json!({}));
    assert!(fonts.is_array());

    ok(&mut s, "save_document", json!({"path": dcraft.to_string_lossy()}));
    let exp = ok(&mut s, "export_document", json!({"format": "pdf", "path": pdf.to_string_lossy()}));
    assert!(exp["bytes"].as_u64().unwrap_or(0) > 0);
    assert!(dcraft.exists());
    assert!(pdf.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn batch_stops_on_first_error() {
    let mut s = server();
    let r = call(
        &mut s,
        "batch",
        json!({"commands": [
            {"command": "frame.create", "params": {"rect": [0, 0, 100, 100]}},
            {"command": "no.such.command"},
            {"command": "frame.create", "params": {"rect": [0, 0, 50, 50]}},
        ]}),
    );
    assert_eq!(r["isError"], true);
    let v: Value = serde_json::from_str(&text_of(&r)).unwrap();
    assert_eq!(v["failedIndex"], 1);
    assert_eq!(v["completed"], 1);
    assert!(v["error"].as_str().unwrap().contains("no.such.command"));
    let doc = ok(&mut s, "inspect_document", json!({}));
    assert_eq!(doc["spreads"][0]["items"].as_array().unwrap().len(), 1, "the third command must not run");

    let v = ok(&mut s, "batch", json!({"commands": [{"command": "edit.undo"}, {"command": "document.history"}]}));
    assert_eq!(v["completed"], 2);
}



#[test]
fn files_place_and_export() {
    let mut s = server();
    // A 4×2 red PNG made by the renderer's encoder.
    let px = designcraft_render::Rendered { width: 4, height: 2, pixels: [255, 0, 0, 255].repeat(8) };
    let png = px.to_png();
    let placed = ok(&mut s, "place_image", json!({"base64": base64_encode(&png), "name": "red.png", "x": 50, "y": 60, "width": 100}));
    assert!(placed["id"].is_u64() && placed["asset"].is_u64(), "{placed}");
    let img_path = tmp("red.png");
    std::fs::write(&img_path, &png).unwrap();
    // With a graphic frame selected, Place replaces its content; deselect for a new frame.
    ok(&mut s, "execute", json!({"command": "edit.deselectAll"}));
    assert!(ok(&mut s, "place_image", json!({"path": img_path}))["id"].is_u64());
    assert_eq!(call(&mut s, "place_image", json!({}))["isError"], true);

    let out = tmp("page.png");
    let e = ok(&mut s, "export_png", json!({"path": out, "scale": 0.5}));
    assert_eq!(e["width"], 306);
    assert!(std::fs::read(&out).unwrap().starts_with(PNG_MAGIC));
    let r = call(&mut s, "render_page", json!({"path": tmp("render.png")}));
    assert_eq!(r["isError"], false);
    assert!(std::fs::read(tmp("render.png")).unwrap().starts_with(PNG_MAGIC));

    let doc_path = tmp("saved.designcraft");
    let saved = ok(&mut s, "save_document", json!({"path": doc_path}));
    assert_eq!(saved["path"], doc_path.to_string_lossy().as_ref());
    let opened = ok(&mut s, "open_document", json!({"path": doc_path}));
    assert!(opened["index"].is_u64());
    let doc = ok(&mut s, "inspect_document", json!({}));
    assert_eq!(doc["spreads"][0]["items"].as_array().unwrap().len(), 2);
    assert_eq!(doc["dirty"], false);

    let sample = ok(&mut s, "new_document", json!({"sample": true}));
    assert!(sample["index"].is_u64());
    assert!(ok(&mut s, "inspect_document", json!({}))["pageCount"].as_u64().unwrap() > 1);
    let r = call(&mut s, "render_page", json!({"page": 999}));
    assert_eq!(r["isError"], true);
}

#[test]
fn list_commands_filters() {
    let mut s = server();
    let all = ok(&mut s, "list_commands", json!({}));
    let n = all["count"].as_u64().unwrap();
    assert!(n > 50, "{n}");
    let some = ok(&mut s, "list_commands", json!({"filter": "Arrange"}));
    assert!(some["count"].as_u64().unwrap() >= 4);
    let enabled = ok(&mut s, "list_commands", json!({"enabledOnly": true}));
    assert!(enabled["count"].as_u64().unwrap() < n, "nothing is selected, so some commands are disabled");
    let r = call(&mut s, "nope", json!({}));
    assert_eq!(r["isError"], true);
    assert_eq!(call(&mut s, "execute", json!([1]))["isError"], true);
}



#[test]
fn batch_steps_use_earlier_results() {
    let mut s = server();
    let v = ok(
        &mut s,
        "batch",
        json!({"commands": [
            {"command": "frame.create", "params": {"rect": [72, 72, 300, 200], "content": "text", "text": "Hello"}},
            {"command": "text.select", "params": {"story": "$0.story", "anchor": 5, "focus": 5}},
            {"command": "footnote.insert", "params": {"text": "A note for frame ${0.id}."}},
            {"command": "footnote.list", "params": {"story": "$0.story"}},
        ]}),
    );
    assert_eq!(v["completed"], 4);
    let id = v["results"][0]["id"].as_u64().unwrap();
    assert_eq!(v["results"][3][0]["text"], format!("A note for frame {id}."));
    // The same as script text.
    let v = ok(
        &mut s,
        "batch",
        json!({"script": "# one per line\nframe.create {\"rect\": [0, 0, 50, 50]}\nobject.rename {\"ids\": [\"$0.id\"], \"name\": \"Box\"}"}),
    );
    assert_eq!(v["completed"], 2);
}



#[test]
fn story_queries_distinguish_missing_from_empty() {
    let mut s = server();
    assert_eq!(call(&mut s, "get_story", json!({"story":999}))["isError"], true);
    let f = ok(&mut s, "execute", json!({"command":"frame.create","params":{"rect":[36,36,300,200],"content":"text"}}));
    assert_eq!(ok(&mut s, "get_story", json!({"story":f["story"]}))["text"], "");
    assert_eq!(ok(&mut s, "get_story", json!({"frame":f["id"]}))["text"], "");
    ok(&mut s, "execute", json!({"command":"text.select","params":{"story":f["story"],"anchor":0}}));
    assert_eq!(ok(&mut s, "get_story", json!({}))["text"], "");
}

#[test]
fn page_contract_rejects_supplied_invalid_values_without_writes() {
    let mut s = server();
    ok(&mut s, "new_document", json!({"sample":true}));
    let path = tmp("page-contract.png");
    for tool in ["export_png", "render_page"] {
        for page in
            [json!(-1), json!(-2), json!(1.5), Value::Null, json!("0"), json!(true), json!(u64::MAX), json!(18446744073709551616_f64), json!(99)]
        {
            std::fs::write(&path, b"KEEP").unwrap();
            let args = json!({"page":page,"path":path,"scale":0.1});
            assert_eq!(call(&mut s, tool, args)["isError"], true, "{tool}: {page}");
            assert_eq!(std::fs::read(&path).unwrap(), b"KEEP");
        }
    }
    let first = image_of(&call(&mut s, "render_page", json!({"page":0,"scale":0.1})));
    let next = image_of(&call(&mut s, "render_page", json!({"page":1,"scale":0.1})));
    assert_ne!(first, next);
    assert_eq!(first, image_of(&call(&mut s, "render_page", json!({"scale":0.1}))));
    ok(&mut s, "export_png", json!({"page":1,"path":path,"scale":0.1}));
    assert_eq!(std::fs::read(&path).unwrap(), next);
    ok(&mut s, "export_png", json!({"path":path,"scale":0.1}));
    assert_eq!(std::fs::read(&path).unwrap(), first);
    for tool in ["render_page", "export_png"] {
        let definition = tool_definitions().into_iter().find(|v| v["name"] == tool).unwrap();
        assert_eq!(definition["inputSchema"]["properties"]["page"]["minimum"], 0);
    }
    let mut b = Headless::with_document();
    for method in ["ui.render", "app.export"] {
        for page in [json!(-1), Value::Null, json!("0"), json!(99)] {
            std::fs::write(&path, b"KEEP").unwrap();
            assert!(b.call(method, json!({"page":page,"path":path,"scale":0.1})).is_err());
            assert_eq!(std::fs::read(&path).unwrap(), b"KEEP");
        }
        std::fs::remove_file(&path).unwrap();
        assert!(b.call(method, json!({"page":-1,"path":path,"scale":0.1})).is_err());
        assert!(!path.exists());
    }
}



/// #776: a key a command (or a tool) doesn't take is an invalid-params error, not ignored.
#[test]
fn unknown_params_are_invalid_params() {
    let mut s = server();
    let code_and_message = |v: &Value| (v["error"]["code"].as_i64(), v["error"]["message"].as_str().unwrap_or("").to_string());
    let f = ok(&mut s, "execute", json!({"command": "frame.create", "params": {"rect": [36, 36, 300, 200], "content": "text", "text": "Hello"}}));
    let v = rpc(
        &mut s,
        1,
        "tools/call",
        json!({"name": "execute", "arguments": {"command": "text.select", "params": {"story": f["story"], "start": 0, "end": 5}}}),
    );
    let (code, msg) = code_and_message(&v);
    assert_eq!(code, Some(-32602), "{v}");
    assert!(msg.contains("unknown parameter `end`; the command takes: story, anchor, focus"), "{msg}");
    let v = rpc(&mut s, 2, "tools/call", json!({"name": "execute", "arguments": {"command": "style.list", "params": {"bogus": 1}}}));
    let (code, msg) = code_and_message(&v);
    assert_eq!(code, Some(-32602), "{v}");
    assert!(msg.contains("unknown parameter `bogus`; the command takes no parameters"), "{msg}");
    // A batch is checked step by step before any step runs: the frame isn't created.
    let before = ok(&mut s, "inspect_document", json!({}));
    for args in [
        json!({"commands": [{"command": "frame.create", "params": {"rect": [0, 0, 50, 50]}}, {"command": "file.new", "params": {"widht": 300}}]}),
        json!({"script": "frame.create {\"rect\": [0, 0, 50, 50]}\nfile.new {\"widht\": 300}"}),
    ] {
        let v = rpc(&mut s, 3, "tools/call", json!({"name": "batch", "arguments": args}));
        let (code, msg) = code_and_message(&v);
        assert_eq!(code, Some(-32602), "{v}");
        assert!(msg.contains("step 1") && msg.contains("did you mean `width`?"), "{msg}");
    }
    assert_eq!(ok(&mut s, "inspect_document", json!({})), before);
    // An argument the tool doesn't take.
    let v = rpc(&mut s, 4, "tools/call", json!({"name": "execute", "arguments": {"command": "style.list", "parms": {}}}));
    assert_eq!(code_and_message(&v), (Some(-32602), "unknown argument `parms` for `execute`".to_string()));
    // The right keys still run.
    ok(&mut s, "execute", json!({"command": "text.select", "params": {"story": f["story"], "anchor": 0, "focus": 5}}));
}

/// A backend that answers every call with `{}` and keeps what each call forwarded.
struct Recorder(Vec<(String, Value)>);

impl Backend for Recorder {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.0.push((method.to_string(), params));
        Ok(json!({}))
    }
    fn describe(&self) -> String {
        "recorder".into()
    }
}

/// The server refuses arguments a tool's schema doesn't list, so every key a tool forwards to a
/// command or UI method has to be in its schema. Tools that pass their arguments on whole
/// (`new_document`, `ui_set`) list every key their target reads.
#[test]
fn every_forwarded_key_is_in_the_tool_schema() {
    let defs = tool_definitions();
    let props = |t: &Value| t["inputSchema"]["properties"].as_object().cloned().unwrap_or_default();
    // Every key any tool or command names, typed as the first schema that lists it.
    let mut every: serde_json::Map<String, Value> = serde_json::Map::new();
    for t in &defs {
        for (k, p) in props(t) {
            let v = match p["type"].as_str() {
                Some("string") => p["enum"].get(0).cloned().unwrap_or(json!("a")),
                Some("boolean") => json!(true),
                Some("object") => json!({}),
                Some("array") => json!([]),
                _ => json!(1),
            };
            every.entry(k).or_insert(v);
        }
    }
    for spec in designcraft_engine::command_specs() {
        for k in designcraft_engine::cmd::params::doc_keys(spec.params).map(|d| d.keys).unwrap_or_default() {
            every.entry(k.to_string()).or_insert(json!(1));
        }
    }
    let whole = ["new_document"];
    // Tools that run commands named in their arguments or composite tools forward to engine commands.
    let generic = ["execute", "batch", "style_text", "manage_swatches", "manage_styles", "create_frame", "update_frame", "manage_pages", "find_replace", "export_document"];
    let mut missing = Vec::new();
    for t in &defs {
        let name = t["name"].as_str().unwrap();
        if whole.contains(&name) || generic.contains(&name) {
            continue;
        }
        let own = props(t);
        let mut args = every.clone();
        args.extend(own.iter().filter_map(|(k, _)| every.get(k).map(|v| (k.clone(), v.clone()))));
        let mut rec = Recorder(Vec::new());
        let _ = crate::tools::call_tool(&mut rec, name, &Value::Object(args));
        for (method, params) in &rec.0 {
            let forwarded = if method == "engine.execute" { &params["params"] } else { params };
            for k in forwarded.as_object().into_iter().flatten().map(|(k, _)| k) {
                if !own.contains_key(k) {
                    missing.push(format!("{name} forwards `{k}` to {method}"));
                }
            }
        }
    }

    let new_document = defs.iter().find(|t| t["name"] == "new_document").map(props).unwrap();
    let spec = designcraft_engine::find_command("file.new").unwrap();
    for k in designcraft_engine::cmd::params::doc_keys(spec.params).unwrap().keys {
        if !new_document.contains_key(k) {
            missing.push(format!("new_document: file.new takes `{k}`"));
        }
    }

    assert!(missing.is_empty(), "keys missing from tool schemas: {missing:#?}");
}

/// A misspelt key inside a `batch` step, a `pointer` event or `mods` was ignored: the step ran
/// with its defaults and the modifier was dropped. It is refused like a top-level one.
#[test]
fn unknown_nested_keys_are_invalid_params() {
    let mut s = server();
    let before = ok(&mut s, "inspect_document", json!({}));
    let v = rpc(&mut s, 1, "tools/call", json!({"name": "batch", "arguments": {"commands": [{"command": "file.new", "parms": {"width": 300}}]}}));
    assert_eq!(v["error"]["code"], -32602, "{v}");
    assert_eq!(v["error"]["message"], "unknown argument `commands[0].parms` for `batch`", "{v}");
    // The same step as script text is the tool's error, and nothing runs either.
    let r = call(&mut s, "batch", json!({"script": "{\"command\": \"file.new\", \"parms\": {\"width\": 300}}"}));
    assert_eq!(r["isError"], true, "{r}");
    assert!(text_of(&r).contains("unknown key `parms`"), "{r}");
    assert_eq!(ok(&mut s, "inspect_document", json!({})), before);
    // The listed keys still work.
    ok(&mut s, "batch", json!({"commands": [{"command": "frame.create", "params": {"rect": [0, 0, 50, 50]}}]}));
}

/// Every tool states all four behaviour hints, and every input schema is closed.
#[test]
fn tool_annotations_are_complete() {
    for t in tool_definitions() {
        let name = t["name"].as_str().unwrap();
        let a = &t["annotations"];
        for hint in ["readOnlyHint", "destructiveHint", "idempotentHint", "openWorldHint"] {
            assert!(a[hint].is_boolean(), "{name}: {hint} missing");
        }
        if a["readOnlyHint"] == true {
            assert_eq!((&a["destructiveHint"], &a["idempotentHint"]), (&json!(false), &json!(true)), "{name}");
        }
        assert_eq!(t["inputSchema"]["additionalProperties"], false, "{name}");
    }
    let hints = |name: &str| {
        let t = tool_definitions().into_iter().find(|t| t["name"] == name).unwrap();
        (t["annotations"]["destructiveHint"].as_bool().unwrap(), t["annotations"]["idempotentHint"].as_bool().unwrap())
    };
    assert_eq!(hints("execute"), (true, false));
    assert_eq!(hints("batch"), (true, false));
    assert_eq!(hints("new_document"), (false, false));
    assert_eq!(hints("set_story_text"), (true, true));
    assert_eq!(hints("style_text"), (true, true));
    assert_eq!(hints("create_frame"), (false, false));
}

/// A backend that panics on every call, like a bug outside a command (rendering, inspection).
struct Panicky;

impl Backend for Panicky {
    fn call(&mut self, method: &str, _params: Value) -> Result<Value, String> {
        panic!("boom in {method}")
    }
    fn describe(&self) -> String {
        "panicky".into()
    }
}

/// A panic that escapes the backend is a tool error; the server keeps answering.
#[test]
fn an_escaped_panic_is_a_tool_error() {
    let mut s = Server::new(Box::new(Panicky));
    let r = call(&mut s, "inspect_document", json!({}));
    assert_eq!(r["isError"], true, "{r}");
    assert!(text_of(&r).contains("internal error: boom in document.inspect"), "{r}");
    assert_eq!(rpc(&mut s, 2, "ping", json!({}))["result"], json!({}));
}

#[test]
fn resource_uri_validation_preserves_parameter_errors() {
    let mut s = server();
    for params in [json!({}), json!({"uri": null}), json!({"uri": 17})] {
        let result = rpc(&mut s, 51, "resources/read", params);
        assert_eq!(result["error"]["code"], -32602);
        assert_eq!(result["error"]["message"], "missing `uri`");
    }
}

#[test]
fn serve_accepts_ping_at_legacy_eof_limit() {
    let mut input = json!({"jsonrpc":"2.0", "id":52, "method":"ping"}).to_string();
    input.extend(std::iter::repeat_n(' ', (4 << 20) - input.len()));
    let mut output = Vec::new();
    server().serve(input.as_bytes(), &mut output).unwrap();
    let response: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(response["id"], 52);
    assert_eq!(response["result"], json!({}));
}

#[test]
fn stdio_cancel_and_batch_transcript() {
    let input = concat!(
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-06-18\"}}\n",
        "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n",
        "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/cancelled\",\"params\":{\"requestId\":1,\"reason\":\"client\"}}\n",
        "[]\n",
        "[{\"jsonrpc\":\"2.0\",\"method\":\"notifications/cancelled\",\"params\":{\"requestId\":9}}]\n",
        "[{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"},{\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\"}]\n",
        "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"ping\",\"params\":{}}\n"
    );
    let mut s = server();
    let mut out = Vec::new();
    s.serve(input.as_bytes(), &mut out).unwrap();
    assert!(s.is_initialized());

    let replies: Vec<Value> = std::str::from_utf8(&out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(replies.len(), 4, "{replies:?}");
    assert_eq!(replies[0]["id"], 1);
    assert_eq!(replies[0]["result"]["serverInfo"]["name"], "designcraft");
    assert_eq!(replies[1]["id"], Value::Null);
    assert_eq!(replies[1]["error"]["code"], -32600);
    assert_eq!(replies[2], json!([{"jsonrpc": "2.0", "id": 2, "result": {}}]));
    assert_eq!(replies[3], json!({"jsonrpc": "2.0", "id": 3, "result": {}}));
}

#[test]
fn save_conflict_from_stale_save_document_keeps_the_disk() {
    struct TestDir(std::path::PathBuf);
    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    // Own this test's directory so neither destination survives an assertion failure.
    let dir = (0_u64..)
        .find_map(|n| {
            let path = std::env::temp_dir().join(format!("designcraft-mcp-save-conflict-{}-{n}", std::process::id()));
            match std::fs::create_dir(&path) {
                Ok(()) => Some(TestDir(path)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
                Err(e) => panic!("create MCP save-conflict directory: {e}"),
            }
        })
        .unwrap();
    let path = dir.0.join("stale-save-3413.designcraft");
    let mut first = server();
    ok(&mut first, "save_document", json!({"path":path}));
    let mut stale = server();
    ok(&mut stale, "open_document", json!({"path":path}));
    ok(
        &mut first,
        "execute",
        json!({"command":"frame.create","params":{"rect":[36,36,200,100],"content":"text","text":"First MCP writer","caret":false}}),
    );
    ok(&mut first, "save_document", json!({}));
    let disk = std::fs::read(&path).unwrap();
    ok(
        &mut stale,
        "execute",
        json!({"command":"frame.create","params":{"rect":[36,36,200,100],"content":"text","text":"Unsaved MCP writer","caret":false}}),
    );
    let result = call(&mut stale, "save_document", json!({}));
    assert_eq!(result["isError"], true, "{result}");
    assert!(text_of(&result).contains("onDiskChanged"), "{result}");
    assert_eq!(std::fs::read(&path).unwrap(), disk);
    assert_eq!(ok(&mut stale, "inspect_document", json!({}))["dirty"], true);
    ok(&mut stale, "execute", json!({"command":"edit.undo"}));
    ok(&mut stale, "save_document", json!({"path":dir.0.join("stale-save-copy-3413.designcraft")}));
    assert_eq!(std::fs::read(&path).unwrap(), disk);
}

#[test]
fn new_document_refuses_invalid_units_and_lists_ruler_units() {
    let defs = tool_definitions();
    let new_doc = defs.iter().find(|t| t["name"] == "new_document").unwrap();
    assert_eq!(new_doc["inputSchema"]["properties"]["units"]["enum"], json!(designcraft_geom::Unit::ALL));

    let mut s = server();
    let before = ok(&mut s, "inspect_document", json!({}));
    let r = call(&mut s, "new_document", json!({"units": "mm", "width": 210, "height": 210}));
    assert_eq!(r["isError"], true, "{r}");
    assert!(text_of(&r).contains("`units` must be one of"), "{r}");
    let r = call(&mut s, "execute", json!({"command": "file.new", "params": {"units": "mm", "width": 210, "height": 210}}));
    assert_eq!(r["isError"], true, "{r}");
    assert!(text_of(&r).contains("units must be a ruler unit"), "{r}");
    assert_eq!(ok(&mut s, "inspect_document", json!({})), before);
}
