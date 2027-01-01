use acloud_api::{
    ManagePlanView, OfferedSettings, PlannedAction, PlannedApp, PlannedChange, PlannedMark,
    PlannedPart, PlannedPool, PlannedSource,
};
use serde_json::Value;

use super::door::No;
use super::file::Variables;

const MARK_LENGTH: usize = 64;
const SENT: &str = ", sent only to ";

const TURNING: [std::ops::RangeInclusive<char>; 2] =
    ['\u{202a}'..='\u{202e}', '\u{2066}'..='\u{2069}'];

pub(super) fn plain(text: &str) -> String {
    let is_hidden = |one: char| one.is_control() || TURNING.iter().any(|all| all.contains(&one));
    text.chars()
        .map(|one| if is_hidden(one) { ' ' } else { one })
        .collect()
}

pub(super) fn is_mark(text: &str) -> bool {
    text.len() == MARK_LENGTH
        && text
            .bytes()
            .all(|one| matches!(one, b'0'..=b'9' | b'a'..=b'f'))
}

fn coming_from(says: &str, variable: &str) -> String {
    match says.split_once(SENT) {
        Some((what, host)) => format!("{what} from {variable}{SENT}{host}"),
        None => format!("{says} from {variable}"),
    }
}

pub(super) fn with_variables(view: ManagePlanView, variables: &Variables) -> ManagePlanView {
    let named = |app: &str, one: PlannedChange| {
        let is_written = one.part == PlannedPart::Secret && one.mark != PlannedMark::Remove;
        let from = variables.get(&(app.to_owned(), one.name.clone()));
        match from.filter(|_| is_written) {
            Some(from) => PlannedChange {
                says: coming_from(&one.says, from),
                ..one
            },
            None => one,
        }
    };
    let apps = view.apps.into_iter().map(|app| PlannedApp {
        changes: app
            .changes
            .into_iter()
            .map(|one| named(&app.app, one))
            .collect(),
        ..app
    });
    ManagePlanView {
        apps: apps.collect(),
        ..view
    }
}

pub(super) fn refusal(no: &No) -> Vec<String> {
    let sentences = no.sentences.iter().map(|sentence| plain(sentence));
    let points = no.sentences.iter().map(|one| format!("  - {}", plain(one)));
    match (no.refusal.as_deref(), no.sentences.as_slice()) {
        (None, _) => sentences.collect(),
        (Some(""), [only]) => vec![format!("Refused: {}", plain(only))],
        (Some(""), _) => [String::from("Refused:")]
            .into_iter()
            .chain(points)
            .collect(),
        (Some(why), _) => {
            let first = format!("Refused: {}", plain(why));
            [first].into_iter().chain(points).collect()
        }
    }
}

const fn sign(mark: PlannedMark) -> &'static str {
    match mark {
        PlannedMark::Add => "+",
        PlannedMark::Change => "~",
        PlannedMark::Remove => "-",
    }
}

fn change(one: &PlannedChange) -> String {
    format!("      {} {}", sign(one.mark), one.says)
}

fn heading(app: &PlannedApp) -> String {
    let from = app.from.as_deref().unwrap_or_default();
    let to = app.to.as_deref().unwrap_or_default();
    let name = &app.name;
    let what = match app.action {
        PlannedAction::Install => format!("  + {name} {to}: install"),
        PlannedAction::Update => format!("  ~ {name} {from} -> {to}"),
        PlannedAction::Change => format!("  ~ {name} {to}: change"),
        PlannedAction::Remove => format!("  - {name} {from}: remove"),
        PlannedAction::Nothing => format!("    {name} {to}: nothing to do"),
    };
    let source = app.source.as_deref().unwrap_or("not recorded");
    format!("{what}, source {source}")
}

fn widening(app: &PlannedApp) -> impl Iterator<Item = &PlannedChange> {
    app.changes.iter().filter(|one| one.widens)
}

fn trust(source: &PlannedSource) -> [String; 3] {
    [
        format!("  source {}: its apps may run here", source.id),
        "      They must be signed with this key. Compare all of it:".to_owned(),
        source.public_key.clone(),
    ]
}

