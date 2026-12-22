use std::borrow::Cow;
use std::sync::LazyLock;

use acloud_api::{AiBlock, AiChartSeries, AiVisualBlock, AiVisualKind};
use serde_json::{Value, json};

use crate::ai::providers::ToolSpec;
use crate::ai::tools::ToolOutcome;

fn static_spec(
    name: &'static str,
    app: &'static str,
    write: bool,
    description: &'static str,
    parameters: Value,
) -> ToolSpec {
    ToolSpec {
        name: Cow::Borrowed(name),
        app: Cow::Borrowed(app),
        write,
        description: Cow::Borrowed(description),
        parameters,
    }
}

fn file_read_specs() -> Vec<ToolSpec> {
    vec![
        static_spec(
            "search_suite",
            "files",
            false,
            "Search across files, mail, messages, events, contacts and plugins.",
            json!({"type":"object","properties":{"query":{"type":"string"},"kind":{"type":"string"},"limit":{"type":"integer"}},"required":["query"]}),
        ),
        static_spec(
            "find_photos",
            "files",
            false,
            "Find image and photo files in Drive by name or keyword.",
            json!({"type":"object","properties":{"query":{"type":"string"},"limit":{"type":"integer"}}}),
        ),
        static_spec(
            "inspect_office_file",
            "office",
            false,
            "Inspect a DOCX, XLSX or PPTX file by file_id and read its slides, sheets or text.",
            json!({"type":"object","properties":{"file_id":{"type":"integer"}},"required":["file_id"]}),
        ),
        static_spec(
            "render_slide_preview",
            "office",
            false,
            "Render a visual preview of a PowerPoint slide (1-based slide_number).",
            json!({"type":"object","properties":{"file_id":{"type":"integer"},"slide_number":{"type":"integer"}},"required":["file_id","slide_number"]}),
        ),
        static_spec(
            "render_visual_block",
            "home",
            false,
            "Render a rich interactive chart, table, diagram or KPI grid inside the AI response with 1-click export to Drive.",
            json!({
                "type":"object",
                "properties":{
                    "visualKind":{"type":"string","enum":["chart","table","diagram","kpi_grid"]},
                    "title":{"type":"string"},
                    "chartType":{"type":"string","enum":["bar","line","area","pie"]},
                    "labels":{"type":"array","items":{"type":"string"}},
                    "series":{"type":"array","items":{"type":"object","properties":{"name":{"type":"string"},"values":{"type":"array","items":{"type":"number"}},"tone":{"type":"string"}}}},
                    "columns":{"type":"array","items":{"type":"string"}},
                    "rows":{"type":"array","items":{"type":"array","items":{"type":"string"}}},
                    "diagramSource":{"type":"string"}
                },
                "required":["visualKind","title"]
            }),
        ),
    ]
}

fn write_specs() -> Vec<ToolSpec> {
    vec![static_spec(
        "add_slide_image",
        "office",
        true,
        "Insert a photo from Drive (image_file_id) into a PowerPoint presentation (file_id) on slide_number.",
        json!({"type":"object","properties":{"file_id":{"type":"integer"},"image_file_id":{"type":"integer"},"slide_number":{"type":"integer"},"caption":{"type":"string"}},"required":["file_id","image_file_id","slide_number"]}),
    )]
}

pub static ALL_SPECS: LazyLock<Vec<ToolSpec>> = LazyLock::new(|| {
    let mut specs = file_read_specs();
    specs.extend(write_specs());
    specs
});

pub fn render_visual_block(args: &Value) -> Result<ToolOutcome, String> {
    let title = args["title"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or("missing title")?
        .to_owned();
    let visual_kind = match args["visualKind"].as_str().unwrap_or("table") {
        "chart" => AiVisualKind::Chart,
        "diagram" => AiVisualKind::Diagram,
        "kpi_grid" => AiVisualKind::KpiGrid,
        _ => AiVisualKind::Table,
    };
    let labels = string_list(&args["labels"]);
    let columns = string_list(&args["columns"]);
    let rows: Vec<Vec<String>> = args["rows"]
        .as_array()
        .map(|arr| arr.iter().map(string_list).collect())
        .unwrap_or_default();
    let series: Vec<AiChartSeries> = args["series"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|item| AiChartSeries {
                    name: item["name"].as_str().unwrap_or("Series").to_owned(),
                    values: item["values"]
                        .as_array()
                        .map(|vals| vals.iter().filter_map(Value::as_f64).collect())
                        .unwrap_or_default(),
                    tone: item["tone"].as_str().map(str::to_owned),
                })
                .collect()
        })
        .unwrap_or_default();
    let block = AiBlock::Visual(AiVisualBlock {
        visual_kind,
        title: title.clone(),
        chart_type: args["chartType"].as_str().map(str::to_owned),
        labels,
        series,
        columns,
        rows,
        diagram_source: args["diagramSource"].as_str().map(str::to_owned),
        exportable: true,
    });
    Ok(ToolOutcome {
        summary: format!("Visualisierung „{title}“ erstellt"),
        content: json!({"rendered": true, "title": title}).to_string(),
        images: Vec::new(),
        blocks: vec![block],
    })
}

fn string_list(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|v| match v {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                })
                .collect()
        })
        .unwrap_or_default()
}
