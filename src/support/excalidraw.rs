//! Builds and edits Excalidraw elements from the short descriptions AI tools send, filling in every field
//! Excalidraw expects so the scene opens like one drawn by hand.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

use serde_json::{Map, Value, json};

const SHAPES: [&str; 3] = ["rectangle", "ellipse", "diamond"];
const LINES: [&str; 2] = ["arrow", "line"];
const STYLE_KEYS: [&str; 7] = [
    "strokeColor",
    "backgroundColor",
    "fillStyle",
    "strokeStyle",
    "strokeWidth",
    "opacity",
    "angle",
];
const FONT_SIZE: f64 = 20.0;
const LINE_HEIGHT: f64 = 1.25;

/// The fields an AI needs to read a scene, without Excalidraw's bookkeeping.
pub fn summary(elements: &[Value]) -> Vec<Value> {
    elements
        .iter()
        .filter(|e| e["isDeleted"] != true)
        .map(|e| {
            let mut out = Map::new();
            for key in [
                "id",
                "type",
                "x",
                "y",
                "width",
                "height",
                "text",
                "containerId",
                "strokeColor",
                "backgroundColor",
            ] {
                if !e[key].is_null() {
                    out.insert(key.into(), e[key].clone());
                }
            }
            for (key, binding) in [("start_id", "startBinding"), ("end_id", "endBinding")] {
                if let Some(id) = e[binding]["elementId"].as_str() {
                    out.insert(key.into(), json!(id));
                }
            }
            Value::Object(out)
        })
        .collect()
}

/// Adds elements described as `{type, x, y, width, height, text?, label?, start_id?, end_id?, ...style}`.
/// Returns the new elements' ids, in order.
pub fn add(elements: &mut Vec<Value>, specs: &[Value]) -> Result<Vec<String>, String> {
    let mut ids = Vec::new();

    for spec in specs {
        let kind = spec["type"].as_str().ok_or("Every element needs a type.")?;
        let id = spec["id"].as_str().map(str::to_owned).unwrap_or_else(new_id);
        if elements.iter().any(|e| e["id"] == id.as_str()) {
            return Err(format!("An element with id {id} already exists."));
        }

        let mut element = match kind {
            k if SHAPES.contains(&k) => base(&id, k, spec, 160.0, 80.0),
            "text" => text(
                &id,
                spec["text"].as_str().unwrap_or_default(),
                num(spec, "x", 0.0),
                num(spec, "y", 0.0),
                None,
            ),
            k if LINES.contains(&k) => line(&id, k, spec, elements)?,
            other => {
                return Err(format!(
                    "Unknown type {other}. Use rectangle, ellipse, diamond, text, arrow or line."
                ));
            }
        };
        style(&mut element, spec);

        let label = spec["label"]
            .as_str()
            .filter(|l| !l.is_empty() && SHAPES.contains(&kind));
        if let Some(label) = label {
            let (cx, cy) = center(&element);
            let mut bound = text(&new_id(), label, cx, cy, Some(&id));
            bound["x"] = json!(cx - bound["width"].as_f64().unwrap_or(0.0) / 2.0);
            bound["y"] = json!(cy - bound["height"].as_f64().unwrap_or(0.0) / 2.0);
            element["boundElements"] = json!([{ "type": "text", "id": bound["id"] }]);
            elements.push(element);
            elements.push(bound);
        } else {
            elements.push(element);
        }
        ids.push(id);
    }

    Ok(ids)
}

/// Applies `{id, x?, y?, width?, height?, text?, ...style}` changes to existing elements.
pub fn update(elements: &mut [Value], changes: &[Value]) -> Result<usize, String> {
    for change in changes {
        let id = change["id"].as_str().ok_or("Every change needs the element's id.")?;
        let element = elements
            .iter_mut()
            .find(|e| e["id"] == id && e["isDeleted"] != true)
            .ok_or_else(|| format!("No element with id {id}."))?;

        for key in ["x", "y", "width", "height"] {
            if let Some(value) = change[key].as_f64() {
                element[key] = json!(value);
            }
        }
        if let Some(new_text) = change["text"].as_str() {
            if element["type"] != "text" {
                return Err(format!(
                    "{id} isn't a text element; change its label's text element instead."
                ));
            }
            let (width, height) = text_size(new_text, element["fontSize"].as_f64().unwrap_or(FONT_SIZE));
            element["text"] = json!(new_text);
            element["originalText"] = json!(new_text);
            element["width"] = json!(width);
            element["height"] = json!(height);
        }
        style(element, change);
        touch(element);
    }

    Ok(changes.len())
}

