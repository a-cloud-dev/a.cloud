use super::{
    Capabilities, CapabilityError, CapabilityResult, CollectionView, Held, Invocation, number,
};
use crate::collections::{
    CollectionPatch, Grantee, Kind, NewCollection, Role, ShareEntry, home_uri,
};
use crate::secret::random_token;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CollectionDetails {
    pub name: String,
    pub description: String,
    pub color: String,
    pub timezone: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareGrantee {
    User(i64),
    Group(i64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionShare {
    pub id: String,
    pub grantee: ShareGrantee,
    pub name: String,
    pub role: Role,
}

fn share(entry: ShareEntry) -> CollectionShare {
    let (grantee, name) = match entry.grantee {
        Grantee::User {
            id, display_name, ..
        } => (ShareGrantee::User(id), display_name),
        Grantee::Group { id, name } => (ShareGrantee::Group(id), name),
    };
    CollectionShare {
        id: entry.id.to_string(),
        grantee,
        name,
        role: entry.role,
    }
}

fn home(actor: i64, held: &Held) -> String {
    if held.collection.owner_id == actor {
        held.collection.uri.clone()
    } else {
        home_uri(&held.collection.uri, &held.owner_username)
    }
}

fn require_name(name: &str) -> CapabilityResult<()> {
    if name.trim().is_empty() {
        return Err(CapabilityError::Invalid("a name is needed".into()));
    }
    Ok(())
}

impl Capabilities {
    pub async fn create_collection(
        &self,
        invocation: &Invocation,
        kind: Kind,
        details: CollectionDetails,
    ) -> CapabilityResult<CollectionView> {
        let actor = self.require_user(invocation).await?;
        require_name(&details.name)?;
        let new = NewCollection {
            uri: random_token(12).to_lowercase(),
            display_name: details.name,
            description: details.description,
            color: details.color,
            timezone: details.timezone,
            components: Vec::new(),
        };
        let created = self.dav.collections.create(actor, kind, new).await?;
        let held = self.held_one(actor, &created.id.to_string()).await?;
        Ok(held.view())
    }

    pub async fn update_collection(
        &self,
        invocation: &Invocation,
        collection: &str,
        details: CollectionDetails,
    ) -> CapabilityResult<CollectionView> {
        let actor = self.require_user(invocation).await?;
        require_name(&details.name)?;
        let held = self.held_one(actor, collection).await?;
        if !(held.role.can_manage() && held.grants.manage) {
            return Err(CapabilityError::Denied);
        }
        let patch = CollectionPatch {
            display_name: Some(details.name),
            description: Some(details.description),
            color: Some(details.color),
            timezone: Some(details.timezone),
        };
        let owner = held.collection.owner_id;
        self.dav
            .collections
            .update(owner, held.kind(), &held.collection.uri, patch)
            .await?;
        Ok(self.held_one(actor, collection).await?.view())
    }

    pub async fn delete_collection(
        &self,
        invocation: &Invocation,
        collection: &str,
    ) -> CapabilityResult<()> {
        let actor = self.require_user(invocation).await?;
        let held = self.held_one(actor, collection).await?;
        if held.role != Role::Owner {
            return Err(CapabilityError::Denied);
        }
        self.dav
            .collections
            .delete(actor, held.kind(), &held.collection.uri)
            .await?;
        Ok(())
    }

    pub async fn collection_shares(
        &self,
        invocation: &Invocation,
        collection: &str,
    ) -> CapabilityResult<Vec<CollectionShare>> {
        let actor = self.require_user(invocation).await?;
        let held = self.held_one(actor, collection).await?;
        let found = self
            .dav
            .collections
            .shares_of(actor, held.kind(), &home(actor, &held))
            .await?;
        Ok(found.into_iter().map(share).collect())
    }

    pub async fn share_collection(
        &self,
        invocation: &Invocation,
        collection: &str,
        grantee: ShareGrantee,
        role: Role,
    ) -> CapabilityResult<CollectionShare> {
        let actor = self.require_user(invocation).await?;
        let held = self.held_one(actor, collection).await?;
        let (collections, kind, home) = (&self.dav.collections, held.kind(), home(actor, &held));
        let id = match grantee {
            ShareGrantee::User(user) => {
                collections
                    .share_with_user(actor, kind, &home, user, role)
                    .await?
            }
            ShareGrantee::Group(group) => {
                collections
                    .share_with_group(actor, kind, &home, group, role)
                    .await?
            }
        };
        let id = id.to_string();
        self.collection_shares(invocation, collection)
            .await?
            .into_iter()
            .find(|share| share.id == id)
            .ok_or(CapabilityError::NotFound)
    }

    pub async fn unshare_collection(
        &self,
        invocation: &Invocation,
        collection: &str,
        share: &str,
    ) -> CapabilityResult<()> {
        let actor = self.require_user(invocation).await?;
        let found = self.collection_shares(invocation, collection).await?;
        if !found.iter().any(|one| one.id == share) {
            return Err(CapabilityError::NotFound);
        }
        self.dav.collections.unshare(actor, number(share)?).await?;
        Ok(())
    }

    pub async fn leave_collection(
        &self,
        invocation: &Invocation,
        collection: &str,
    ) -> CapabilityResult<()> {
        let actor = self.require_user(invocation).await?;
        let held = self.held_one(actor, collection).await?;
        self.dav
            .collections
            .leave(actor, held.kind(), &home(actor, &held))
            .await?;
        Ok(())
    }
}
