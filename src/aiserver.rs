//! YA! Font for AI assistants: a local MCP server (the Model Context Protocol), so assistants such
//! as Claude or Cursor can search the person's fonts, read about them, turn them on and off, mark
//! favourites, look in Google Fonts and use a font in the design app.
//!
//! - On by default; the person can turn it off (Settings › Automation › AI Assistants).
//! - Streamable HTTP on 127.0.0.1 only, at `http://127.0.0.1:<port>/mcp/<token>`: the token (kept
//!   owner-only in YA! Font's data folder) keeps other users of the computer out, and requests from
//!   web pages (an Origin that isn't this computer) or for another host name are refused.
//! - `YAFont --mcp` is the same server over standard input and output, for assistants that start
//!   a program (Claude Desktop's setup): it passes each message on to the running YA! Font.
//! - Every tool runs on YA! Font's own thread (the window's or the menu bar's), with what the
//!   person sees: activating, favourites and using a font in the design app work as their buttons do.
//!   They can all be undone and run at once; nothing is deleted from here.

use crate::App;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

/// A tool asked for by an assistant, waiting for YA! Font's thread.
pub struct Job {
    tool: String,
    args: Value,
    reply: mpsc::Sender<Result<Value, String>>,
}

/// The server as the settings show it.
#[derive(Default, Clone)]
pub struct Status {
    pub port: Option<u16>,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct AiServer {
    jobs: Arc<Mutex<Vec<Job>>>,
    status: Arc<Mutex<Status>>,
    stop: Option<Arc<AtomicBool>>,
    /// What the setting was last frame (the server follows it).
    was_on: bool,
    /// Google Fonts families an assistant added: turned on when their download arrives.
    want_google: Vec<String>,
    /// When "Copied" was last shown in the settings.
    pub copied_at: Option<f64>,
}

/// The token in the server's address (64 hex digits, made once, readable by this user only).
pub fn token() -> String {
    static TOKEN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TOKEN.get_or_init(make_token).clone()
}

fn make_token() -> String {
    let path = crate::paths::data_dir().join("ai-token");
    if let Ok(t) = std::fs::read_to_string(&path) {
        let t = t.trim().to_string();
        if t.len() == 64 && t.chars().all(|c| c.is_ascii_hexdigit()) {
            return t;
        }
    }
    let mut bytes = [0u8; 32];
    let filled = std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut bytes)).is_ok();
    if !filled {
        // Windows: the time and this process's addresses, mixed (no /dev/urandom there).
        let seed = format!("{:?}{:?}{}", std::time::SystemTime::now(), &bytes as *const _, std::process::id());
        for (i, b) in seed.bytes().enumerate() {
            bytes[i % 32] = bytes[i % 32].wrapping_mul(31).wrapping_add(b).rotate_left(3);
        }
    }
    let t: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&path, &t);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    t
}

/// What "Copy Setup for Claude Desktop" puts on the clipboard: the entry for its
/// claude_desktop_config.json, which starts `YAFont --mcp` (this very program).
pub fn desktop_setup() -> String {
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "YA! Font".into());
    let setup = json!({"mcpServers": {"yafont": {"command": exe, "args": ["--mcp"]}}});
    serde_json::to_string_pretty(&setup).unwrap_or_default()
}

/// Where the running server writes its port, for `YAFont --mcp`.
fn port_file() -> PathBuf {
    crate::paths::data_dir().join("ai-server-port")
}

impl AiServer {
    pub fn status(&self) -> Status {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// The address assistants connect to, while the server runs.
    pub fn address(&self) -> Option<String> {
        self.status().port.map(|p| format!("http://127.0.0.1:{p}/mcp/{}", token()))
    }

    fn start(&mut self, ctx: &eframe::egui::Context) {
        if self.stop.is_some() {
            return;
        }
        let mut bound = None;
        let mut last_err = String::new();
        for port in crate::mechanics::AI_PORT..crate::mechanics::AI_PORT + 10 {
            match TcpListener::bind(("127.0.0.1", port)) {
                Ok(l) => {
                    bound = Some((l, port));
                    break;
                }
                Err(e) => last_err = e.to_string(),
            }
        }
        let Some((listener, port)) = bound else {
            if let Ok(mut s) = self.status.lock() {
                *s = Status { port: None, error: Some(last_err) };
            }
            return;
        };
        let _ = listener.set_nonblocking(true);
        let _ = std::fs::create_dir_all(crate::paths::data_dir());
        let _ = std::fs::write(port_file(), port.to_string());
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = Some(stop.clone());
        if let Ok(mut s) = self.status.lock() {
            *s = Status { port: Some(port), error: None };
        }
        let (jobs, ctx, tok) = (self.jobs.clone(), ctx.clone(), token());
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let (jobs, ctx, tok) = (jobs.clone(), ctx.clone(), tok.clone());
                        std::thread::spawn(move || handle(stream, &jobs, &ctx, port, &tok));
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(50)),
                    Err(_) => std::thread::sleep(Duration::from_millis(200)),
                }
            }
        });
    }

    fn stop(&mut self) {
        let port = self.status().port;
        if let Ok(mut s) = self.status.lock() {
            *s = Status::default();
        }
        let Some(flag) = self.stop.take() else { return };
        flag.store(true, Ordering::Relaxed);
        // Only this server's own note: another YA! Font (a second copy, the automatic checks'
        // pictures) leaves the running one's alone.
        let noted: Option<u16> = std::fs::read_to_string(port_file()).ok().and_then(|t| t.trim().parse().ok());
        if port.is_some() && noted == port {
            let _ = std::fs::remove_file(port_file());
        }
    }
}

// -------------------------------------------------------------------------------------------------
// HTTP (Streamable HTTP: one JSON-RPC message or a batch per POST, a JSON answer)

