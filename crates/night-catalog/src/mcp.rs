use night_icons::{categories, Catalog, Icon, Style};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
fn metadata(i: &Icon) -> Value {
    json!({"id":i.name,"category":i.category(),"tags":i.tags.split(';').collect::<Vec<_>>(),"since":i.since,"restricted":i.restricted()})
}
fn content(v: Value, error: bool) -> Value {
    json!({"content":[{"type":"text","text":v.to_string()}],"isError":error})
}
fn tool_list() -> Value {
    json!({"tools":[{"name":"find_icons","description":"Find symbol identifiers by name and keyword","inputSchema":{"type":"object","properties":{"query":{"type":"string"},"category":{"type":"string"},"limit":{"type":"integer","minimum":1,"maximum":500}},"additionalProperties":false}},{"name":"inspect_icon","description":"Symbol metadata and SVG for unrestricted symbols","inputSchema":{"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}},{"name":"list_categories","description":"List categories","inputSchema":{"type":"object","properties":{}}}]})
}
fn call(c: &Catalog, p: &Value) -> Value {
    let a = &p["arguments"];
    match p["name"].as_str() {
        Some("find_icons") => {
            let q = a["query"].as_str().unwrap_or("");
            let cat = a["category"]
                .as_str()
                .and_then(|n| categories().lines().position(|v| v == n))
                .unwrap_or(0);
            let limit = a["limit"].as_u64().unwrap_or(30).clamp(1, 500) as usize;
            content(
                json!({"icons":c.search(q,cat).into_iter().take(limit).map(|i|metadata(&c.icons[i])).collect::<Vec<_>>() }),
                false,
            )
        }
        Some("inspect_icon") => {
            if let Some(i) = a["id"].as_str().and_then(|n| c.find(n)) {
                let style = Style::default();
                let svg = if i.restricted() {
                    None
                } else {
                    c.glyph(i, style).map(|g| g.svg(style, 128))
                };
                content(json!({"icon":metadata(i),"svg":svg}), false)
            } else {
                content(json!({"error":"Unknown symbol"}), true)
            }
        }
        Some("list_categories") => content(
            json!({"categories":categories().lines().collect::<Vec<_>>()}),
            false,
        ),
        _ => content(json!({"error":"Unknown tool"}), true),
    }
}
fn err(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}
fn handle(c: &Catalog, v: Value) -> Option<Value> {
    if !v.is_object() || v["jsonrpc"] != "2.0" || !v["method"].is_string() {
        return Some(err(
            v.get("id").cloned().unwrap_or(Value::Null),
            -32600,
            "Invalid Request",
        ));
    }
    let id = v.get("id")?.clone();
    let p = &v["params"];
    let result = match v["method"].as_str().unwrap() {
        "initialize" => {
            let requested = p["protocolVersion"].as_str().unwrap_or("2025-11-25");
            let protocol =
                if ["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"].contains(&requested) {
                    requested
                } else {
                    "2025-11-25"
                };
            json!({"protocolVersion":protocol,"capabilities":{"tools":{}},"serverInfo":{"name":"sfsymbols","version":env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        "tools/list" => tool_list(),
        "tools/call" => {
            if !p["name"].is_string() {
                return Some(err(id, -32602, "Missing tool name"));
            }
            call(c, p)
        }
        _ => return Some(err(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
pub fn serve(input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let c = Catalog::new();
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let response = match serde_json::from_str(&line) {
            Ok(v) => handle(&c, v),
            Err(_) => Some(err(Value::Null, -32700, "Parse error")),
        };
        if let Some(v) = response {
            writeln!(output, "{v}")?;
            output.flush()?;
        }
    }
    Ok(())
}
