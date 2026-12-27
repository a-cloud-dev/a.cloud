pub(crate) mod wire;

use acloud_base::Tx;
use acloud_mail::{Draft, Error, File, Order, Owner, Person, Submitted};
use acloud_rights::{
    Call as Invocation, Error as CapabilityError, Result as CapabilityResult, Rights,
};
use sqlx::PgPool;

use crate::{AppBlobs, CallBlobs};

const OWN_ADDRESS: &str = "SELECT display_name, email FROM users
    WHERE id = $1 AND email_confirmed AND email <> ''";
const MAX_ASKED: usize = 50;
const MAX_ATTACHMENTS: usize = 20;
const MAX_ATTACHED: usize = 20 * 1024 * 1024;

pub async fn fail_overdue_mail(tx: &mut Tx, app: &str) -> acloud_base::Result<()> {
    acloud_mail::fail_overdue(tx.conn().await?, app).await
}

pub(crate) struct Attachment {
    blob: String,
    content_id: Option<String>,
}

pub(crate) struct Request {
    identity: String,
    draft: Draft,
    attachments: Vec<Attachment>,
}

#[derive(Clone)]
pub struct OutgoingMail {
    db: PgPool,
    rights: Rights,
    blobs: AppBlobs,
}

fn refused(error: Error) -> CapabilityError {
    match error {
        Error::Invalid(reason) => CapabilityError::Invalid(reason.into()),
        Error::Limit(reason) => CapabilityError::Limit(reason.into()),
        Error::Sent => CapabilityError::Conflict("it has been sent".into()),
        Error::Base(error) => error.into(),
    }
}

fn number(id: &str) -> CapabilityResult<i64> {
    id.parse().map_err(|_| CapabilityError::NotFound)
}

impl OutgoingMail {
    pub(crate) fn new(rights: Rights, blobs: AppBlobs) -> Self {
        Self {
            db: rights.db().clone(),
            rights,
            blobs,
        }
    }

    async fn owner<'a>(&self, by: &'a Invocation) -> CapabilityResult<Owner<'a>> {
        let user = self.rights.person(by).await?;
        Ok(Owner {
            user,
            app: &by.plugin,
        })
    }

    async fn sender(&self) -> CapabilityResult<Option<String>> {
        let server = acloud_mail::server(&mut *self.db.acquire().await?).await?;
        Ok(server.map(|server| server.sender))
    }

    async fn own_address(&self, user: i64) -> CapabilityResult<Option<Person>> {
        let found: Option<(String, String)> = sqlx::query_as(OWN_ADDRESS)
            .bind(user)
            .fetch_optional(&self.db)
            .await?;
        Ok(found.map(|(name, address)| Person { name, address }))
    }

    async fn identity(&self, by: &Invocation) -> CapabilityResult<Option<Person>> {
        let owner = self.owner(by).await?;
        match self.sender().await? {
            Some(_) => self.own_address(owner.user).await,
            None => Ok(None),
        }
    }

    async fn submissions(
        &self,
        by: &Invocation,
        ids: &[String],
    ) -> CapabilityResult<Vec<Submitted>> {
        let owner = self.owner(by).await?;
        if ids.len() > MAX_ASKED {
            return Err(CapabilityError::Limit("at most 50 at once".into()));
        }
        let ids: Vec<i64> = ids
            .iter()
            .map(|id| number(id))
            .collect::<CapabilityResult<_>>()?;
        Ok(acloud_mail::submissions(&mut *self.db.acquire().await?, owner, &ids).await?)
    }

    async fn files(
        &self,
        (by, call): (&Invocation, &CallBlobs),
        wanted: Vec<Attachment>,
    ) -> CapabilityResult<Vec<File>> {
        if wanted.len() > MAX_ATTACHMENTS {
            return Err(CapabilityError::Limit("at most 20 attachments".into()));
        }
        let mut files = Vec::with_capacity(wanted.len());
        let mut size = 0;
        for Attachment { blob, content_id } in wanted {
            let found = self.blobs.find(by, &blob, call).await?;
            size += usize::try_from(found.size).unwrap_or(usize::MAX);
            if size > MAX_ATTACHED {
                let most = "attachments are 20 MiB at most";
                return Err(CapabilityError::Limit(most.into()));
            }
            files.push(File {
                data: self.blobs.whole(by, &blob, call).await?,
                name: found.name,
                media_type: found.media_type,
                content_id,
            });
        }
        Ok(files)
    }

    async fn queued(
        &self,
        (by, call): (&Invocation, &CallBlobs),
        owner: Owner<'_>,
        request: Request,
        order: Order<'_>,
    ) -> CapabilityResult<i64> {
        let sender = self.sender().await?.ok_or(CapabilityError::Unavailable)?;
        let author = self
            .own_address(owner.user)
            .await?
            .filter(|own| own.address.eq_ignore_ascii_case(&request.identity))
            .ok_or(CapabilityError::Denied)?;
        let draft = Draft {
            files: self.files((by, call), request.attachments).await?,
            ..request.draft
        };
        let letter = acloud_mail::compose(&sender, &author, &draft).map_err(refused)?;
        let c = &mut *self.db.acquire().await?;
        acloud_mail::put(c, owner, letter, order)
            .await
            .map_err(refused)
    }

    async fn send(
        &self,
        (by, call): (&Invocation, &CallBlobs),
        request: Request,
        order: Order<'_>,
    ) -> CapabilityResult<Submitted> {
        let owner = self.owner(by).await?;
        let earlier = acloud_mail::find(&mut *self.db.acquire().await?, owner, order.key).await?;
        let id = match earlier {
            Some(id) => id,
            None => self.queued((by, call), owner, request, order).await?,
        };
        acloud_mail::submissions(&mut *self.db.acquire().await?, owner, &[id])
            .await?
            .pop()
            .ok_or(CapabilityError::Unavailable)
    }

    async fn cancel(&self, by: &Invocation, id: &str) -> CapabilityResult<()> {
        let owner = self.owner(by).await?;
        acloud_mail::cancel(&mut *self.db.acquire().await?, owner, number(id)?)
            .await
            .map_err(refused)
    }
}