fn respond(s: &mut TcpStream, code: u16, reason: &str, extra: &[(&str, String)], body: &str) {
    let mut head = format!("HTTP/1.1 {code} {reason}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n", body.len());
    if !body.is_empty() {
        head.push_str("Content-Type: application/json\r\n");
    }
    for (k, v) in extra {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(body.as_bytes());
    let _ = s.flush();
}

fn handle(mut s: TcpStream, jobs: &Arc<Mutex<Vec<Job>>>, ctx: &eframe::egui::Context, port: u16, token: &str) {
    let _ = s.set_nonblocking(false);
    let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
    let Ok(clone) = s.try_clone() else { return };
    let mut reader = BufReader::new(clone);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let mut parts = line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
    let mut headers: Vec<(String, String)> = Vec::new();
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h).is_err() || h == "\r\n" || h == "\n" || h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
        }
    }
    let header = |name: &str| headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone());
    // The whole request is read before answering, even one that is refused: a connection closed
    // with unread bytes in it is reset, and the client would see that instead of the answer.
    let len: usize = header("content-length").and_then(|l| l.parse().ok()).unwrap_or(0);
    if len > 1 << 20 {
        let _ = std::io::copy(&mut (&mut reader).take(len.min(8 << 20) as u64), &mut std::io::sink());
        respond(&mut s, 413, "Payload Too Large", &[], "");
        return;
    }
    let mut body = vec![0u8; len];
    if reader.read_exact(&mut body).is_err() {
        return;
    }
    // Only this computer, by its own name for itself: a web page's request (another Origin) or a
    // host name pointed here (DNS rebinding) is refused.
    let host_ok = header("host").is_some_and(|h| [format!("127.0.0.1:{port}"), format!("localhost:{port}"), format!("[::1]:{port}")].contains(&h));
    let origin_ok = header("origin").is_none_or(|o| o == "null" || ["http://127.0.0.1", "http://localhost", "http://[::1]"].iter().any(|p| o.starts_with(p)));
    if !host_ok || !origin_ok {
        respond(&mut s, 403, "Forbidden", &[], "");
        return;
    }
    let path = target.split('?').next().unwrap_or("");
    if path != format!("/mcp/{token}") {
        respond(&mut s, 404, "Not Found", &[], "");
        return;
    }
    match method.as_str() {
        "POST" => {}
        "DELETE" => {
            respond(&mut s, 200, "OK", &[], "");
            return;
        }
        // No stream of messages from YA! Font's side (it never asks the assistant anything).
        _ => {
            respond(&mut s, 405, "Method Not Allowed", &[("Allow", "POST, DELETE".into())], "");
            return;
        }
    }
    let Ok(msg) = serde_json::from_slice::<Value>(&body) else {
        let err = json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "Parse error"}});
        respond(&mut s, 400, "Bad Request", &[], &err.to_string());
        return;
    };
    let (batch, msgs) = match msg {
        Value::Array(a) => (true, a),
        m => (false, vec![m]),
    };
    let mut answers = Vec::new();
    let mut initialized = false;
    for m in msgs {
        // Notifications (no id) and answers to questions (YA! Font asks none) get no answer.
        let Some(id) = m.get("id").cloned() else { continue };
        if m.get("method").is_none() && (m.get("result").is_some() || m.get("error").is_some()) {
            continue;
        }
        let method = m.get("method").and_then(|x| x.as_str()).unwrap_or("");
        initialized |= method == "initialize";
        let params = m.get("params").cloned().unwrap_or(json!({}));
        answers.push(match answer(method, &params, jobs, ctx) {
            Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
            Err((code, message)) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}),
        });
    }
    if answers.is_empty() {
        respond(&mut s, 202, "Accepted", &[], "");
        return;
    }
    let body = if batch { Value::Array(answers).to_string() } else { answers.remove(0).to_string() };
    let extra: Vec<(&str, String)> = if initialized { vec![("Mcp-Session-Id", format!("{:016x}", fnv(token)))] } else { Vec::new() };
    respond(&mut s, 200, "OK", &extra, &body);
}

/// Protocol versions YA! Font speaks (the client's is used when it's one of them).
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

fn answer(method: &str, params: &Value, jobs: &Arc<Mutex<Vec<Job>>>, ctx: &eframe::egui::Context) -> Result<Value, (i64, String)> {
    match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(|v| v.as_str()).unwrap_or("");
            let version = VERSIONS.iter().find(|v| **v == asked).copied().unwrap_or(VERSIONS[1]);
            Ok(json!({
                "protocolVersion": version,
                "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": {"name": "yafont", "title": "YA! Font", "version": env!("CARGO_PKG_VERSION")},
                "instructions": "YA! Font manages the person's fonts. Find fonts with search_fonts (each result has a ref other tools take), read one with get_font_info, turn fonts on or off with activate_fonts / deactivate_fonts, and use one in the text selected in the person's design app with apply_font_to_selection (list_apps says which app that is). Google Fonts: search_google_fonts and add_google_font."
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools()})),
        "resources/list" => Ok(json!({"resources": []})),
        "prompts/list" => Ok(json!({"prompts": []})),
        "tools/call" => {
            let name = params.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string();
            if !tools().iter().any(|t| t["name"] == name) {
                return Err((-32602, format!("Unknown tool: {name}")));
            }
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            let (tx, rx) = mpsc::channel();
            if let Ok(mut j) = jobs.lock() {
                j.push(Job { tool: name, args, reply: tx });
            }
            ctx.request_repaint();
            let result = rx.recv_timeout(Duration::from_secs(30)).unwrap_or_else(|_| Err("YA! Font didn't answer in time.".into()));
            Ok(match result {
                Ok(v) => {
                    let mut r = json!({"content": [{"type": "text", "text": v.to_string()}], "isError": false});
                    if v.is_object() {
                        r["structuredContent"] = v;
                    }
                    r
                }
                Err(e) => json!({"content": [{"type": "text", "text": e}], "isError": true}),
            })
        }
        _ => Err((-32601, format!("Method not found: {method}"))),
    }
}

fn refs_schema() -> Value {
    json!({"type": "array", "items": {"type": "string"}, "maxItems": 500, "description": "Font refs from search_fonts or list_active_fonts."})
}

/// The tools, with what they do and take, each marked with the MCP annotations: whether it only
/// reads (`readOnlyHint`), that none deletes anything (`destructiveHint` false) and whether it
/// reaches outside this computer (`openWorldHint`, the Google Fonts ones).
fn tools() -> Vec<Value> {
    let mut list = tool_list();
    for t in list.iter_mut() {
        let name = t["name"].as_str().unwrap_or("");
        let read_only = matches!(name, "search_fonts" | "get_font_info" | "list_categories" | "list_active_fonts" | "list_libraries" | "list_apps" | "search_google_fonts" | "find_alternatives");
        // The two Google Fonts tools reach Google's servers.
        let open_world = name.contains("google");
        t["annotations"] = json!({"readOnlyHint": read_only, "destructiveHint": false, "openWorldHint": open_world});
    }
    list
}

