//! An a.cloud worker-facing adapter, not the FigCraft UI or a generic command dispatcher.
use std::io::Cursor;
use std::str::FromStr;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use figcraft_color::PaintKind;
use figcraft_doc::{NodeId, NodeKind};
use figcraft_engine::{Session, cmd::file::FileSnapshot};
use figcraft_geom::{Rect, rotation_degrees};
use figcraft_render::{Options, View};
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

const MAX_AUTHORED_TEXT: usize = 16 * 1024;
const MAX_SNAPSHOT_TEXT: usize = 512 * 1024;
const MAX_FILE: usize = 32 * 1024 * 1024;
const MAX_ARCHIVE_TOTAL: u64 = 128 * 1024 * 1024;
const MAX_ARCHIVE_ENTRIES: usize = 8_192;
const MAX_NODES: usize = 60_000;
const MAX_ISSUES: usize = 512;
const MAX_PIXELS: u64 = 8_388_608;
const MAX_EDGE: u32 = 4096;
const MAX_COORD: f64 = 10_000_000.0;

type Reply<T> = Result<T, String>;

fn clean_name(value: &str) -> Reply<&str> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > 200 || value.chars().any(char::is_control) {
        return Err("Supply a name of 1–200 characters without control characters.".into());
    }
    Ok(value)
}

fn node_id(id: &str) -> Reply<NodeId> {
    if id.is_empty() || id.len() > 20 || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Err("Invalid layer ID.".into());
    }
    NodeId::from_str(id).map_err(|_| "Invalid layer ID.".into())
}

