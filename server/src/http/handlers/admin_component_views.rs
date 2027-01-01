use acloud_api::{
    ComponentArtifactView, ComponentEdgeView, ComponentGenerationView, ComponentMigrationView,
    ComponentPlanView, ComponentRuntimeView, ComponentSubscriptionView, StoreOutdatedRefusal,
};
use acloud_apps::{
    ArtifactRef, BoundEdge, ComponentError, ComponentPlan, ComponentSubscription, Generation,
};
use acloud_base::Refused;
use acloud_plugins::listing::localized;
use acloud_rights::PROVIDER_OFF;
use acloud_store::Error as StoreError;

use laravel::validation::InvalidInput;

use crate::http::Failure;
use crate::services::component_runtime::{PendingMigration, RuntimeFailure, SchemaFailure, Status};

pub(super) fn plan(plan: ComponentPlan, pending: Vec<PendingMigration>) -> ComponentPlanView {
    ComponentPlanView {
        migrations: pending.into_iter().map(migration).collect(),
        revision: plan.revision,
        order: plan.graph.order.into_iter().map(artifact).collect(),
        edges: plan.graph.edges.into_iter().map(edge).collect(),
        subscriptions: plan.subscriptions.into_iter().map(subscription).collect(),
    }
}

fn subscription(found: ComponentSubscription) -> ComponentSubscriptionView {
    ComponentSubscriptionView {
        consumer: found.consumer,
        consumer_digest: found.consumer_digest,
        source: found.source,
        name: found.name,
        approved: found.approved,
        text: found.text.map(|text| localized(&text, "en", "").to_owned()),
        undeclared: found.undeclared,
    }
}

pub(super) fn generation(generation: Generation) -> ComponentGenerationView {
    ComponentGenerationView {
        generation: generation.generation,
        revision: generation.revision,
        rollback_of: generation.rollback_of,
        order: generation.graph.order.into_iter().map(artifact).collect(),
        edges: generation.graph.edges.into_iter().map(edge).collect(),
    }
}

pub(super) fn status(status: Status) -> ComponentRuntimeView {
    let count = |value: usize| u32::try_from(value).unwrap_or(u32::MAX);
    ComponentRuntimeView {
        revision: status.revision,
        active: status.active.map(generation),
        serving: status.serving,
        failure: status.failure,
        retained: status.retained,
        loaded_workloads: count(status.stats.loaded_workloads),
        running_calls: count(status.stats.running_calls),
        live_stores: count(status.stats.live_stores),
        dropped_audit_records: status.dropped_audit_records,
    }
}

fn migration(pending: PendingMigration) -> ComponentMigrationView {
    ComponentMigrationView {
        plugin: pending.plugin,
        number: pending.number,
        name: pending.name,
    }
}

fn artifact(artifact: ArtifactRef) -> ComponentArtifactView {
    ComponentArtifactView {
        plugin: artifact.plugin,
        digest: artifact.digest,
    }
}

fn edge(edge: BoundEdge) -> ComponentEdgeView {
    ComponentEdgeView {
        consumer: edge.consumer,
        consumer_digest: edge.consumer_digest,
        interface: edge.interface,
        provider: edge.provider,
        provider_digest: edge.provider_digest,
        export: edge.export,
        required: edge.required,
    }
}

pub(super) fn component_failure(error: ComponentError) -> Failure {
    match error {
        ComponentError::Resolve(problem) => Failure::invalid("generation", problem.to_string()),
        ComponentError::Conflict { .. } => Failure::invalid("revision", "conflict"),
        foreign @ (ComponentError::ForeignPublisher { .. }
        | ComponentError::OtherSource { .. }
        | ComponentError::Index(_)
        | ComponentError::LeftData { .. }
        | ComponentError::SetIsBusy
        | ComponentError::RunGivenUp
        | ComponentError::AdmissionRefused) => {
            Failure::from(laravel::abort_with(409, foreign.to_string()))
        }
        withdrawn @ ComponentError::Withdrawn { .. } => {
            Failure::invalid("plugin", withdrawn.to_string())
        }
        unknown @ (ComponentError::UnknownArtifact { .. }
        | ComponentError::UnknownGeneration { .. }) => {
            Failure::invalid("generation", unknown.to_string())
        }
        refused @ (ComponentError::NotDeclared
        | ComponentError::Claimed { .. }
        | ComponentError::UnsupportedCapability { .. }
        | ComponentError::PortTaken { .. }) => Failure::invalid("capability", refused.to_string()),
        ComponentError::Core(error) => error.into(),
        managed @ (ComponentError::Managed { .. }
        | ComponentError::InSet { .. }
        | ComponentError::NotTaken { .. }
        | ComponentError::NeedsTakeover { .. }
        | ComponentError::NeedsAllowance { .. }
        | ComponentError::Distrusted { .. }
        | ComponentError::OtherAuthor { .. }
        | ComponentError::FormerAuthor { .. }
        | ComponentError::LeftByOtherAuthor { .. }
        | ComponentError::Stopped(_)
        | ComponentError::NeedsApproval { .. }) => {
            let refused = managed.refused().map(management_refusal);
            refused.unwrap_or_else(|| Failure::from(laravel::abort(409)))
        }
    }
}