fn more_rights(view: &ManagePlanView) -> Vec<String> {
    let trusted = view.sources.iter().filter(|one| one.is_newly_trusted);
    let mut lines: Vec<String> = trusted.flat_map(trust).collect();
    for app in &view.apps {
        let mut new = widening(app).peekable();
        if new.peek().is_some() {
            lines.push(format!("  {}", app.name));
            lines.extend(new.map(change));
        }
    }
    lines
}

fn pool(one: &PlannedPool) -> String {
    let PlannedPool { pool, running, .. } = one;
    let before = one.from.unwrap_or_default();
    let wanted = one.to.unwrap_or_default();
    match one.mark {
        Some(PlannedMark::Add) => {
            format!("  + pool {pool} (trial): servers wanted {wanted} ({running} running)")
        }
        Some(PlannedMark::Change) => {
            format!(
                "  ~ pool {pool} (trial): servers wanted {before} -> {wanted} ({running} running)"
            )
        }
        Some(PlannedMark::Remove) => format!("  - pool {pool} (trial): remove"),
        None => format!("    pool {pool} (trial): nothing to do ({running} of {wanted} running)"),
    }
}

pub(super) fn to_start(view: &ManagePlanView) -> Vec<String> {
    let lacking = view.pools.iter().filter_map(|one| {
        let PlannedPool { pool, running, .. } = one;
        let wanted = one.to.filter(|wanted| running < wanted)?;
        Some(plain(&format!(
            "The pool {pool} has {running} of {wanted} servers running. Start the others with \
             ACLOUD_POOL={pool}."
        )))
    });
    lacking.collect()
}

fn changes(view: &ManagePlanView) -> Vec<String> {
    let sources = view.sources.iter();
    let sources = sources.map(|one| format!("  {} source {} {}", sign(one.mark), one.id, one.url));
    let mut lines: Vec<String> = sources.collect();
    lines.extend(view.pools.iter().map(pool));
    for app in &view.apps {
        lines.push(heading(app));
        let others = app.changes.iter().filter(|one| !one.widens);
        lines.extend(others.map(change));
        lines.extend(app.notes.iter().map(|note| format!("      Note: {note}")));
    }
    lines
}

fn summary(view: &ManagePlanView) -> String {
    let count = |wanted: &[PlannedAction]| {
        let all = view.apps.iter();
        all.filter(|app| wanted.contains(&app.action)).count()
    };
    let mut parts = Vec::new();
    for (number, what) in [
        (count(&[PlannedAction::Install]), "install"),
        (
            count(&[PlannedAction::Update, PlannedAction::Change]),
            "change",
        ),
        (count(&[PlannedAction::Remove]), "remove"),
    ] {
        let noun = match (parts.is_empty(), number) {
            (true, 1) => " app",
            (true, _) => " apps",
            _ => "",
        };
        if number > 0 {
            parts.push(format!("{number}{noun} to {what}"));
        }
    }
    let mut sentences = Vec::new();
    match view.sources.len() {
        0 => {}
        1 => sentences.push("1 source to set up.".to_owned()),
        many => sentences.push(format!("{many} sources to set up.")),
    }
    let is_changing = |mark: fn(&PlannedMark) -> bool| {
        let marks = view.pools.iter().filter_map(|pool| pool.mark);
        marks.filter(mark).count()
    };
    for (number, what) in [
        (is_changing(|one| *one != PlannedMark::Remove), "set up"),
        (is_changing(|one| *one == PlannedMark::Remove), "remove"),
    ] {
        match number {
            0 => {}
            1 => sentences.push(format!("1 pool to {what}.")),
            many => sentences.push(format!("{many} pools to {what}.")),
        }
    }
    if !parts.is_empty() {
        sentences.push(format!("{}.", parts.join(", ")));
    }
    let wider = view
        .apps
        .iter()
        .filter(|app| widening(app).next().is_some());
    match wider.count() {
        0 => sentences.push("None gets more rights.".to_owned()),
        1 => sentences.push("1 needs more rights.".to_owned()),
        many => sentences.push(format!("{many} need more rights.")),
    }
    sentences.join(" ")
}

