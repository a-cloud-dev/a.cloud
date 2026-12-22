use super::markup;
use acloud_core::mail::parse_address;
use mail_builder::MessageBuilder;
use mail_builder::headers::address::Address;

pub const MAX_SUBJECT_CHARS: usize = 998;
pub const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_PEOPLE: usize = 100;
const MAX_REFERENCES: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposeError(pub &'static str);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recipient {
    pub name: String,
    pub address: String,
}

#[derive(Clone, Debug)]
pub struct Attachment {
    pub name: String,
    pub content_type: String,
    pub data: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct Outgoing {
    pub from: Recipient,
    pub to: Vec<Recipient>,
    pub cc: Vec<Recipient>,
    pub bcc: Vec<Recipient>,
    pub subject: String,
    pub body: String,
    pub message_id: String,
    pub date: i64,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
    pub attachments: Vec<Attachment>,
    pub inline_images: Vec<Attachment>,
}

fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_owned()
}

pub fn recipient(text: &str) -> Result<Recipient, ComposeError> {
    let text = text.trim();
    let (name, address) = match (text.rfind('<'), text.ends_with('>')) {
        (Some(open), true) => (
            plain(text[..open].trim().trim_matches('"')),
            text[open + 1..text.len() - 1].trim(),
        ),
        _ => (String::new(), text),
    };
    let parsed = parse_address(address).map_err(|_| ComposeError("address"))?;
    Ok(Recipient {
        name,
        address: parsed.canonical(),
    })
}

fn listed(people: &[Recipient]) -> Vec<Address<'static>> {
    people
        .iter()
        .map(|person| {
            if person.name.is_empty() {
                Address::new_address(None::<String>, person.address.clone())
            } else {
                Address::new_address(Some(person.name.clone()), person.address.clone())
            }
        })
        .collect()
}

pub fn validate(outgoing: &Outgoing) -> Result<(), ComposeError> {
    if outgoing.to.len() + outgoing.cc.len() + outgoing.bcc.len() == 0 {
        return Err(ComposeError("recipients"));
    }
    Ok(())
}

fn check(outgoing: &Outgoing) -> Result<(), ComposeError> {
    let count = outgoing.to.len() + outgoing.cc.len() + outgoing.bcc.len();
    if count > MAX_PEOPLE {
        return Err(ComposeError("too_many_recipients"));
    }
    if outgoing.subject.chars().count() > MAX_SUBJECT_CHARS || outgoing.body.len() > MAX_BODY_BYTES
    {
        return Err(ComposeError("too_long"));
    }
    Ok(())
}

pub fn build(outgoing: &Outgoing, with_bcc: bool) -> Result<Vec<u8>, ComposeError> {
    check(outgoing)?;
    let mut builder = MessageBuilder::new()
        .message_id(outgoing.message_id.clone())
        .date(outgoing.date)
        .from(listed(std::slice::from_ref(&outgoing.from)))
        .subject(plain(&outgoing.subject))
        .text_body(markup::to_plain(
            &outgoing.body.replace("\r\n", "\n").replace('\r', "\n"),
        ))
        .html_body(markup::to_html(
            &outgoing.body,
            outgoing.inline_images.len(),
        ));
    if !outgoing.to.is_empty() {
        builder = builder.to(listed(&outgoing.to));
    }
    if !outgoing.cc.is_empty() {
        builder = builder.cc(listed(&outgoing.cc));
    }
    if with_bcc && !outgoing.bcc.is_empty() {
        builder = builder.bcc(listed(&outgoing.bcc));
    }
    if let Some(parent) = &outgoing.in_reply_to {
        builder = builder.in_reply_to(parent.clone());
    }
    if !outgoing.references.is_empty() {
        let skip = outgoing.references.len().saturating_sub(MAX_REFERENCES);
        builder = builder.references(outgoing.references[skip..].to_vec());
    }
    for (index, image) in outgoing.inline_images.iter().enumerate() {
        builder = builder.inline(
            image.content_type.clone(),
            format!("inline{}", index + 1),
            image.data.clone(),
        );
    }
    for attachment in &outgoing.attachments {
        builder = builder.attachment(
            attachment.content_type.clone(),
            plain(&attachment.name),
            attachment.data.clone(),
        );
    }
    builder.write_to_vec().map_err(|_| ComposeError("build"))
}