fn tool_list() -> Vec<Value> {
    vec![
        json!({"name": "search_fonts", "description": "Search the fonts YA! Font shows (the computer's, the person's libraries and folders, Google Fonts and Adobe Fonts downloaded) by name, category, activation, favourite or monospace. Each result has a ref, which other tools take. Returns metadata only, never font files.",
            "inputSchema": {"type": "object", "properties": {
                "query": {"type": "string", "maxLength": 100, "description": "Text to match against family and style names. Empty matches all."},
                "activated": {"type": "boolean", "description": "Only fonts that are on (true) or off (false)."},
                "favorite": {"type": "boolean"},
                "monospaced": {"type": "boolean"},
                "category": {"type": "string", "description": "A category id from list_categories, like serif, sans, slab, script, blackletter, display, symbol or other."},
                "library": {"type": "string", "maxLength": 200, "description": "Only fonts in the library or folder of this name."},
                "limit": {"type": "integer", "minimum": 1, "maximum": 200, "description": "Results per page; default 30."},
                "offset": {"type": "integer", "minimum": 0, "description": "Matches to skip, to read the next page."}},
                "additionalProperties": false}}),
        json!({"name": "get_font_info", "description": "Everything YA! Font knows about one font: names, version, designer, foundry, license and its link, copyright, the embedding the font allows, the writing systems it covers, its category, weight and width, variable axes, OpenType features, glyph count, format, where it comes from and whether it is on or a favourite.",
            "inputSchema": {"type": "object", "properties": {"font_ref": {"type": "string"}}, "required": ["font_ref"], "additionalProperties": false}}),
        json!({"name": "list_categories", "description": "The categories fonts are sorted into, each with the id search_fonts takes.",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false}}),
        json!({"name": "list_active_fonts", "description": "The fonts YA! Font has turned on now (apart from the system's own, which are always on): kept on, on until YA! Font quits, or on for a design app. Pages with limit and offset.",
            "inputSchema": {"type": "object", "properties": {
                "limit": {"type": "integer", "minimum": 1, "maximum": 200}, "offset": {"type": "integer", "minimum": 0}}, "additionalProperties": false}}),
        json!({"name": "list_libraries", "description": "The person's YA! Font libraries (.yfl files) and folders, with their lists and how many families each holds.",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false}}),
        json!({"name": "list_apps", "description": "The design and office apps YA! Font works with on this computer, which are open, and the one apply_font_to_selection uses now (the last one in front).",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false}}),
        json!({"name": "activate_fonts", "description": "Turns fonts on, by ref. permanent true (the default) keeps them on across restarts, as Activate does; false keeps them on until YA! Font quits.",
            "inputSchema": {"type": "object", "properties": {"font_refs": refs_schema(), "permanent": {"type": "boolean"}}, "required": ["font_refs"], "additionalProperties": false}}),
        json!({"name": "deactivate_fonts", "description": "Turns fonts off, by ref, as Deactivate does. The system's own fonts stay on.",
            "inputSchema": {"type": "object", "properties": {"font_refs": refs_schema()}, "required": ["font_refs"], "additionalProperties": false}}),
        json!({"name": "set_favorite", "description": "Marks or unmarks fonts' families as favourites, by ref. Reversible: call again with favorite false to undo.",
            "inputSchema": {"type": "object", "properties": {"font_refs": refs_schema(), "favorite": {"type": "boolean"}}, "required": ["font_refs", "favorite"], "additionalProperties": false}}),
        json!({"name": "apply_font_to_selection", "description": "Uses a font in the text selected in a design or office app, as clicking the font in YA! Font does: the font is turned on and set on the selection. app is a name from list_apps; without it, the app last in front. YA! Font shows how it went in its window.",
            "inputSchema": {"type": "object", "properties": {"font_ref": {"type": "string"}, "app": {"type": "string", "maxLength": 100}}, "required": ["font_ref"], "additionalProperties": false}}),
        json!({"name": "search_google_fonts", "description": "Searches Google Fonts' catalogue (all of it, not only what is on this computer) by name or category (Sans Serif, Serif, Display, Handwriting, Monospace), most popular first. Each family says whether it is on this computer.",
            "inputSchema": {"type": "object", "properties": {
                "query": {"type": "string", "maxLength": 100}, "category": {"type": "string", "maxLength": 40},
                "limit": {"type": "integer", "minimum": 1, "maximum": 200}, "offset": {"type": "integer", "minimum": 0}}, "additionalProperties": false}}),
        json!({"name": "add_google_font", "description": "Downloads a Google Fonts family by name into YA! Font and turns it on when it arrives.",
            "inputSchema": {"type": "object", "properties": {"family": {"type": "string", "maxLength": 100}}, "required": ["family"], "additionalProperties": false}}),
        json!({"name": "find_alternatives", "description": "Fonts that could stand in for a font: other families of the same category, similar weight, width and slant, the same monospacing. Ranked, not a visual match.",
            "inputSchema": {"type": "object", "properties": {"font_ref": {"type": "string"}, "limit": {"type": "integer", "minimum": 1, "maximum": 50}}, "required": ["font_ref"], "additionalProperties": false}}),
    ]
}

// -------------------------------------------------------------------------------------------------
// `YAFont --mcp`: the same server over standard input and output.

/// Passes each JSON-RPC line from standard input to the running YA! Font's server and writes its
/// answer as one line; when YA! Font isn't open (or its server is off) every request is answered
/// with that, so the assistant can say so.
pub fn stdio_bridge() {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match forward(&line) {
            Ok(body) => body,
            Err(msg) => serde_json::from_str::<Value>(&line).ok().and_then(|m| m.get("id").cloned()).map(|id| json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": msg}}).to_string()),
        };
        if let Some(r) = reply {
            let _ = writeln!(out, "{}", r.replace('\n', " "));
            let _ = out.flush();
        }
    }
}

