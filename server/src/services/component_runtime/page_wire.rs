use std::collections::HashMap;

use acloud_core::capabilities::LiveSubject;
use acloud_platform::PluginBlob;
use acloud_runtime::Val;

use crate::support::plugin_page::{
    PageAnswer, Presentation, ShownFile, ShownPage, Source, Watched,
};

const MAX_WATCHED: usize = 20;
const MAX_ONLY: usize = 16;
const MAX_NAME: usize = 64;
const MAX_ID: usize = 200;

pub(crate) struct PageVisit {
    pub(crate) method: &'static str,
    pub(crate) path: String,
    pub(crate) query: String,
    pub(crate) input: String,
    pub(crate) only: Vec<String>,
    pub(crate) files: Vec<PluginBlob>,
}

pub(super) fn visit_value(visit: PageVisit) -> Val {
    let only = visit.only.into_iter().map(Val::String).collect();
    let fields = [
        ("method", Val::Enum(visit.method.to_owned())),
        ("path", Val::String(visit.path)),
        ("query", Val::String(visit.query)),
        ("input", Val::String(visit.input)),
        (
            "files",
            Val::List(visit.files.into_iter().map(blob).collect()),
        ),
        ("only", Val::List(only)),
        ("visitor", Val::Option(None)),
    ];
    Val::Record(fields.map(|(name, value)| (name.to_owned(), value)).into())
}

fn blob(file: PluginBlob) -> Val {
    let fields = [
        ("id", Val::String(file.id)),
        ("name", Val::String(file.name)),
        ("media-type", Val::String(file.media_type)),
        ("size", Val::U64(file.size)),
    ];
    Val::Record(fields.map(|(name, value)| (name.to_owned(), value)).into())
}

pub(super) fn answer(results: Vec<Val>) -> Option<PageAnswer> {
    let [Val::Variant(case, payload)] = <[Val; 1]>::try_from(results).ok()? else {
        return None;
    };
    let payload = payload.map(|value| *value);
    Some(match (case.as_str(), payload) {
        ("page", Some(page)) => PageAnswer::Page(shown(page)?),
        ("redirect", Some(Val::String(path))) => PageAnswer::Redirect(path),
        ("data", Some(Val::String(value))) => PageAnswer::Data(value),
        ("done", None) => PageAnswer::Done,
        ("invalid", Some(Val::List(failures))) => {
            PageAnswer::Invalid(failures.into_iter().map(failure).collect::<Option<_>>()?)
        }
        ("not-found", None) => PageAnswer::NotFound,
        ("denied", None) => PageAnswer::Denied,
        ("failed", None) => PageAnswer::Failed,
        _ => return None,
    })
}

fn shown(page: Val) -> Option<ShownPage> {
    let Val::Record(fields) = page else {
        return None;
    };
    let mut found = ShownPage::default();
    for (name, value) in fields {
        match (name.as_str(), value) {
            ("name", Val::String(text)) => found.name = text,
            ("props", Val::String(text)) => found.props = text,
            ("files", Val::List(files)) => {
                found.files = files.into_iter().map(shown_file).collect::<Option<_>>()?;
            }
            ("watch", Val::List(watched)) if watched.len() <= MAX_WATCHED => {
                found.watch = watched.into_iter().map(watch).collect::<Option<_>>()?;
            }
            _ => return None,
        }
    }
    Some(found)
}

fn watch(value: Val) -> Option<Watched> {
    let mut fields = record(value)?;
    let mut about = record(fields.remove("about")?)?;
    let (Some(Val::String(kind)), Some(Val::String(id))) =
        (about.remove("kind"), about.remove("id"))
    else {
        return None;
    };
    let Val::List(names) = fields.remove("only")? else {
        return None;
    };
    let is_short = |text: &str, most: usize| (1..=most).contains(&text.len());
    let only: Vec<String> = names
        .into_iter()
        .map(|name| match name {
            Val::String(name) if is_short(&name, MAX_NAME) => Some(name),
            _ => None,
        })
        .collect::<Option<_>>()?;
    let is_allowed = is_short(&kind, MAX_NAME) && is_short(&id, MAX_ID) && only.len() <= MAX_ONLY;
    is_allowed.then_some(Watched {
        about: LiveSubject { kind, id },
        only,
    })
}

fn record(value: Val) -> Option<HashMap<String, Val>> {
    match value {
        Val::Record(fields) => Some(fields.into_iter().collect()),
        _ => None,
    }
}

fn shown_file(value: Val) -> Option<ShownFile> {
    let mut fields = record(value)?;
    let Some(Val::String(key)) = fields.remove("key") else {
        return None;
    };
    let source = source(fields.remove("source")?)?;
    let Some(Val::Enum(presentation)) = fields.remove("presentation") else {
        return None;
    };
    let presentation = match presentation.as_str() {
        "inline" => Presentation::Inline,
        "thumbnail" => Presentation::Thumbnail,
        "download" => Presentation::Download,
        _ => return None,
    };
    Some(ShownFile {
        key,
        source,
        presentation,
    })
}

fn source(value: Val) -> Option<Source> {
    let Val::Variant(case, Some(payload)) = value else {
        return None;
    };
    let Val::String(id) = *payload else {
        return None;
    };
    match case.as_str() {
        "blob" => Some(Source::Blob(id)),
        "file" => id.parse().ok().map(Source::File),
        _ => None,
    }
}

fn failure(value: Val) -> Option<(String, String)> {
    let Val::Tuple(parts) = value else {
        return None;
    };
    match <[Val; 2]>::try_from(parts).ok()? {
        [Val::String(field), Val::String(reason)] => Some((field, reason)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_with_an_unknown_case_or_shape_is_refused() {
        let variant = |case: &str, payload: Option<Val>| {
            vec![Val::Variant(case.to_owned(), payload.map(Box::new))]
        };

        assert!(matches!(
            answer(variant("done", None)),
            Some(PageAnswer::Done)
        ));
        assert!(answer(variant("teapot", None)).is_none());
        assert!(answer(variant("redirect", Some(Val::Bool(true)))).is_none());
        assert!(answer(Vec::new()).is_none());
    }
}
