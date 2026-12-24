use acloud::http::Response;
use acloud::prelude::*;
use acloud::serve::Served;

const NOTES: &str = "/remote.php/dav/notes";
const PROBE: &str = "/notes-sync";
const XML: &str = "application/xml; charset=utf-8";
const PAGE: &str = "<!doctype html><title>x</title><script>document.title='ran'</script><p>page</p>";

#[derive(Table)]
pub struct Note {
    pub id: Id,
    pub owner: String,
    pub name: String,
    pub body: String,
}

fn kept(owner: &str, name: &str) -> Result<Option<Note>> {
    Note::query()
        .filter(Note::OWNER.eq(owner.to_owned()))
        .filter(Note::NAME.eq(name.to_owned()))
        .first()
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn list(request: &Served, owner: &str) -> Result<Response> {
    let notes = Note::query()
        .filter(Note::OWNER.eq(owner.to_owned()))
        .order_by("name")
        .all()?;
    let base = request.path.trim_end_matches('/');
    let rows: String = notes
        .iter()
        .map(|note| {
            format!(
                "<d:response><d:href>{}</d:href></d:response>",
                escaped(&format!("{base}/{}", note.name))
            )
        })
        .collect();
    let body = format!("<d:multistatus xmlns:d=\"DAV:\">{rows}</d:multistatus>");
    Ok(Response::new(207, XML, body))
}

fn keep(request: Served, owner: String, name: &str) -> Result<Response> {
    let body = String::from_utf8(request.body).map_err(|_| Error::invalid("a note is text"))?;
    let status = match kept(&owner, name)? {
        Some(note) => {
            Note { body, ..note }.update()?;
            204
        }
        None => {
            let name = name.to_owned();
            Note::insert(NewNote { owner, name, body })?;
            201
        }
    };
    Ok(Response::new(status, "text/plain", Vec::new()))
}

fn moved(request: &Served, note: Note) -> Result<Response> {
    let target = request.header("destination").unwrap_or_default();
    let name = target.rsplit('/').next().unwrap_or_default().to_owned();
    Note { name, ..note }.update()?;
    let mut answer = Response::new(201, "text/plain", Vec::new());
    answer.headers.push(("location".to_owned(), target.to_owned()));
    Ok(answer)
}

fn notes(request: Served, name: Option<String>) -> Result<Response> {
    let owner = me()?.id;
    let Some(name) = name else {
        return match request.method.as_str() {
            "PROPFIND" | "REPORT" => list(&request, &owner),
            _ => Ok(Response::new(405, "text/plain", Vec::new())),
        };
    };
    if request.method == "PUT" {
        return keep(request, owner, &name);
    }
    let note = kept(&owner, &name)?.ok_or_else(Error::not_found)?;
    match request.method.as_str() {
        "GET" | "HEAD" => Ok(Response::new(200, "text/plain; charset=utf-8", note.body)),
        "MOVE" => moved(&request, note),
        "DELETE" => {
            Note::delete(note.id)?;
            Ok(Response::new(204, "text/plain", Vec::new()))
        }
        _ => Ok(Response::new(405, "text/plain", Vec::new())),
    }
}

fn echo(request: &Served) -> Response {
    let headers: String = request
        .headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}\n"))
        .collect();
    let size = request
        .upload
        .as_ref()
        .map_or(request.body.len() as u64, |upload| upload.size);
    let body = format!(
        "{} {} {}\nbytes: {size}\n{headers}",
        request.method, request.path, request.query
    );
    Response::new(200, "text/plain; charset=utf-8", body)
}

fn hostile() -> Response {
    let mut answer = Response::new(200, "text/javascript", "self.taken = true");
    let sent = [
        ("set-cookie", "taken=1"),
        ("refresh", "0; url=/logout"),
        ("service-worker-allowed", "/"),
        ("content-security-policy", "script-src *"),
        ("access-control-allow-origin", "*"),
        ("strict-transport-security", "max-age=0"),
        ("clear-site-data", "\"cookies\""),
        ("location", "/logout"),
    ];
    let sent = sent.map(|(name, value)| (name.to_owned(), value.to_owned()));
    answer.headers.extend(sent);
    answer
}

#[acloud::serve]
fn answer(request: Served) -> Result<Response> {
    if let Some(parts) = request.below(NOTES) {
        let name = parts.get(1).map(|name| (*name).to_owned());
        return notes(request, name);
    }
    match request.below(PROBE).as_deref() {
        Some(["hostile"]) => Ok(hostile()),
        Some(["page"]) => Ok(Response::new(200, "text/html", PAGE)),
        Some(_) => Ok(echo(&request)),
        None => Err(Error::not_found()),
    }
}