/// Deletes elements and the labels inside them. Deleted elements stay in the scene, marked, so collaborators'
/// editors drop them too instead of keeping their own copy.
pub fn delete(elements: &mut [Value], ids: &[String]) -> usize {
    let mut count = 0;
    for element in elements.iter_mut() {
        let hit = element["id"].as_str().is_some_and(|id| ids.iter().any(|i| i == id))
            || element["containerId"]
                .as_str()
                .is_some_and(|id| ids.iter().any(|i| i == id));
        if hit && element["isDeleted"] != true {
            element["isDeleted"] = json!(true);
            touch(element);
            count += 1;
        }
    }
    count
}

fn base(id: &str, kind: &str, spec: &Value, width: f64, height: f64) -> Value {
    json!({
        "id": id,
        "type": kind,
        "x": num(spec, "x", 0.0),
        "y": num(spec, "y", 0.0),
        "width": num(spec, "width", width),
        "height": num(spec, "height", height),
        "angle": 0,
        "strokeColor": "#1e1e1e",
        "backgroundColor": "transparent",
        "fillStyle": "solid",
        "strokeWidth": 2,
        "strokeStyle": "solid",
        "roughness": 1,
        "opacity": 100,
        "groupIds": [],
        "frameId": null,
        "roundness": if kind == "rectangle" || kind == "diamond" { json!({ "type": 3 }) } else { Value::Null },
        "seed": random(),
        "version": 1,
        "versionNonce": random(),
        "isDeleted": false,
        "boundElements": null,
        "updated": now(),
        "link": null,
        "locked": false,
    })
}

fn text(id: &str, content: &str, x: f64, y: f64, container: Option<&str>) -> Value {
    let (width, height) = text_size(content, FONT_SIZE);
    let mut element = base(id, "text", &json!({ "x": x, "y": y }), width, height);
    let obj = element.as_object_mut().expect("base is an object");
    obj.insert("roundness".into(), Value::Null);
    obj.insert("text".into(), json!(content));
    obj.insert("originalText".into(), json!(content));
    obj.insert("fontSize".into(), json!(FONT_SIZE));
    obj.insert("fontFamily".into(), json!(5));
    obj.insert("lineHeight".into(), json!(LINE_HEIGHT));
    obj.insert(
        "textAlign".into(),
        json!(if container.is_some() { "center" } else { "left" }),
    );
    obj.insert(
        "verticalAlign".into(),
        json!(if container.is_some() { "middle" } else { "top" }),
    );
    obj.insert("containerId".into(), json!(container));
    obj.insert("autoResize".into(), json!(true));
    element
}

/// An arrow or line, either between two elements (`start_id`, `end_id`) or from `x,y` by `width,height`.
fn line(id: &str, kind: &str, spec: &Value, elements: &mut [Value]) -> Result<Value, String> {
    let find = |key: &str| -> Result<Option<&Value>, String> {
        let Some(target) = spec[key].as_str() else {
            return Ok(None);
        };
        let element = elements
            .iter()
            .find(|e| e["id"] == target && e["isDeleted"] != true)
            .ok_or_else(|| format!("No element with id {target} to connect."))?;
        Ok(Some(element))
    };
    let (from, to) = (find("start_id")?, find("end_id")?);
    let (start, end) = match (from, to) {
        (Some(a), Some(b)) => (Some(edge(a, center(b))), Some(edge(b, center(a)))),
        _ => (from.map(center), to.map(center)),
    };

    let (x, y) = start.unwrap_or((num(spec, "x", 0.0), num(spec, "y", 0.0)));
    let (dx, dy) = match end {
        Some((ex, ey)) => (ex - x, ey - y),
        None => (num(spec, "width", 160.0), num(spec, "height", 0.0)),
    };

    let mut element = base(id, kind, &json!({ "x": x, "y": y }), dx.abs(), dy.abs());
    let obj = element.as_object_mut().expect("base is an object");
    obj.insert("roundness".into(), json!({ "type": 2 }));
    obj.insert("points".into(), json!([[0, 0], [dx, dy]]));
    obj.insert("lastCommittedPoint".into(), Value::Null);
    obj.insert("startArrowhead".into(), Value::Null);
    obj.insert(
        "endArrowhead".into(),
        if kind == "arrow" { json!("arrow") } else { Value::Null },
    );
    obj.insert("elbowed".into(), json!(false));

    for (key, binding) in [("start_id", "startBinding"), ("end_id", "endBinding")] {
        let Some(target) = spec[key].as_str() else {
            obj.insert(binding.into(), Value::Null);
            continue;
        };
        obj.insert(binding.into(), json!({ "elementId": target, "focus": 0, "gap": 8 }));
        if let Some(bound) = elements.iter_mut().find(|e| e["id"] == target) {
            let mut list = bound["boundElements"].as_array().cloned().unwrap_or_default();
            list.push(json!({ "type": "arrow", "id": id }));
            bound["boundElements"] = Value::Array(list);
            touch(bound);
        }
    }

    Ok(element)
}

