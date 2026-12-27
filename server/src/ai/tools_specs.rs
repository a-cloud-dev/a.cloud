use std::borrow::Cow;
use std::sync::LazyLock;

use acloud_api::{AiBlock, AiChartSeries, AiTold, AiVisualBlock, AiVisualKind};
use acloud_tools::{Refused, named};
use serde_json::{Value, json};

use crate::ai::providers::ToolSpec;
use crate::ai::tools::ToolOutcome;

const SHARED: [&str; 2] = ["search_suite", "find_photos"];

fn shared(name: &str) -> Option<ToolSpec> {
    let tool = named(name)?;
    Some(ToolSpec {
        name: Cow::Borrowed(tool.name),
        app: Cow::Borrowed(tool.app),
        write: tool.writes,
        description: Cow::Borrowed(tool.about),
        parameters: tool.input.clone(),
    })
}

fn drawing() -> ToolSpec {
    ToolSpec {
        name: Cow::Borrowed("render_visual_block"),
        app: Cow::Borrowed("home"),
        write: false,
        description: Cow::Borrowed(
            "Render a rich interactive chart, table, diagram or KPI grid inside the AI response with 1-click export to Drive.",
        ),
        parameters: json!({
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
    }
}

fn specs() -> Vec<ToolSpec> {
    let mut all: Vec<ToolSpec> = SHARED.iter().filter_map(|name| shared(name)).collect();
    all.push(drawing());
    all
}

pub static ALL_SPECS: LazyLock<Vec<ToolSpec>> = LazyLock::new(specs);

pub fn render_visual_block(args: &Value) -> Result<ToolOutcome, Refused> {
    let title = args["title"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| Refused::Invalid("missing title".to_owned()))?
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
        content: json!({"rendered": true, "title": title}).to_string(),
        told: AiTold::Drawn { title },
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
