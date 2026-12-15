//! The one entry point the Android side calls: an operation name plus JSON
//! arguments in, JSON out. Bad input never panics; it returns `{"error": ...}`.

use crate::keyboard::{Keyboard, Output, Settings, Touch};
use crate::layout::Metrics;
use crate::strip::{Section, Strip, StripOut};
use crate::{emoji, field};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// The sliding emoji grids by name ("panel", "search").
fn strips() -> std::sync::MutexGuard<'static, HashMap<String, Strip>> {
    static S: OnceLock<Mutex<HashMap<String, Strip>>> = OnceLock::new();
    let m = S.get_or_init(|| Mutex::new(HashMap::new()));
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Deserialize)]
struct StripArgs {
    id: String,
    #[serde(default)]
    action: String,
    #[serde(default)]
    x: f32,
    #[serde(default)]
    y: f32,
    #[serde(default)]
    t: u64,
    #[serde(default)]
    width: f32,
    #[serde(default)]
    height: f32,
    #[serde(default)]
    density: f32,
    #[serde(default)]
    sections: Vec<Section>,
    #[serde(default)]
    labels: bool,
    #[serde(default)]
    section: usize,
}

fn strip_op(op: &str, args: &str) -> Result<Value, String> {
    let a: StripArgs = parse(args)?;
    if a.id.is_empty() || a.id.len() > 16 {
        return Err("bad strip id".into());
    }
    let mut all = strips();
    if !all.contains_key(&a.id) && all.len() >= 4 {
        return Err("too many strips".into());
    }
    let s = all.entry(a.id.clone()).or_default();
    let out: StripOut = match op {
        "strip.size" => s.set_size(a.width, a.height, a.density),
        "strip.set" => s.set_sections(a.sections, a.labels),
        "strip.touch" => match a.action.as_str() {
            "down" => s.down(a.x, a.y, a.t),
            "move" => s.moved(a.x, a.t),
            "up" => s.up(a.x, a.t),
            "cancel" => s.cancel(),
            _ => return Err("bad touch action".into()),
        },
        "strip.jump" => s.jump_to(a.section, a.t),
        "strip.tick" => s.tick(a.t),
        "strip.frame" => {
            return serde_json::to_value(s.frame()).map_err(|e| e.to_string());
        }
        _ => return Err(format!("unknown op: {op}")),
    };
    let redraw = out.redraw;
    let mut v = serde_json::to_value(out).map_err(|e| e.to_string())?;
    if redraw {
        if let (Some(obj), Ok(frame)) = (v.as_object_mut(), serde_json::to_value(s.frame())) {
            obj.insert("frame".into(), frame);
        }
    }
    Ok(v)
}

fn keyboard() -> std::sync::MutexGuard<'static, Keyboard> {
    static KB: OnceLock<Mutex<Keyboard>> = OnceLock::new();
    let m = KB.get_or_init(|| Mutex::new(Keyboard::new()));
    // A panic while holding the lock must not break typing for good.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn error_json(msg: &str) -> String {
    json!({ "error": msg }).to_string()
}

#[derive(Deserialize)]
struct Start {
    #[serde(default)]
    input_type: i32,
    #[serde(default)]
    ime_options: i32,
    #[serde(default = "minus_one")]
    sel_start: i64,
    #[serde(default = "minus_one")]
    sel_end: i64,
}

fn minus_one() -> i64 {
    -1
}

#[derive(Deserialize)]
struct Tick {
    name: String,
    gen: u32,
    #[serde(default)]
    t: u64,
}

#[derive(Deserialize)]
struct Caps {
    on: bool,
}

#[derive(Deserialize)]
struct Sel {
    sel_start: i64,
    sel_end: i64,
    #[serde(default)]
    t: u64,
}

#[derive(Deserialize)]
struct SearchArgs {
    #[serde(default)]
    on: bool,
}

#[derive(Deserialize)]
struct Query {
    #[serde(default)]
    query: String,
}

#[derive(Deserialize)]
struct Press {
    kind: String,
}

#[derive(Deserialize)]
struct Pick {
    #[serde(default)]
    recent: Vec<String>,
    emoji: String,
    #[serde(default)]
    private: bool,
}