fn style(element: &mut Value, spec: &Value) {
    for key in STYLE_KEYS {
        if !spec[key].is_null() {
            element[key] = spec[key].clone();
        }
    }
}

/// Excalidraw keeps the copy with the higher version, so every change bumps it.
fn touch(element: &mut Value) {
    element["version"] = json!(element["version"].as_u64().unwrap_or(0) + 1);
    element["versionNonce"] = json!(random());
    element["updated"] = json!(now());
}

/// Where the line from this element's center toward `target` leaves its bounding box, plus the binding gap.
fn edge(element: &Value, target: (f64, f64)) -> (f64, f64) {
    let (cx, cy) = center(element);
    let (dx, dy) = (target.0 - cx, target.1 - cy);
    let length = dx.hypot(dy);
    if length == 0.0 {
        return (cx, cy);
    }
    let (hw, hh) = (num(element, "width", 0.0) / 2.0, num(element, "height", 0.0) / 2.0);
    let t = (hw / dx.abs()).min(hh / dy.abs()) + 8.0 / length;
    (cx + dx * t, cy + dy * t)
}

fn center(element: &Value) -> (f64, f64) {
    (
        num(element, "x", 0.0) + num(element, "width", 0.0) / 2.0,
        num(element, "y", 0.0) + num(element, "height", 0.0) / 2.0,
    )
}

// ponytail: estimated from character count; Excalidraw re-measures text when someone edits it.
fn text_size(content: &str, font_size: f64) -> (f64, f64) {
    let lines: Vec<&str> = content.split('\n').collect();
    let longest = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f64;
    (longest * font_size * 0.6, lines.len() as f64 * font_size * LINE_HEIGHT)
}

fn num(value: &Value, key: &str, default: f64) -> f64 {
    value[key].as_f64().unwrap_or(default)
}

fn random() -> u64 {
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u128(now() as u128);
    hasher.finish() % 2_147_483_647
}

pub fn new_id() -> String {
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    (0..20)
        .map(|_| ALPHABET[(random() % ALPHABET.len() as u64) as usize] as char)
        .collect()
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_connected_labelled_shapes_and_edits_them() {
        let mut scene = vec![];
        let ids = add(
            &mut scene,
            &[
                json!({ "id": "a", "type": "rectangle", "x": 0, "y": 0, "label": "Start" }),
                json!({ "id": "b", "type": "diamond", "x": 300, "y": 0 }),
                json!({ "type": "arrow", "start_id": "a", "end_id": "b" }),
            ],
        )
        .unwrap();
        assert_eq!(ids.len(), 3);
        // rectangle, its label, diamond, arrow
        assert_eq!(scene.len(), 4);
        assert_eq!(scene[1]["containerId"], "a");
        assert_eq!(scene[3]["endBinding"]["elementId"], "b");
        let (sx, ex) = (
            num(&scene[3], "x", 0.0),
            num(&scene[3], "x", 0.0) + scene[3]["points"][1][0].as_f64().unwrap(),
        );
        assert!(
            sx > num(&scene[0], "x", 0.0) + num(&scene[0], "width", 0.0),
            "arrow starts outside its shape"
        );
        assert!(ex < num(&scene[2], "x", 0.0), "arrow ends before the next shape");
        assert_eq!(scene[0]["boundElements"].as_array().unwrap().len(), 2);

        let label = scene[1]["id"].as_str().unwrap().to_owned();
        update(&mut scene, &[json!({ "id": label, "text": "Begin" })]).unwrap();
        assert_eq!(scene[1]["text"], "Begin");
        assert_eq!(scene[1]["version"], 2);

        assert_eq!(delete(&mut scene, &["a".into()]), 2);
        assert_eq!(summary(&scene).len(), 2);
        assert!(add(&mut scene, &[json!({ "type": "star" })]).is_err());
    }
}