fn forward(body: &str) -> Result<Option<String>, String> {
    let off = "YA! Font isn't open, or \"Allow AI assistants to use YA! Font\" is off in its settings (General).".to_string();
    let port: u16 = std::fs::read_to_string(port_file()).ok().and_then(|p| p.trim().parse().ok()).ok_or_else(|| off.clone())?;
    let mut s = TcpStream::connect(("127.0.0.1", port)).map_err(|_| off.clone())?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(40)));
    let req = format!(
        "POST /mcp/{} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        token(),
        body.len()
    );
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut resp = Vec::new();
    s.read_to_end(&mut resp).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&resp);
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let code: u16 = head.split_whitespace().nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
    match code {
        202 => Ok(None),
        200 | 400 => Ok(Some(body.to_string())),
        _ => Err(format!("YA! Font answered {code}.")),
    }
}

// -------------------------------------------------------------------------------------------------
// The tools, on YA! Font's thread.

fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

fn class_id(c: crate::fonts::Class) -> &'static str {
    use crate::fonts::Class::*;
    match c {
        Serif => "serif",
        Sans => "sans",
        Slab => "slab",
        Script => "script",
        Blackletter => "blackletter",
        Display => "display",
        Symbol => "symbol",
        Other => "other",
    }
}

fn source_id(s: crate::fonts::Source) -> &'static str {
    use crate::fonts::Source::*;
    match s {
        System => "system",
        Computer => "computer",
        User => "user",
        Library => "library",
        Google => "google_fonts",
        Adobe => "adobe_fonts",
    }
}