#[derive(Deserialize)]
struct FieldArgs {
    #[serde(default)]
    input_type: i32,
    #[serde(default)]
    ime_options: i32,
}

fn parse<T: for<'de> Deserialize<'de>>(args: &str) -> Result<T, String> {
    let args = if args.trim().is_empty() { "{}" } else { args };
    serde_json::from_str(args).map_err(|e| format!("bad args: {e}"))
}

/// The output, plus the frame to draw when something changed on screen.
fn with_frame(kb: &Keyboard, out: Output) -> Value {
    let redraw = out.redraw;
    let mut v = serde_json::to_value(out).unwrap_or_else(|_| json!({}));
    if redraw {
        if let (Some(obj), Ok(frame)) = (v.as_object_mut(), serde_json::to_value(kb.frame())) {
            obj.insert("frame".into(), frame);
        }
    }
    v
}

fn run(op: &str, args: &str) -> Result<Value, String> {
    Ok(match op {
        "core.version" => json!({ "version": crate::VERSION }),
        "kb.metrics" => {
            let m: Metrics = parse(args)?;
            let mut kb = keyboard();
            let out = kb.set_metrics(m);
            with_frame(&kb, out)
        }
        "kb.settings" => {
            let s: Settings = parse(args)?;
            let mut kb = keyboard();
            let out = kb.set_settings(s);
            with_frame(&kb, out)
        }
        "kb.start" => {
            let a: Start = parse(args)?;
            let mut kb = keyboard();
            let out = kb.start(
                field::info(a.input_type, a.ime_options),
                a.sel_start,
                a.sel_end,
            );
            with_frame(&kb, out)
        }
        "kb.finish" => {
            let mut kb = keyboard();
            let out = kb.finish();
            with_frame(&kb, out)
        }
        "kb.touch" => {
            let e: Touch = parse(args)?;
            let mut kb = keyboard();
            let out = kb.touch(e);
            with_frame(&kb, out)
        }
        "kb.timer" => {
            let a: Tick = parse(args)?;
            let mut kb = keyboard();
            let out = kb.timer(&a.name, a.gen, a.t);
            with_frame(&kb, out)
        }
        "kb.caps" => {
            let a: Caps = parse(args)?;
            let mut kb = keyboard();
            let out = kb.caps(a.on);
            with_frame(&kb, out)
        }
        "kb.selection" => {
            let a: Sel = parse(args)?;
            let mut kb = keyboard();
            let out = kb.selection(a.sel_start, a.sel_end, a.t);
            with_frame(&kb, out)
        }
        "kb.press" => {
            let a: Press = parse(args)?;
            let mut kb = keyboard();
            let out = kb.press(&a.kind);
            with_frame(&kb, out)
        }
        "kb.search" => {
            let a: SearchArgs = parse(args)?;
            let mut kb = keyboard();
            let out = kb.set_search(a.on);
            with_frame(&kb, out)
        }
        "emoji.search" => {
            let a: Query = parse(args)?;
            json!({ "results": emoji::search(&a.query) })
        }
        "kb.frame" => serde_json::to_value(keyboard().frame()).map_err(|e| e.to_string())?,
        "emoji.categories" => json!({ "categories": emoji::categories() }),
        "emoji.pick" => {
            let a: Pick = parse(args)?;
            json!({ "recent": emoji::pick(&a.recent, &a.emoji, a.private) })
        }
        "field.info" => {
            let a: FieldArgs = parse(args)?;
            serde_json::to_value(field::info(a.input_type, a.ime_options))
                .map_err(|e| e.to_string())?
        }
        op if op.starts_with("strip.") => strip_op(op, args)?,
        _ => return Err(format!("unknown op: {op}")),
    })
}