fn validate_archive(bytes: &[u8], format: &str) -> Reply<()> {
    if bytes.is_empty() || bytes.len() > MAX_FILE {
        return Err("Design files must be between 1 byte and 32 MiB.".into());
    }
    if !matches!(format, "fig" | "figcraft") {
        return Err("Only FigCraft and Figma design files are supported.".into());
    }
    if bytes.starts_with(b"PK\x03\x04") {
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
            .map_err(|_| "The design archive is invalid.")?;
        if archive.len() > MAX_ARCHIVE_ENTRIES {
            return Err("The design archive has too many members.".into());
        }
        let mut total = 0u64;
        let mut native = false;
        for i in 0..archive.len() {
            let item = archive
                .by_index(i)
                .map_err(|_| "The design archive contains an unreadable member.")?;
            total = total.saturating_add(item.size());
            if total > MAX_ARCHIVE_TOTAL {
                return Err("The design archive expands beyond 128 MiB.".into());
            }
            if item
                .name()
                .map_err(|_| "The design archive contains an invalid member name.")?
                == "document.json"
            {
                if native {
                    return Err("The design archive has duplicate document metadata.".into());
                }
                native = true;
            }
        }
        if (format == "figcraft") != native {
            return Err("The file contents do not match the selected design format.".into());
        }
    } else if format == "figcraft" {
        return Err("A FigCraft file must be a native ZIP archive.".into());
    }
    let fig = figcraft_format::fig::is_fig(bytes);
    if (format == "fig") != fig {
        return Err("The file contents do not match the selected design format.".into());
    }
    Ok(())
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct LayerArgs {
    id: Option<String>,
    parent_id: Option<String>,
    name: Option<String>,
    x: Option<f64>,
    y: Option<f64>,
    width: Option<f64>,
    height: Option<f64>,
    rotation: Option<f64>,
    fill: Option<String>,
    visible: Option<bool>,
    locked: Option<bool>,
    characters: Option<String>,
    font_family: Option<String>,
    font_size: Option<f64>,
}

impl LayerArgs {
    fn props(&self) -> Reply<serde_json::Map<String, Value>> {
        let mut values = serde_json::Map::new();
        if let Some(name) = self.name.as_deref() {
            values.insert("name".into(), json!(clean_name(name)?));
        }
        for (key, value, minimum, maximum) in [
            ("x", self.x, -MAX_COORD, MAX_COORD),
            ("y", self.y, -MAX_COORD, MAX_COORD),
            ("width", self.width, 0.1, MAX_COORD),
            ("height", self.height, 0.1, MAX_COORD),
            ("rotation", self.rotation, -360.0, 360.0),
        ] {
            if let Some(value) = value {
                if !value.is_finite() || !(minimum..=maximum).contains(&value) {
                    return Err(format!("{key} is outside the supported range."));
                }
                values.insert(key.into(), json!(value));
            }
        }
        if let Some(fill) = self.fill.as_deref() {
            if fill != "none"
                && (!fill.starts_with('#')
                    || !matches!(fill.len(), 7 | 9)
                    || !fill[1..].bytes().all(|b| b.is_ascii_hexdigit()))
            {
                return Err("Use a hexadecimal RGB/RGBA fill or none.".into());
            }
            values.insert("fill".into(), json!(fill));
        }
        if let Some(visible) = self.visible {
            values.insert("visible".into(), json!(visible));
        }
        if let Some(locked) = self.locked {
            values.insert("locked".into(), json!(locked));
        }
        if let Some(characters) = &self.characters {
            if characters.len() > MAX_AUTHORED_TEXT
                || characters
                    .chars()
                    .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
            {
                return Err("Text must fit within 16 KiB and contain no control characters except tabs and line breaks.".into());
            }
            values.insert("characters".into(), json!(characters));
        }
        if let Some(family) = self.font_family.as_deref() {
            values.insert("fontFamily".into(), json!(clean_name(family)?));
        }
        if let Some(size) = self.font_size {
            if !(1.0..=512.0).contains(&size) {
                return Err("Text size must be between 1 and 512.".into());
            }
            values.insert("fontSize".into(), json!(size));
        }
        Ok(values)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RenderArgs {
    x: f64,
    y: f64,
    width: u32,
    height: u32,
    scale: f64,
}

impl RenderArgs {
    fn view(self) -> Reply<View> {
        if !self.x.is_finite()
            || !self.y.is_finite()
            || self.x.abs() > MAX_COORD
            || self.y.abs() > MAX_COORD
            || !(0.001..=32.0).contains(&self.scale)
            || !(1..=MAX_EDGE).contains(&self.width)
            || !(1..=MAX_EDGE).contains(&self.height)
            || u64::from(self.width) * u64::from(self.height) > MAX_PIXELS
        {
            return Err("Design viewport exceeds the rendering limit.".into());
        }
        Ok(View {
            origin: (self.x, self.y),
            width: self.width,
            height: self.height,
            scale: self.scale,
        })
    }
}

struct Design {
    session: Session,
    issues: Vec<String>,
    source_format: &'static str,
}

impl Design {
    fn blank() -> Self {
        Self {
            session: Session::new(),
            issues: Vec::new(),
            source_format: "figcraft",
        }
    }

    fn open(&mut self, bytes: &[u8], format: &str, filename: &str) -> Reply<Value> {
        validate_archive(bytes, format)?;
        let filename = filename.rsplit(['/', '\\']).next().unwrap_or("");
        let stem = filename.rsplit_once('.').map_or(filename, |(stem, _)| stem);
        let name = clean_name(stem).unwrap_or("Design");
        let mut session = Session::empty();
        let opened = run(
            &mut session,
            "file.open",
            &json!({
                "name": format!("{name}.{format}"), "data": STANDARD.encode(bytes)
            }),
        )?;
        if session.doc().map_err(|e| e.to_string())?.node_count() > MAX_NODES {
            return Err("The file exceeds the 60,000-layer editor limit.".into());
        }
        let issues = ["warnings", "repairs"]
            .iter()
            .filter_map(|key| opened[*key].as_array())
            .flatten()
            .filter_map(Value::as_str)
            .take(MAX_ISSUES)
            .map(|s| s.chars().take(500).collect())
            .collect();
        let next = Self {
            session,
            issues,
            source_format: if format == "fig" { "fig" } else { "figcraft" },
        };
        let snapshot = next.snapshot()?;
        *self = next;
        Ok(snapshot)
    }

    fn snapshot(&self) -> Reply<Value> {
        let doc = self.session.doc().map_err(|e| e.to_string())?;
        let page = self.session.page().map_err(|e| e.to_string())?;
        let tree = doc.node(page).ok_or("The document has no active page.")?;
        let pages: Vec<_> = doc
            .pages
            .iter()
            .filter(|id| !doc.is_divider(**id))
            .filter_map(|id| {
                let node = doc.node(*id)?;
                Some(json!({"id": id.to_string(), "name": node.name}))
            })
            .collect();
        let mut layers = Vec::new();
        let mut text_left = MAX_SNAPSHOT_TEXT;
        let mut stack: Vec<_> = tree.paint_order().rev().collect();
        while let Some(id) = stack.pop() {
            let Some(node) = doc.node(id) else { continue };
            if layers.len() >= MAX_NODES {
                return Err("Too many layers to show.".into());
            }
            let [_, _, _, _, x, y] = doc.frame_relative(id).as_coeffs();
            let world =
                doc.world_bounds(id)
                    .unwrap_or(Rect::new(x, y, x + node.width, y + node.height));
            let fill = node.fills.first().and_then(|paint| match paint.kind {
                PaintKind::Solid { color } => Some(color.with_alpha(paint.opacity).to_css_hex()),
                _ => None,
            });
            let mut item = json!({
                "id": id.to_string(), "parentId": node.parent.filter(|parent| *parent != page).map(|p| p.to_string()),
                "kind": node.kind.type_name().to_ascii_lowercase(), "name": node.name,
                "x": x, "y": y, "width": node.width, "height": node.height,
                "visible": node.visible, "locked": node.locked,
                "rotation": rotation_degrees(node.transform), "fill": fill,
                "bounds": {"x": world.x0, "y": world.y0, "width": world.width(), "height": world.height()}
            });
            if let NodeKind::Text(text) = &node.kind {
                let characters = if text.characters.len() <= MAX_AUTHORED_TEXT
                    && text.characters.len() <= text_left
                {
                    text_left -= text.characters.len();
                    Some(text.characters.as_str())
                } else {
                    None
                };
                item["text"] = json!({
                    "characters": characters,
                    "fontFamily": text.style.font_family,
                    "fontSize": text.style.font_size
                });
            }
            layers.push(item);
            stack.extend(node.paint_order().rev());
        }
        let (undo, redo) = self.session.undo_depth();
        Ok(json!({
            "name": doc.name, "pageId": page.to_string(), "pages": pages, "layers": layers,
            "issues": self.issues, "sourceFormat": self.source_format, "canUndo": undo > 0, "canRedo": redo > 0
        }))
    }

    fn layer_on_page(&self, id: NodeId) -> Reply<&figcraft_doc::Node> {
        let doc = self.session.doc().map_err(|e| e.to_string())?;
        let page = self.session.page().map_err(|e| e.to_string())?;
        let node = doc.node(id).ok_or("Layer not found.")?;
        if doc.page_of(id) != Some(page) || id == page {
            return Err("The layer is not on the active page.".into());
        }
        Ok(node)
    }

    fn command(&mut self, op: &str, args: Value) -> Reply<Value> {
        match op {
            "new" => {
                let name = clean_name(args["name"].as_str().unwrap_or("Untitled"))?;
                let mut session = Session::empty();
                run(&mut session, "file.new", &json!({"name": name}))?;
                *self = Self {
                    session,
                    issues: Vec::new(),
                    source_format: "figcraft",
                };
            }
            "snapshot" => {}
            "rectangle.create" | "frame.create" | "text.create" => {
                let kind = op
                    .strip_suffix(".create")
                    .ok_or("Unsupported layer type.")?;
                let layer: LayerArgs = serde_json::from_value(args).map_err(|e| e.to_string())?;
                return self.create_layer(kind, &layer);
            }
            "rectangle.update" | "frame.update" | "text.update" | "layer.update" => {
                let kind = op
                    .strip_suffix(".update")
                    .ok_or("Unsupported layer type.")?;
                let layer: LayerArgs = serde_json::from_value(args).map_err(|e| e.to_string())?;
                self.update_layer(kind, &layer)?;
            }
            "page.select" => {
                let id = node_id(args["id"].as_str().ok_or("No page selected.")?)?;
                run(&mut self.session, "page.select", &json!({"id": id}))?;
            }
            "undo" => {
                run(&mut self.session, "edit.undo", &json!({}))?;
            }
            "redo" => {
                run(&mut self.session, "edit.redo", &json!({}))?;
            }
            _ => return Err("Unsupported Design operation.".into()),
        }
        self.snapshot()
    }

    fn create_layer(&mut self, kind: &str, layer: &LayerArgs) -> Reply<Value> {
        if layer.id.is_some() {
            return Err("A new layer cannot specify an ID.".into());
        }
        let doc = self.session.doc().map_err(|e| e.to_string())?;
        if doc.node_count() >= MAX_NODES {
            return Err("This design has reached the layer limit.".into());
        }
        let page = self.session.page().map_err(|e| e.to_string())?;
        let parent = layer
            .parent_id
            .as_deref()
            .map(node_id)
            .transpose()?
            .unwrap_or(page);
        if parent != page {
            let node = self.layer_on_page(parent)?;
            if !node.kind.is_container() || node.locked {
                return Err("The chosen parent cannot accept new layers.".into());
            }
        }
        let mut props = layer.props()?;
        let mut params = json!({
            "type": kind, "parent": parent,
            "x": layer.x.unwrap_or(0.0), "y": layer.y.unwrap_or(0.0),
        });
        if let Some(name) = layer.name.as_deref() {
            params["name"] = json!(clean_name(name)?);
        }
        if kind == "text" {
            if layer.width.is_some() || layer.height.is_some() {
                return Err("This text tool sizes the layer to its contents.".into());
            }
            let characters = props
                .remove("characters")
                .ok_or("Enter text for the new layer.")?;
            if !characters.as_str().is_some_and(|s| !s.trim().is_empty()) {
                return Err("Enter text for the new layer.".into());
            }
            params["characters"] = characters;
            props.entry("fontFamily").or_insert_with(|| json!("Inter"));
            props.entry("fontSize").or_insert_with(|| json!(24));
        } else {
            if props
                .keys()
                .any(|k| matches!(k.as_str(), "characters" | "fontFamily" | "fontSize"))
            {
                return Err("Text properties apply only to text layers.".into());
            }
            let (width, height) = if kind == "frame" {
                (480.0, 320.0)
            } else {
                (160.0, 96.0)
            };
            params["width"] = json!(layer.width.unwrap_or(width));
            params["height"] = json!(layer.height.unwrap_or(height));
            params["name"] = json!(layer.name.as_deref().unwrap_or(if kind == "frame" {
                "Frame"
            } else {
                "Rectangle"
            }));
        }
        params["props"] = json!(props);
        let created = run(&mut self.session, "node.create", &params)?;
        let mut snapshot = self.snapshot()?;
        snapshot["createdId"] = json!(created["id"].as_u64().map(|id| id.to_string()));
        Ok(snapshot)
    }

    fn update_layer(&mut self, kind: &str, layer: &LayerArgs) -> Reply<()> {
        if layer.parent_id.is_some() {
            return Err("This action cannot reparent a layer.".into());
        }
        let id = node_id(layer.id.as_deref().ok_or("No layer selected.")?)?;
        let node = self.layer_on_page(id)?;
        let props = layer.props()?;
        let text_props = props
            .keys()
            .any(|k| matches!(k.as_str(), "characters" | "fontFamily" | "fontSize"));
        let kind_matches = matches!(
            (kind, &node.kind),
            ("rectangle", NodeKind::Rectangle)
                | ("frame", NodeKind::Frame)
                | ("text", NodeKind::Text(_))
        );
        if kind == "layer" {
            if props
                .keys()
                .any(|k| !matches!(k.as_str(), "name" | "visible" | "locked"))
            {
                return Err(
                    "Use the layer's type-specific command to change its authoring properties."
                        .into(),
                );
            }
        } else {
            if !kind_matches {
                return Err("The selected layer does not match this authoring tool.".into());
            }
            if node.locked {
                return Err("Unlock this layer before changing its authoring properties.".into());
            }
            if kind != "text" && text_props {
                return Err("Text properties apply only to text layers.".into());
            }
            if kind == "text" && (layer.width.is_some() || layer.height.is_some()) {
                return Err("This text tool does not edit the text box dimensions.".into());
            }
            if let NodeKind::Text(text) = &node.kind
                && layer.characters.is_some()
                && text.characters.len() > MAX_AUTHORED_TEXT
            {
                return Err("This imported text is larger than the direct editor limit; its original content is kept.".into());
            }
        }
        run(
            &mut self.session,
            "node.set",
            &json!({"id": id, "props": props}),
        )?;
        Ok(())
    }

    fn save(&self) -> Reply<Vec<u8>> {
        let doc = self.session.ds().map_err(|e| e.to_string())?;
        let bytes = FileSnapshot::of(doc).encode().map_err(|e| e.to_string())?;
        validate_archive(&bytes, "figcraft")?;
        Ok(bytes)
    }

    fn render(&self, args: Value) -> Reply<(View, Vec<u8>)> {
        let page = self.session.page().map_err(|e| e.to_string())?;
        let doc = self.session.doc().map_err(|e| e.to_string())?;
        let view = if args.as_object().is_some_and(|o| o.is_empty()) || args.is_null() {
            let bounds = doc
                .node(page)
                .into_iter()
                .flat_map(|node| &node.children)
                .filter(|id| doc.node(**id).is_some_and(|node| node.visible))
                .filter_map(|id| figcraft_render::raster_bounds(doc, *id))
                .filter(|b| b.is_finite() && b.width() > 0.0 && b.height() > 0.0)
                .reduce(|a, b| a.union(b))
                .unwrap_or(Rect::new(0.0, 0.0, 800.0, 600.0))
                .inflate(24.0, 24.0);
            let scale = (1100.0 / bounds.width())
                .min(850.0 / bounds.height())
                .min(1.0);
            RenderArgs {
                x: bounds.x0,
                y: bounds.y0,
                width: (bounds.width() * scale).ceil().max(1.0) as u32,
                height: (bounds.height() * scale).ceil().max(1.0) as u32,
                scale,
            }
            .view()?
        } else {
            serde_json::from_value::<RenderArgs>(args)
                .map_err(|e| e.to_string())?
                .view()?
        };
        let pixmap = figcraft_render::render_view(doc, page, &view, &Options::default())
            .ok_or("FigCraft could not render this viewport.")?;
        let bytes = figcraft_render::encode_png(&pixmap)?;
        Ok((view, bytes))
    }
}

fn run(session: &mut Session, command: &str, params: &Value) -> Reply<Value> {
    session.execute(command, params).map_err(|e| e.to_string())
}

#[wasm_bindgen]
pub struct DesignEngine {
    design: Design,
}

impl Default for DesignEngine {
    fn default() -> Self {
        Self {
            design: Design::blank(),
        }
    }
}

#[wasm_bindgen]
impl DesignEngine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open(&mut self, format: &str, name: &str, bytes: &[u8]) -> Result<String, JsError> {
        self.design
            .open(bytes, format, name)
            .map(|v| v.to_string())
            .map_err(|e| JsError::new(&e))
    }

    pub fn command(&mut self, op: &str, args: &str) -> Result<String, JsError> {
        let args = serde_json::from_str(args).map_err(|e| JsError::new(&e.to_string()))?;
        self.design
            .command(op, args)
            .map(|v| v.to_string())
            .map_err(|e| JsError::new(&e))
    }

    pub fn save(&self) -> Result<Vec<u8>, JsError> {
        self.design.save().map_err(|e| JsError::new(&e))
    }

    pub fn render(&self, args: &str) -> Result<js_sys::Array, JsError> {
        let args = serde_json::from_str(args).map_err(|e| JsError::new(&e.to_string()))?;
        let (view, bytes) = self.design.render(args).map_err(|e| JsError::new(&e))?;
        let bounds = view.page_rect();
        let info = json!({
            "mime": "image/png", "x": bounds.x0, "y": bounds.y0, "width": bounds.width(), "height": bounds.height(),
            "pixelWidth": view.width, "pixelHeight": view.height, "scale": view.scale
        });
        let result = js_sys::Array::new();
        result.push(&JsValue::from_str(&info.to_string()));
        result.push(&js_sys::Uint8Array::from(bytes.as_slice()));
        Ok(result)
    }
}
