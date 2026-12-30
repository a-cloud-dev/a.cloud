use acloud_api::{
    IamAccessCheckView, IamCatalogueView, IamResourceOption, IamRuleView, IamWhatCanView,
    IamWhoCanEntry, Person,
};
use acloud_core::Cloud;
use acloud_core::iam::{Client, Principal};
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use serde_json::{Value, json};

use crate::http::Result;
use crate::support::props::{every_group, lazy_page};
use crate::support::{Account, by, iam_views as views};

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct ResourceInput {
    #[validate(required.message("required"), one_of("system", "space", "page", "project", "plugin"))]
    pub kind: String,
    pub id: i64,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct PrincipalInput {
    #[validate(required.message("required"), one_of("user", "group"))]
    pub kind: String,
    pub id: i64,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct RuleInput {
    #[validate(required.message("required"), max_length(120).message("max_length::max"))]
    pub name: String,
    #[validate(max_length(1000).message("max_length::max"))]
    pub description: Option<String>,
    #[validate(required.message("required"), one_of("allow", "deny"))]
    pub effect: String,
    pub actions: Vec<String>,
    pub principal: Option<PrincipalInput>,
    pub scope: Option<ResourceInput>,
    #[validate(required.message("required"), one_of("always", "role_below"))]
    pub condition: String,
    pub condition_role: Option<String>,
    pub enabled: bool,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct CheckInput {
    pub user_id: i64,
    #[validate(required.message("required"))]
    pub action: String,
    pub resource: ResourceInput,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct WhoCanInput {
    #[validate(required.message("required"))]
    pub action: String,
    pub resource: ResourceInput,
}

fn request(input: RuleInput) -> acloud_api::IamRuleRequest {
    acloud_api::IamRuleRequest {
        name: input.name,
        description: input.description,
        effect: input.effect,
        actions: input.actions,
        principal: input.principal.map(|p| acloud_api::IamPrincipalView {
            kind: p.kind,
            id: p.id,
        }),
        scope: input.scope.map(reference),
        condition: input.condition,
        condition_role: input.condition_role,
        enabled: input.enabled,
    }
}

fn reference(input: ResourceInput) -> acloud_api::IamResourceRef {
    acloud_api::IamResourceRef {
        kind: input.kind,
        id: input.id,
    }
}

pub async fn page(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    arrived: Request,
) -> Result<Page> {
    let actor = account.user.id;
    let client = by::client(&arrived);
    let rules_client = client.clone();
    let (for_catalogue, for_rules, for_groups) = (
        Cloud::clone(&cloud),
        Cloud::clone(&cloud),
        Cloud::clone(&cloud),
    );
    let props = lazy_page(
        &["resources", "people"],
        choices(Cloud::clone(&cloud), actor, client),
    )
    .with(
        "catalogue",
        inertia::lazy(async move || catalogue(&for_catalogue).await),
    )
    .with(
        "rules",
        inertia::lazy(async move || rules(&for_rules, actor, rules_client).await),
    )
    .with(
        "groups",
        inertia::lazy(async move || every_group(&for_groups).await),
    );

    Ok(inertia::render("admin/Permissions", props))
}

async fn catalogue(cloud: &Cloud) -> laravel::Result<IamCatalogueView> {
    Ok(views::catalogue(&cloud.app_rights.plugin_kinds().await?))
}

async fn rules(cloud: &Cloud, actor: i64, client: Client) -> laravel::Result<Vec<IamRuleView>> {
    let rules = cloud
        .iam
        .list_rules(&by::person(cloud, actor, client))
        .await?;
    Ok(rules.iter().map(views::rule).collect())
}

async fn choices(cloud: Cloud, actor: i64, client: Client) -> Result<Value> {
    let choices = cloud
        .iam
        .choices(&by::person(&cloud, actor, client))
        .await?;
    let resources: Vec<IamResourceOption> = choices.resources.iter().map(views::option).collect();
    let people: Vec<Person> = choices.people.iter().map(views::person).collect();

    Ok(json!({ "resources": resources, "people": people }))
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    input: ValidRequest<RuleInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let fields = views::rule_fields(&request(input))?;
    cloud
        .iam
        .create_rule(
            &by::person(&cloud, account.user.id, by::client(&arrived)),
            &fields,
        )
        .await?;

    Ok(Redirect::back())
}

pub async fn update(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    input: ValidRequest<RuleInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let fields = views::rule_fields(&request(input))?;
    cloud
        .iam
        .update_rule(
            &by::person(&cloud, account.user.id, by::client(&arrived)),
            id,
            &fields,
        )
        .await?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    arrived: Request,
) -> Result<Redirect> {
    cloud
        .iam
        .delete_rule(
            &by::person(&cloud, account.user.id, by::client(&arrived)),
            id,
        )
        .await?;

    Ok(Redirect::back())
}

pub async fn check(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    input: ValidRequest<CheckInput>,
) -> Result<Json<IamAccessCheckView>> {
    let (input, arrived) = input.into_parts();
    let resource = views::resource(&reference(input.resource))?;
    let found = cloud
        .iam
        .explain(
            &by::person(&cloud, account.user.id, by::client(&arrived)),
            input.user_id,
            &input.action,
            resource,
        )
        .await?;

    Ok(Json(views::explanation(&found)))
}

pub async fn who_can(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    input: ValidRequest<WhoCanInput>,
) -> Result<Json<Vec<IamWhoCanEntry>>> {
    let (input, arrived) = input.into_parts();
    let resource = views::resource(&reference(input.resource))?;
    let found = cloud
        .iam
        .who_can(
            &by::person(&cloud, account.user.id, by::client(&arrived)),
            &input.action,
            resource,
        )
        .await?;

    Ok(Json(found.iter().map(views::who_can).collect()))
}

pub async fn what_can(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    arrived: Request,
) -> Result<Json<IamWhatCanView>> {
    let found = cloud
        .iam
        .what_can(
            &by::person(&cloud, account.user.id, by::client(&arrived)),
            id,
        )
        .await?;

    Ok(Json(views::what_can(&found)))
}

pub async fn delete_left_thing(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    arrived: Request,
) -> Result<Redirect> {
    let by = by::person(&cloud, account.user.id, by::client(&arrived));
    cloud.app_rights.delete_left(&by, id).await?;

    Ok(Redirect::back())
}

pub async fn take_back(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    arrived: Request,
) -> Result<Redirect> {
    let by = by::person(&cloud, account.user.id, by::client(&arrived));
    cloud.app_rights.take_back(&by, id).await?;

    Ok(Redirect::back())
}

pub async fn name_plugin_manager(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    input: ValidRequest<PrincipalInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let manager = Principal::parse(&input.kind, input.id)?;
    cloud
        .app_rights
        .name_plugin_manager(
            &by::person(&cloud, account.user.id, by::client(&arrived)),
            id,
            manager,
        )
        .await?;

    Ok(Redirect::back())
}
