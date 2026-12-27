use acloud_apps::OfferingApp;
use acloud_plugins::package::TOOLS_SCOPE;
use acloud_runtime::{Authorizer, Caller, Digest, EntryRequest, PluginId, Val};
use tokio_util::sync::CancellationToken;

use super::engine::{CALL_TIMEOUT, Endpoint};
use super::failure::RuntimeFailure;
use super::flight::Flight;

const TOOLS_INTERFACE: &str = "acloud:platform/assistant-tools@1.0.0";
const TOOLS_FUNCTION: &str = "call";

pub(crate) struct ToolAnswer {
    pub(crate) text: String,
    pub(crate) data: Option<String>,
}

pub(crate) enum ToolFailure {
    Invalid(String),
    Denied,
    NotFound,
    Failed(String),
}

fn text_of(value: &Val) -> Option<String> {
    match value {
        Val::String(text) => Some(text.clone()),
        _ => None,
    }
}

fn answer(found: &[(String, Val)]) -> Option<ToolAnswer> {
    let field = |name: &str| found.iter().find(|(key, _)| key == name).map(|(_, v)| v);
    let data = match field("data")? {
        Val::Option(Some(data)) => Some(text_of(data)?),
        _ => None,
    };
    Some(ToolAnswer {
        text: text_of(field("text")?)?,
        data,
    })
}

fn failure(case: &str, payload: Option<&Val>) -> ToolFailure {
    let why = payload.and_then(text_of).unwrap_or_default();
    match case {
        "invalid" => ToolFailure::Invalid(why),
        "denied" => ToolFailure::Denied,
        "not-found" => ToolFailure::NotFound,
        _ => ToolFailure::Failed(why),
    }
}

fn outcome(results: &[Val]) -> Option<Result<ToolAnswer, ToolFailure>> {
    let [Val::Result(result)] = results else {
        return None;
    };
    match result {
        Ok(Some(value)) => match value.as_ref() {
            Val::Record(fields) => answer(fields).map(Ok),
            _ => None,
        },
        Err(Some(value)) => match value.as_ref() {
            Val::Variant(case, payload) => Some(Err(failure(case, payload.as_deref()))),
            _ => None,
        },
        _ => None,
    }
}

impl Flight {
    pub(crate) async fn offering_apps(
        &self,
        caller: &Caller,
    ) -> Result<Vec<OfferingApp>, RuntimeFailure> {
        let lease = self.lease().await?;
        let engine = self.engine();
        let apps = acloud_apps::offering_apps(
            &mut *engine.cloud.connection().await?,
            caller.scope.as_str(),
            lease.serving.number,
            TOOLS_SCOPE,
        )
        .await?;
        let mut open = Vec::with_capacity(apps.len());
        for app in apps {
            let entry = EntryRequest {
                caller: caller.clone(),
                generation: lease.serving.id.clone(),
                plugin: PluginId::new(app.plugin.as_str()),
                digest: Digest::new(app.digest.clone()),
                interface: TOOLS_INTERFACE.to_owned(),
                function: TOOLS_FUNCTION.to_owned(),
            };
            if engine.authority.authorize_entry(&entry).await.is_ok() {
                open.push(app);
            }
        }
        Ok(open)
    }

    pub(crate) async fn call_tool(
        &self,
        plugin: &str,
        caller: Caller,
        (name, input): (String, String),
    ) -> Result<Result<ToolAnswer, ToolFailure>, RuntimeFailure> {
        let lease = self.lease().await?;
        let endpoint = Endpoint {
            interface: TOOLS_INTERFACE,
            function: TOOLS_FUNCTION,
            missing: "no tools",
            exported: true,
            value_bytes: None,
            timeout: CALL_TIMEOUT,
        };
        let args = vec![Val::String(name), Val::String(input)];
        let cancel = CancellationToken::new();
        let called = self
            .engine()
            .call(
                &lease,
                plugin,
                endpoint,
                caller,
                (args, Vec::new(), None),
                cancel,
            )
            .await?;
        outcome(&called.results).ok_or(RuntimeFailure::Malformed)
    }
}