pub(crate) fn management_refusal(refused: Refused) -> Failure {
    let input = InvalidInput::new().with("management", refused.code);
    let input = refused
        .parts
        .into_iter()
        .fold(input, |input, (part, value)| input.with(part, value));
    Failure::from(laravel::Error::from(input))
}

fn needs_update(plugin: String, reason: &str) -> Failure {
    let refusal = StoreOutdatedRefusal {
        generation: format!("cannot be prepared: {plugin}: {reason}"),
        needs_update: plugin,
    };
    let input = InvalidInput::new()
        .with("generation", refusal.generation)
        .with("needsUpdate", refusal.needs_update);
    Failure::from(laravel::Error::from(input))
}

pub(crate) fn runtime_failure(error: RuntimeFailure) -> Failure {
    use acloud_runtime::Error as Engine;

    let status = match error {
        RuntimeFailure::Component(error) => return component_failure(error),
        RuntimeFailure::Core(error) => return error.into(),
        RuntimeFailure::SourcesStay { error, .. } => return runtime_failure(*error),
        RuntimeFailure::Schema(failure) => return schema_failure(failure),
        RuntimeFailure::Prepare(Engine::Incompatible(reason)) => {
            return Failure::invalid("generation", format!("cannot be prepared: {reason}"));
        }
        RuntimeFailure::Prepare(Engine::NeedsUpdate { plugin, reason }) => {
            return needs_update(plugin, &reason);
        }
        RuntimeFailure::Prepare(Engine::NotNow(reason)) => {
            return Failure::invalid("generation", reason);
        }
        RuntimeFailure::Prepare(error) => {
            tracing::error!(%error, "cannot prepare a component generation");
            return Failure::invalid("generation", "cannot be prepared");
        }
        RuntimeFailure::Call(Engine::Denied(ref reason)) if reason == PROVIDER_OFF => 503,
        RuntimeFailure::Call(Engine::Denied(_)) => 403,
        RuntimeFailure::Call(Engine::Deadline) => return crowded(&error, 504),
        RuntimeFailure::Call(Engine::Overloaded(_)) => return crowded(&error, 503),
        RuntimeFailure::Call(
            Engine::Unavailable(_) | Engine::Absent | Engine::Cancelled | Engine::NotNow(_),
        )
        | RuntimeFailure::NoApps
        | RuntimeFailure::NotServing
        | RuntimeFailure::Stopped => 503,
        RuntimeFailure::Call(
            Engine::Budget(_)
            | Engine::Trap(_)
            | Engine::Incompatible(_)
            | Engine::Outdated(_)
            | Engine::NeedsUpdate { .. }
            | Engine::Refused(_)
            | Engine::TransactionOpen,
        )
        | RuntimeFailure::Malformed => 502,
        RuntimeFailure::NoEndpoint => 404,
        RuntimeFailure::Corrupt | RuntimeFailure::Capability(_) | RuntimeFailure::Lifecycle(_) => {
            500
        }
    };
    if status >= 500 {
        tracing::warn!(%error, status, "component call failed");
    }
    Failure::from(laravel::abort(status))
}

fn crowded(error: &RuntimeFailure, status: u16) -> Failure {
    tracing::warn!(%error, status, "an app has no room or time for a call");
    Failure::crowded(status)
}

fn schema_failure(failure: SchemaFailure) -> Failure {
    match failure.error {
        StoreError::Invalid(_) | StoreError::Limit(_) => {
            Failure::invalid("migrations", failure.to_string())
        }
        StoreError::Conflict(_) => Failure::from(laravel::abort_with(409, failure.to_string())),
        StoreError::Denied | StoreError::Base(acloud_base::Error::Forbidden) => {
            Failure::from(laravel::abort(403))
        }
        StoreError::Refused(refused) => management_refusal(*refused),
        StoreError::NotFound => Failure::from(laravel::abort(404)),
        StoreError::Unavailable | StoreError::Base(_) => {
            tracing::error!(%failure, "a plugin database is unavailable");
            Failure::from(laravel::abort(503))
        }
    }
}