fn page(args: &Value) -> (usize, usize) {
    let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(30).clamp(1, 200) as usize;
    let offset = args.get("offset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    (limit, offset)
}

impl App {
    /// Each frame: the server follows the setting, and the assistants' tools run here.
    pub(crate) fn ai_tick(&mut self, ctx: &eframe::egui::Context) {
        let on = self.settings.ai_assistants;
        if on != self.ai.was_on {
            self.ai.was_on = on;
            if on {
                self.ai.start(ctx);
            } else {
                self.ai.stop();
            }
        }
        let jobs: Vec<Job> = self.ai.jobs.lock().map(|mut j| std::mem::take(&mut *j)).unwrap_or_default();
        for job in jobs {
            let r = self.ai_call(&job.tool, &job.args);
            let _ = job.reply.send(r);
        }
        // Google Fonts families an assistant added: on as soon as they are in the library.
        if !self.ai.want_google.is_empty() {
            let wanted = std::mem::take(&mut self.ai.want_google);
            for name in wanted {
                let files: Vec<PathBuf> = self
                    .lib
                    .families
                    .iter()
                    .filter(|f| f.source == crate::fonts::Source::Google && f.name.eq_ignore_ascii_case(&name))
                    .flat_map(|f| f.faces.iter().map(|&i| self.lib.files[self.lib.faces[i].file].path.clone()))
                    .collect();
                if files.is_empty() {
                    // Still on its way (a failed download is given up: asking again tries again).
                    let failed = self.gf.shared.lock().map(|s| s.downloads.get(&name) == Some(&crate::gfonts::Dl::Failed)).unwrap_or(false);
                    if !failed {
                        self.ai.want_google.push(name);
                    }
                } else {
                    self.run_menu_action(crate::menus::MenuAction::Activate(files));
                }
            }
        }
    }

    /// Settings › Automation › AI Assistants, with the other apps: "Allow AI assistants to use YA!
    /// Font", how they connect, the MCP server's address with "Copy Address", and the setup for
    /// Claude Desktop.
    pub(crate) fn ai_settings(&mut self, ui: &mut eframe::egui::Ui) {
        use crate::i18n::{tr, K};
        use eframe::egui::RichText;
        let pal = self.pal;
        let lang = self.settings.lang;
        let t = move |k: K| tr(lang, k);
        ui.label(RichText::new(t(K::AiAssistants)).strong().color(pal.ink));
        ui.add_space(2.0);
        crate::oslook::check(ui, &mut self.settings.ai_assistants, t(K::AllowAi));
        ui.add(eframe::egui::Label::new(RichText::new(t(K::AiLocalServer)).size(12.0).color(pal.muted)).wrap());
        if !self.settings.ai_assistants {
            return;
        }
        ui.add_space(4.0);
        let now = ui.input(|i| i.time);
        match (self.ai.address(), self.ai.status().error) {
            (Some(address), _) => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(t(K::McpServer)).color(pal.ink));
                    let shown: String = address.chars().take(38).collect();
                    ui.label(RichText::new(format!("{shown}…")).monospace().color(pal.muted)).on_hover_text(&address);
                });
                ui.horizontal(|ui| {
                    if ui.button(t(K::CopyAddress)).clicked() {
                        ui.ctx().copy_text(address.clone());
                        self.ai.copied_at = Some(now);
                    }
                    if ui.button(t(K::CopySetup)).clicked() {
                        ui.ctx().copy_text(desktop_setup());
                        self.ai.copied_at = Some(now);
                    }
                    if self.ai.copied_at.is_some_and(|at| now - at < 2.0) {
                        ui.label(RichText::new(t(K::CopiedNote)).color(pal.accent));
                        ui.ctx().request_repaint_after(Duration::from_millis(300));
                    }
                });
            }
            (None, Some(_)) => {
                ui.label(RichText::new(t(K::McpCouldNotStart)).size(12.0).color(pal.warn));
            }
            (None, None) => {
                ui.label(RichText::new(t(K::McpNotRunning)).size(12.0).color(pal.muted));
                // Turned on just now: it starts on the next pass.
                ui.ctx().request_repaint_after(Duration::from_millis(200));
            }
        }
    }

    /// When YA! Font quits: the server's port file goes.
    pub(crate) fn ai_quit(&mut self) {
        self.ai.stop();
    }

    fn ai_ref(&self, face: usize) -> String {
        let f = &self.lib.faces[face];
        format!("{:012x}", fnv(&format!("{}#{}", self.lib.files[f.file].path.display(), f.index)) & 0xffff_ffff_ffff)
    }

    fn ai_face(&self, r: &str) -> Option<usize> {
        (0..self.lib.faces.len()).find(|&i| self.ai_ref(i) == r)
    }

    fn ai_faces(&self, args: &Value) -> Result<Vec<usize>, String> {
        let refs: Vec<String> = args.get("font_refs").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        if refs.is_empty() {
            return Err("Give font_refs (from search_fonts).".into());
        }
        let mut out = Vec::new();
        for r in &refs {
            out.push(self.ai_face(r).ok_or_else(|| format!("No font has the ref {r} (search again: refs change when a font file moves)."))?);
        }
        Ok(out)
    }

    fn ai_is_on(&self, face: usize) -> bool {
        let p = &self.lib.files[self.lib.faces[face].file].path;
        self.active.contains(p) || self.temp_active.contains(p) || self.auto_on_now(p)
    }

    fn ai_family_of(&self, face: usize) -> Option<usize> {
        self.lib.families.iter().position(|f| f.faces.contains(&face))
    }

    fn ai_summary(&self, face: usize) -> Value {
        let f = &self.lib.faces[face];
        let file = &self.lib.files[f.file];
        let fam = self.ai_family_of(face).map(|i| &self.lib.families[i]);
        let managed = matches!(file.source, crate::fonts::Source::Library | crate::fonts::Source::Google);
        json!({
            "ref": self.ai_ref(face),
            "family": f.family,
            "style": f.style,
            "category": fam.map(|x| class_id(x.class)).unwrap_or("other"),
            "weight": f.weight,
            "italic": f.italic,
            "monospaced": f.monospaced,
            "source": source_id(file.source),
            "active": !managed || self.ai_is_on(face),
            "favorite": fam.is_some_and(|x| self.favorites.contains(&x.name)),
        })
    }

    fn ai_call(&mut self, tool: &str, args: &Value) -> Result<Value, String> {
        match tool {
            "search_fonts" => {
                let q = args.get("query").and_then(|v| v.as_str()).unwrap_or("").trim().to_lowercase();
                let activated = args.get("activated").and_then(|v| v.as_bool());
                let favorite = args.get("favorite").and_then(|v| v.as_bool());
                let mono = args.get("monospaced").and_then(|v| v.as_bool());
                let category = args.get("category").and_then(|v| v.as_str()).map(|c| c.trim().to_lowercase());
                let library = args.get("library").and_then(|v| v.as_str()).map(|l| l.trim().to_lowercase());
                let lib_index = match &library {
                    Some(name) => Some(self.libraries.iter().position(|l| l.name.to_lowercase() == *name).ok_or_else(|| format!("No library or folder is called {name} (list_libraries names them)."))?),
                    None => None,
                };
                let (limit, offset) = page(args);
                let mut found = Vec::new();
                for (fi, fam) in self.lib.families.iter().enumerate() {
                    if !self.settings.source_enabled(fam.source) {
                        continue;
                    }
                    if category.as_deref().is_some_and(|c| c != class_id(fam.class)) || lib_index.is_some_and(|l| !fam.libs.contains(&l)) {
                        continue;
                    }
                    if favorite.is_some_and(|want| self.favorites.contains(&fam.name) != want) || mono.is_some_and(|want| fam.monospaced != want) {
                        continue;
                    }
                    for &face in &fam.faces {
                        let f = &self.lib.faces[face];
                        if !q.is_empty() && !format!("{} {}", f.family, f.style).to_lowercase().contains(&q) && !fam.name.to_lowercase().contains(&q) {
                            continue;
                        }
                        if let Some(want) = activated {
                            let managed = matches!(self.lib.files[f.file].source, crate::fonts::Source::Library | crate::fonts::Source::Google);
                            if (!managed || self.ai_is_on(face)) != want {
                                continue;
                            }
                        }
                        found.push((fi, face));
                    }
                }
                let total = found.len();
                let fonts: Vec<Value> = found.into_iter().skip(offset).take(limit).map(|(_, face)| self.ai_summary(face)).collect();
                Ok(json!({"total": total, "offset": offset, "fonts": fonts}))
            }
            "get_font_info" => {
                let r = args.get("font_ref").and_then(|v| v.as_str()).unwrap_or("");
                let face = self.ai_face(r).ok_or_else(|| format!("No font has the ref {r}."))?;
                Ok(self.ai_info(face))
            }
            "list_categories" => Ok(json!({"categories": [
                {"id": "serif", "name": "Serif"}, {"id": "sans", "name": "Sans Serif"}, {"id": "slab", "name": "Slab Serif"},
                {"id": "script", "name": "Script"}, {"id": "blackletter", "name": "Blackletter"}, {"id": "display", "name": "Display"},
                {"id": "symbol", "name": "Symbol"}, {"id": "other", "name": "Other scripts (not Latin text)"}],
                "note": "Monospaced fonts are any category with monospaced true (search_fonts takes monospaced)."})),
            "list_active_fonts" => {
                let (limit, offset) = page(args);
                let on: Vec<usize> = (0..self.lib.faces.len())
                    .filter(|&i| matches!(self.lib.files[self.lib.faces[i].file].source, crate::fonts::Source::Library | crate::fonts::Source::Google) && self.ai_is_on(i))
                    .collect();
                let temp = on.iter().filter(|&&i| self.temp_active.contains(&self.lib.files[self.lib.faces[i].file].path)).count();
                let fonts: Vec<Value> = on.iter().skip(offset).take(limit).map(|&i| self.ai_summary(i)).collect();
                Ok(json!({"total": on.len(), "until_yafont_quits": temp, "offset": offset, "fonts": fonts}))
            }
            "list_libraries" => {
                let libs: Vec<Value> = self
                    .libraries
                    .iter()
                    .enumerate()
                    .map(|(i, l)| {
                        let families = self.lib.families.iter().filter(|f| f.libs.contains(&i)).count();
                        json!({"name": l.name, "kind": if l.kind == crate::libs::LibKind::Fcl { "library" } else { "folder" }, "families": families,
                               "lists": l.sets.iter().map(|s| s.name.clone()).collect::<Vec<_>>()})
                    })
                    .collect();
                Ok(json!({"libraries": libs}))
            }
            "list_apps" => {
                let target = self.target_app().map(|i| self.autoact.apps[i].def_name());
                let mut apps: Vec<Value> = Vec::new();
                for (name, open, sets) in self.apps_for_assistants() {
                    // The same app can be installed in two versions (GIMP 2 and 3): listed once.
                    if let Some(seen) = apps.iter_mut().find(|a| a["name"] == name) {
                        seen["open"] = json!(seen["open"].as_bool().unwrap_or(false) || open);
                        continue;
                    }
                    apps.push(json!({"name": name, "open": open, "sets_selected_text_font": sets}));
                }
                Ok(json!({"target": target, "apps": apps,
                    "note": "target is the app apply_font_to_selection uses without an app: the one last in front. Where sets_selected_text_font is false, YA! Font turns the font on and the person picks it in the app."}))
            }
            "activate_fonts" => {
                let faces = self.ai_faces(args)?;
                let files = self.ai_files(&faces);
                let permanent = args.get("permanent").and_then(|v| v.as_bool()).unwrap_or(true);
                let n = files.len();
                self.run_menu_action(if permanent { crate::menus::MenuAction::Activate(files) } else { crate::menus::MenuAction::ActivateTemp(files) });
                Ok(json!({"turned_on": n, "permanent": permanent}))
            }
            "deactivate_fonts" => {
                let faces = self.ai_faces(args)?;
                let files = self.ai_files(&faces);
                let n = files.len();
                self.run_menu_action(crate::menus::MenuAction::Deactivate(files));
                Ok(json!({"turned_off": n, "note": "The system's own fonts aren't turned off from YA! Font."}))
            }
            "set_favorite" => {
                let faces = self.ai_faces(args)?;
                let on = args.get("favorite").and_then(|v| v.as_bool()).unwrap_or(true);
                let mut families: Vec<String> = faces.iter().map(|&f| self.ai_family_of(f).map(|i| self.lib.families[i].name.clone()).unwrap_or_else(|| self.lib.faces[f].family.clone())).collect();
                families.sort();
                families.dedup();
                for name in &families {
                    self.run_menu_action(crate::menus::MenuAction::Favorite(name.clone(), on));
                }
                Ok(json!({"families": families, "favorite": on}))
            }
            "apply_font_to_selection" => {
                let r = args.get("font_ref").and_then(|v| v.as_str()).unwrap_or("");
                let face = self.ai_face(r).ok_or_else(|| format!("No font has the ref {r}."))?;
                let facts = self.apps_for_assistants();
                let app = match args.get("app").and_then(|v| v.as_str()).map(|a| a.trim().to_lowercase()).filter(|a| !a.is_empty()) {
                    Some(asked) => {
                        let named = |exact: bool| facts.iter().enumerate().filter(|(_, (n, _, _))| if exact { n.to_lowercase() == asked } else { n.to_lowercase().contains(&asked) }).map(|(i, f)| (i, f.1)).collect::<Vec<_>>();
                        let mut hits = named(true);
                        if hits.is_empty() {
                            hits = named(false);
                        }
                        if hits.is_empty() {
                            return Err(format!("YA! Font doesn't work with an app called {asked} on this computer (list_apps names them)."));
                        }
                        let open = hits.iter().find(|(_, open)| *open).map(|(i, _)| *i);
                        Some(open.ok_or_else(|| format!("{} isn't open (or is switched off in YA! Font's Auto Activation settings).", facts[hits[0].0].0))?)
                    }
                    None => self.target_app(),
                }
                .ok_or("No design app to use it in: open the document in the app and select the text there first (list_apps names the apps).")?;
                if crate::autoact::applying_now() {
                    return Err("YA! Font is still setting the previous font; try again in a moment.".into());
                }
                let (name, sets) = (facts[app].0, facts[app].2);
                self.apply_to_app(app, face);
                let f = &self.lib.faces[face];
                let note = if sets {
                    "YA! Font brings the app forward and sets the font on its selected text, as a click on the font does; its window says how it went."
                } else {
                    "This app doesn't take a font from YA! Font: the font is turned on, and the person picks it in the app's own font list."
                };
                Ok(json!({"app": name, "font": format!("{} {}", f.family, f.style), "sets_selected_text_font": sets, "note": note}))
            }
            "search_google_fonts" => {
                let list = self.gf.shared.lock().map(|s| s.list.clone()).unwrap_or(None);
                let families = match list {
                    Some(Ok(l)) => l,
                    Some(Err(e)) => {
                        crate::gfonts::start_list(&self.gf.shared);
                        return Err(format!("Google Fonts' catalogue couldn't be read ({e}); YA! Font is trying again."));
                    }
                    None => {
                        crate::gfonts::start_list(&self.gf.shared);
                        return Ok(json!({"status": "loading", "note": "YA! Font is fetching Google Fonts' catalogue: ask again in a few seconds."}));
                    }
                };
                let q = args.get("query").and_then(|v| v.as_str()).unwrap_or("").trim().to_lowercase();
                let cat = args.get("category").and_then(|v| v.as_str()).map(|c| c.trim().to_lowercase().replace(['_', '-'], " "));
                let (limit, offset) = page(args);
                let hits: Vec<&crate::gfonts::GFamily> = families
                    .iter()
                    .filter(|f| q.is_empty() || f.name.to_lowercase().contains(&q))
                    .filter(|f| cat.as_deref().is_none_or(|c| f.category.to_lowercase().replace(['_', '-'], " ") == c))
                    .collect();
                let out: Vec<Value> = hits.iter().skip(offset).take(limit).map(|f| json!({"family": f.name, "category": f.category, "styles": f.styles.len(), "on_this_computer": crate::gfonts::is_downloaded(&f.name)})).collect();
                Ok(json!({"total": hits.len(), "offset": offset, "families": out}))
            }
            "add_google_font" => {
                let name = args.get("family").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                let list = self.gf.shared.lock().map(|s| s.list.clone()).unwrap_or(None);
                let Some(Ok(families)) = list else {
                    crate::gfonts::start_list(&self.gf.shared);
                    return Ok(json!({"status": "loading", "note": "YA! Font is fetching Google Fonts' catalogue: ask again in a few seconds."}));
                };
                let fam = families.iter().find(|f| f.name.eq_ignore_ascii_case(&name)).ok_or_else(|| format!("Google Fonts has no family called {name} (search_google_fonts finds names)."))?;
                let here = crate::gfonts::is_downloaded(&fam.name);
                let busy = self.gf.shared.lock().map(|s| s.downloads.get(&fam.name) == Some(&crate::gfonts::Dl::Busy)).unwrap_or(false);
                if !here && !busy {
                    crate::gfonts::start_download(&self.gf.shared, fam.clone());
                }
                if !self.ai.want_google.contains(&fam.name) {
                    self.ai.want_google.push(fam.name.clone());
                }
                Ok(if here {
                    json!({"family": fam.name, "status": "on_this_computer", "note": "It was already downloaded; YA! Font turns it on now."})
                } else {
                    json!({"family": fam.name, "status": "downloading", "note": "It turns on as soon as it has arrived; search_fonts lists it then."})
                })
            }
            "find_alternatives" => {
                let r = args.get("font_ref").and_then(|v| v.as_str()).unwrap_or("");
                let face = self.ai_face(r).ok_or_else(|| format!("No font has the ref {r}."))?;
                let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(10).clamp(1, 50) as usize;
                let me = &self.lib.faces[face];
                let my_fam = self.ai_family_of(face);
                let my_class = my_fam.map(|i| self.lib.families[i].class);
                let width = |i: usize| {
                    let f = &self.lib.faces[i];
                    ttf_parser::Face::parse(&self.lib.files[f.file].data, f.index).map(|t| t.width().to_number() as i32).unwrap_or(5)
                };
                let my_width = width(face);
                let mut best: Vec<(i32, usize)> = Vec::new();
                for (fi, fam) in self.lib.families.iter().enumerate() {
                    if Some(fi) == my_fam || Some(fam.class) != my_class || fam.monospaced != me.monospaced || !self.settings.source_enabled(fam.source) {
                        continue;
                    }
                    let score = |i: usize| {
                        let f = &self.lib.faces[i];
                        (f.weight as i32 - me.weight as i32).abs() + if f.italic != me.italic { 400 } else { 0 }
                    };
                    if let Some(&i) = fam.faces.iter().min_by_key(|&&i| score(i)) {
                        best.push((score(i) + (width(i) - my_width).abs() * 60, i));
                    }
                }
                best.sort();
                let fonts: Vec<Value> = best.into_iter().take(limit).map(|(_, i)| self.ai_summary(i)).collect();
                Ok(json!({"for": format!("{} {}", me.family, me.style), "alternatives": fonts}))
            }
            _ => Err(format!("Unknown tool: {tool}")),
        }
    }

    fn ai_files(&self, faces: &[usize]) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = faces
            .iter()
            .filter(|&&f| matches!(self.lib.files[self.lib.faces[f].file].source, crate::fonts::Source::Library | crate::fonts::Source::Google))
            .map(|&f| self.lib.files[self.lib.faces[f].file].path.clone())
            .collect();
        v.sort();
        v.dedup();
        v
    }

    fn ai_info(&self, face: usize) -> Value {
        use ttf_parser::name_id;
        let f = &self.lib.faces[face];
        let file = &self.lib.files[f.file];
        let mut info = self.ai_summary(face);
        info["format"] = json!(crate::fonts::format_label(&file.data, f.index));
        info["file_name"] = json!(file.path.file_name().map(|n| n.to_string_lossy().to_string()));
        info["glyphs"] = json!(f.glyphs);
        if let Some(fi) = self.ai_family_of(face) {
            let fam = &self.lib.families[fi];
            info["family_styles"] = json!(fam.faces.iter().map(|&i| self.lib.faces[i].style.clone()).collect::<Vec<_>>());
            info["libraries"] = json!(fam.libs.iter().filter_map(|&l| self.libraries.get(l).map(|x| x.name.clone())).collect::<Vec<_>>());
        }
        let Ok(t) = ttf_parser::Face::parse(&file.data, f.index) else { return info };
        let name = |id: u16| t.names().into_iter().filter(|n| n.name_id == id).find_map(|n| n.to_string()).filter(|s| !s.trim().is_empty());
        for (key, id) in [
            ("full_name", name_id::FULL_NAME),
            ("postscript_name", name_id::POST_SCRIPT_NAME),
            ("version", name_id::VERSION),
            ("designer", name_id::DESIGNER),
            ("foundry", name_id::MANUFACTURER),
            ("designer_url", name_id::DESIGNER_URL),
            ("vendor_url", name_id::VENDOR_URL),
            ("license", name_id::LICENSE),
            ("license_url", name_id::LICENSE_URL),
            ("copyright", name_id::COPYRIGHT_NOTICE),
            ("trademark", name_id::TRADEMARK),
            ("description", name_id::DESCRIPTION),
        ] {
            if let Some(v) = name(id) {
                let v: String = v.chars().take(600).collect();
                info[key] = json!(v);
            }
        }
        info["width_class"] = json!(t.width().to_number());
        info["embedding"] = json!(match t.permissions() {
            Some(ttf_parser::Permissions::Installable) => "installable",
            Some(ttf_parser::Permissions::Restricted) => "restricted (no embedding)",
            Some(ttf_parser::Permissions::PreviewAndPrint) => "preview and print",
            Some(ttf_parser::Permissions::Editable) => "editable",
            None => "not stated",
        });
        let axes: Vec<Value> = t.variation_axes().into_iter().map(|a| json!({"tag": String::from_utf8_lossy(&a.tag.to_bytes()), "min": a.min_value, "default": a.def_value, "max": a.max_value})).collect();
        if !axes.is_empty() {
            info["variable_axes"] = json!(axes);
        }
        let mut features: Vec<String> = Vec::new();
        for table in [t.tables().gsub, t.tables().gpos].into_iter().flatten() {
            for i in 0..table.features.len() {
                if let Some(feat) = table.features.get(i) {
                    let tag = String::from_utf8_lossy(&feat.tag.to_bytes()).to_string();
                    if !features.contains(&tag) {
                        features.push(tag);
                    }
                }
            }
        }
        features.sort();
        info["opentype_features"] = json!(features);
        let scripts: Vec<&str> = [
            ("Latin", 'a'), ("Latin Extended", 'ő'), ("Greek", 'α'), ("Cyrillic", 'ж'), ("Arabic", 'ب'), ("Hebrew", 'א'),
            ("Devanagari", 'क'), ("Thai", 'ก'), ("Chinese", '中'), ("Japanese kana", 'あ'), ("Korean Hangul", '한'),
        ]
        .into_iter()
        .filter(|(_, c)| t.glyph_index(*c).is_some())
        .map(|(n, _)| n)
        .collect();
        info["writing_systems"] = json!(scripts);
        info
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One server on a free port, with a stand-in for YA! Font's thread that answers every tool
    /// with its name and arguments.
    fn serve(token: &'static str) -> u16 {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let jobs: Arc<Mutex<Vec<Job>>> = Arc::default();
        let ctx = eframe::egui::Context::default();
        let worker = jobs.clone();
        std::thread::spawn(move || loop {
            for job in worker.lock().map(|mut j| std::mem::take(&mut *j)).unwrap_or_default() {
                let _ = job.reply.send(if job.tool == "get_font_info" { Err("No font has the ref x.".into()) } else { Ok(json!({"tool": job.tool, "args": job.args})) });
            }
            std::thread::sleep(Duration::from_millis(5));
        });
        std::thread::spawn(move || {
            for s in listener.incoming().flatten() {
                let (jobs, ctx) = (jobs.clone(), ctx.clone());
                std::thread::spawn(move || handle(s, &jobs, &ctx, port, token));
            }
        });
        port
    }

    /// Sends one request; returns the status code, the headers (lower-case) and the body.
    fn send(port: u16, path: &str, host: &str, origin: Option<&str>, method: &str, body: &str) -> (u16, String, String) {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let origin = origin.map(|o| format!("Origin: {o}\r\n")).unwrap_or_default();
        write!(s, "{method} {path} HTTP/1.1\r\nHost: {host}\r\n{origin}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        let (head, body) = out.split_once("\r\n\r\n").unwrap();
        let code = head.split_whitespace().nth(1).unwrap().parse().unwrap();
        (code, head.to_ascii_lowercase(), body.to_string())
    }

    const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn speaks_mcp_over_http() {
        let port = serve(TOKEN);
        let (path, host) = (format!("/mcp/{TOKEN}"), format!("127.0.0.1:{port}"));
        // initialize: the client's protocol version, the tools capability, a session id.
        let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#;
        let (code, head, body) = send(port, &path, &host, None, "POST", init);
        assert_eq!(code, 200);
        assert!(head.contains("mcp-session-id: "), "{head}");
        let v: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(v["result"]["serverInfo"]["name"], "yafont");
        assert!(v["result"]["capabilities"]["tools"].is_object());
        // A notification has no answer.
        let (code, _, body) = send(port, &path, &host, None, "POST", r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
        assert_eq!((code, body.as_str()), (202, ""));
        // The tools, each with its arguments and its annotations.
        let (_, _, body) = send(port, &path, &host, None, "POST", r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#);
        let v: Value = serde_json::from_str(&body).unwrap();
        let tools = v["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 13);
        for t in tools {
            assert!(t["inputSchema"]["type"] == "object" && t["description"].as_str().is_some_and(|d| d.len() > 20), "{t}");
            assert_eq!(t["annotations"]["destructiveHint"], false);
        }
        let ro = |n: &str| tools.iter().find(|t| t["name"] == n).unwrap()["annotations"]["readOnlyHint"].as_bool().unwrap();
        assert!(ro("search_fonts") && !ro("activate_fonts") && !ro("apply_font_to_selection"));
        // A tool runs on YA! Font's thread and comes back as text and as structured content.
        let call = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"search_fonts","arguments":{"query":"Georgia"}}}"#;
        let (_, _, body) = send(port, &path, &host, None, "POST", call);
        let v: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["id"], 3);
        assert_eq!(v["result"]["isError"], false);
        assert_eq!(v["result"]["structuredContent"]["args"]["query"], "Georgia");
        assert!(v["result"]["content"][0]["text"].as_str().unwrap().contains("Georgia"));
        // A tool's own failure is a result with isError; an unknown tool or method is a protocol error.
        let (_, _, body) = send(port, &path, &host, None, "POST", r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"get_font_info","arguments":{"font_ref":"x"}}}"#);
        let v: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["result"]["isError"], true);
        let (_, _, body) = send(port, &path, &host, None, "POST", r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"remove_fonts"}}"#);
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["error"]["code"], -32602);
        let (_, _, body) = send(port, &path, &host, None, "POST", r#"{"jsonrpc":"2.0","id":6,"method":"sampling/createMessage"}"#);
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["error"]["code"], -32601);
        // A batch gets a batch; bad JSON a parse error.
        let (_, _, body) = send(port, &path, &host, None, "POST", r#"[{"jsonrpc":"2.0","id":7,"method":"ping"},{"jsonrpc":"2.0","method":"notifications/cancelled"}]"#);
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap().as_array().map(Vec::len), Some(1));
        let (code, _, body) = send(port, &path, &host, None, "POST", "{not json");
        assert_eq!(code, 400);
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["error"]["code"], -32700);
        // No stream from YA! Font's side; closing a session is fine.
        assert_eq!(send(port, &path, &host, None, "GET", "").0, 405);
        assert_eq!(send(port, &path, &host, None, "DELETE", "").0, 200);
    }

    #[test]
    fn keeps_others_out() {
        let port = serve(TOKEN);
        let path = format!("/mcp/{TOKEN}");
        let ping = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
        let ok = format!("localhost:{port}");
        assert_eq!(send(port, &path, &ok, None, "POST", ping).0, 200);
        assert_eq!(send(port, &path, &ok, Some(&format!("http://localhost:{port}")), "POST", ping).0, 200);
        // Without the token, another name pointed at this computer, or a web page: refused.
        assert_eq!(send(port, "/mcp", &ok, None, "POST", ping).0, 404);
        assert_eq!(send(port, "/mcp/0000", &ok, None, "POST", ping).0, 404);
        assert_eq!(send(port, &path, &format!("evil.example:{port}"), None, "POST", ping).0, 403);
        assert_eq!(send(port, &path, &ok, Some("https://evil.example"), "POST", ping).0, 403);
        assert_eq!(send(port, &path, &format!("127.0.0.1:{}", port.wrapping_add(1)), None, "POST", ping).0, 403);
    }

    #[test]
    fn claude_desktop_setup_starts_this_program() {
        let v: Value = serde_json::from_str(&desktop_setup()).unwrap();
        assert_eq!(v["mcpServers"]["yafont"]["args"][0], "--mcp");
        assert!(v["mcpServers"]["yafont"]["command"].as_str().is_some_and(|c| !c.is_empty()));
    }
}