pub fn call(op: &str, args: &str) -> String {
    match run(op, args) {
        Ok(v) => v.to_string(),
        Err(e) => error_json(&e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(op: &str, args: &str) -> Value {
        serde_json::from_str(&call(op, args)).unwrap()
    }

    // The keyboard is one global, so everything that touches it runs in one test.
    #[test]
    fn a_whole_session_over_json() {
        let out = v(
            "kb.metrics",
            r#"{"width":1080,"density":2.75,"landscape":false,"bottom_inset":0}"#,
        );
        assert!(out["frame"]["keys"].as_array().unwrap().len() > 30);
        let out = v(
            "kb.start",
            r#"{"input_type":16385,"ime_options":0,"sel_start":0,"sel_end":0}"#,
        );
        assert_eq!(out["caps"], true);
        let out = v("kb.caps", r#"{"on":true}"#);
        assert_eq!(out["frame"]["shift"], "once");

        let frame = v("kb.frame", "");
        let q = frame["keys"]
            .as_array()
            .unwrap()
            .iter()
            .find(|k| k["label"] == "Q")
            .unwrap()
            .clone();
        let x = q["x"].as_f64().unwrap() + 5.0;
        let y = q["y"].as_f64().unwrap() + 5.0;
        let down = v(
            "kb.touch",
            &format!(r#"{{"action":"down","id":0,"x":{x},"y":{y},"t":100}}"#),
        );
        assert_eq!(down["haptic"], "tap");
        assert_eq!(down["timers"][0]["name"], "long");
        assert_eq!(down["frame"]["pressed"], 0);
        let up = v(
            "kb.touch",
            &format!(r#"{{"action":"up","id":0,"x":{x},"y":{y},"t":150}}"#),
        );
        assert_eq!(up["actions"][0]["type"], "commit");
        assert_eq!(up["actions"][0]["text"], "Q");

        let out = v("kb.press", r#"{"kind":"delete"}"#);
        assert_eq!(out["actions"][0]["type"], "backspace");
        let out = v("kb.finish", "");
        assert_eq!(out["cancel_timers"], true);
    }

    #[test]
    fn the_emoji_strip_over_json() {
        let o = v(
            "strip.size",
            r#"{"id":"t1","width":400,"height":133,"density":1}"#,
        );
        assert_eq!(o["redraw"], true);
        let o = v(
            "strip.set",
            r#"{"id":"t1","labels":true,"sections":[{"name":"a","items":["😀","😃","😄"]}]}"#,
        );
        assert_eq!(o["frame"]["cells"].as_array().unwrap().len(), 3);
        v(
            "strip.touch",
            r#"{"id":"t1","action":"down","x":20,"y":40,"t":0}"#,
        );
        let o = v(
            "strip.touch",
            r#"{"id":"t1","action":"up","x":20,"y":40,"t":30}"#,
        );
        assert_eq!(o["pick"], "😀");
        assert!(v("strip.frame", r#"{"id":"t1"}"#)["cells"].is_array());
        assert!(v("strip.touch", r#"{"id":"t1","action":"fly"}"#)["error"].is_string());
        assert!(v("strip.tick", r#"{"id":""}"#)["error"].is_string());
    }

    #[test]
    fn bad_input_is_an_error_not_a_crash() {
        assert!(v("nope", "{}")["error"].is_string());
        assert!(v("kb.touch", "{not json")["error"].is_string());
        assert!(v("kb.timer", r#"{"name":1}"#)["error"].is_string());
        assert!(v("emoji.pick", "")["error"].is_string());
    }

    #[test]
    fn emoji_and_field_ops() {
        let cats = v("emoji.categories", "");
        assert_eq!(cats["categories"].as_array().unwrap().len(), 8);
        let r = v("emoji.pick", r#"{"recent":["😀","👍"],"emoji":"👍"}"#);
        assert_eq!(r["recent"], json!(["👍", "😀"]));
        let r = v(
            "emoji.pick",
            r#"{"recent":["😀"],"emoji":"👍","private":true}"#,
        );
        assert_eq!(r["recent"], json!(["😀"]));
        let r = v("emoji.search", r#"{"query":"kucing"}"#);
        assert!(r["results"].as_array().unwrap().contains(&json!("🐱")));
        let f = v("field.info", r#"{"input_type":129}"#);
        assert_eq!(f["private"], true);
        assert_eq!(v("core.version", "")["version"], crate::VERSION);
    }
}