pub(super) fn plan(view: &ManagePlanView) -> Vec<String> {
    let rights = more_rights(view);
    let mut lines = Vec::new();
    if !rights.is_empty() {
        lines.push("More rights".to_owned());
        lines.extend(rights);
        lines.push(String::new());
    }
    let changes = changes(view);
    if !changes.is_empty() {
        lines.push("Changes".to_owned());
        lines.extend(changes);
    }
    lines.extend(view.notes.iter().map(|note| format!("Note: {note}")));
    if view.is_changing {
        lines.push(String::new());
        lines.push(summary(view));
    }
    lines.iter().map(|line| plain(line)).collect()
}

pub(super) fn settings(offered: &OfferedSettings) -> Vec<[String; 5]> {
    let rows = offered.settings.iter().map(|one| {
        let default = match &one.default {
            Value::Null => String::new(),
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        let required = if one.required { "yes" } else { "no" };
        [
            &one.name,
            &one.kind,
            &default,
            &required.to_owned(),
            &one.meaning,
        ]
        .map(|cell| plain(cell))
    });
    rows.collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn view(says: &str) -> ManagePlanView {
        let change = |mark: &str, part: &str, says: &str, widens: bool| json!({ "mark": mark, "part": part, "name": "x", "says": says, "widens": widens });
        let app = |name: &str, action: &str, changes: Value| json!({ "app": name, "name": name, "source": (name != "maps").then_some("own"), "action": action, "from": "1.0.0", "to": "1.1.0", "digest": null, "changes": changes, "notes": [] });
        serde_json::from_value(json!({
            "version": 1, "seen": "ab", "revision": 1, "isChanging": true, "notes": [],
            "sources": [{ "id": "own", "mark": "add", "url": "https://apps.example.org", "publicKey": "cd".repeat(32), "isNewlyTrusted": true }],
            "apps": [
                app("chat", "install", json!([change("add", "permission", says, true)])),
                app("mail", "update", json!([change("change", "setting", "setting days: 30 -> 14", false)])),
                app("maps", "remove", json!([])),
            ]
        }))
        .expect("a plan")
    }

    #[test]
    fn a_plan_begins_with_the_rights_and_ends_with_the_numbers() {
        let lines = plan(&view("Read its settings (config)"));

        assert_eq!(lines[0], "More rights");
        assert_eq!(lines[3], "cd".repeat(32));
        assert_eq!(lines[5], "      + Read its settings (config)");
        assert!(
            lines.contains(&"  ~ mail 1.0.0 -> 1.1.0, source own".to_owned()),
            "{lines:?}"
        );
        assert!(lines.contains(&"  - maps 1.0.0: remove, source not recorded".to_owned()));
        assert!(lines.contains(&"      ~ setting days: 30 -> 14".to_owned()));
        let last =
            "1 source to set up. 1 app to install, 1 to change, 1 to remove. 1 needs more rights.";
        assert_eq!(lines.last().map(String::as_str), Some(last));
    }

    #[test]
    fn text_of_an_app_cannot_forge_a_line_or_reach_the_terminal() {
        let lines = plan(&view("Read\n+ nothing\u{1b}[2J\u{202e}more"));

        assert_eq!(lines[5], "      + Read + nothing [2J more");
    }

    #[test]
    fn a_mark_has_one_form() {
        assert!(is_mark(&"0a".repeat(32)));
        for wrong in ["", "ab", &"0A".repeat(32), &"\u{1b}[".repeat(32)] {
            assert!(!is_mark(wrong), "{wrong:?}");
        }
    }

    #[test]
    fn a_refusal_names_each_reason_on_its_own_line() {
        let no = |refusal: Option<&str>, sentences: &[&str]| No {
            refusal: refusal.map(str::to_owned),
            sentences: sentences.iter().map(ToString::to_string).collect(),
            is_passing: false,
        };
        assert_eq!(refusal(&no(None, &["No file."])), ["No file."]);
        assert_eq!(refusal(&no(Some(""), &["One."])), ["Refused: One."]);
        let two = refusal(&no(Some(""), &["One.", "Two."]));
        assert_eq!(two, ["Refused:", "  - One.", "  - Two."]);
        let why = refusal(&no(Some("Not this key:"), &["mail"]));
        assert_eq!(why, ["Refused: Not this key:", "  - mail"]);
    }
}
