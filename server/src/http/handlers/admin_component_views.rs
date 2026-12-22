use acloud_api::{
    ComponentArtifactView, ComponentEdgeView, ComponentGenerationView, ComponentPlanView,
    ComponentRuntimeView,
};
use acloud_core::plugins::{ArtifactRef, BoundEdge, ComponentError, ComponentPlan, Generation};

use crate::http::Failure;
use crate::services::component_runtime::{PROVIDER_OFF, RuntimeFailure, Status};

pub(super) fn plan(plan: ComponentPlan) -> ComponentPlanView {
    ComponentPlanView {
        revision: plan.revision,
        order: plan.graph.order.into_iter().map(artifact).collect(),
        edges: plan.graph.edges.into_iter().map(edge).collect(),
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
        foreign @ (ComponentError::ForeignPublisher { .. } | ComponentError::AdmissionRefused) => {
            Failure::from(laravel::abort_with(409, foreign.to_string()))
        }
        unknown @ (ComponentError::UnknownArtifact { .. }
        | ComponentError::UnknownGeneration { .. }) => {
            Failure::invalid("generation", unknown.to_string())
        }
        refused @ (ComponentError::NotDeclared | ComponentError::UnsupportedCapability { .. }) => {
            Failure::invalid("capability", refused.to_string())
        }
        ComponentError::Core(error) => error.into(),
    }
}

pub(super) fn runtime_failure(error: RuntimeFailure) -> Failure {
    use acloud_runtime::Error as Engine;

    let status = match error {
        RuntimeFailure::Component(error) => return component_failure(error),
        RuntimeFailure::Core(error) => return error.into(),
        RuntimeFailure::Prepare(Engine::Incompatible(reason)) => {
            return Failure::invalid("generation", format!("cannot be prepared: {reason}"));
        }
        RuntimeFailure::Prepare(error) => {
            tracing::error!(%error, "cannot prepare a component generation");
            return Failure::invalid("generation", "cannot be prepared");
        }
        RuntimeFailure::Call(Engine::Denied(ref reason)) if reason == PROVIDER_OFF => 503,
        RuntimeFailure::Call(Engine::Denied(_)) => 403,
        RuntimeFailure::Call(Engine::Deadline) => 504,
        RuntimeFailure::Call(
            Engine::Overloaded(_) | Engine::Unavailable(_) | Engine::Cancelled,
        )
        | RuntimeFailure::NotServing
        | RuntimeFailure::Stopped => 503,
        RuntimeFailure::Call(Engine::Budget(_) | Engine::Trap(_) | Engine::Incompatible(_))
        | RuntimeFailure::Malformed => 502,
        RuntimeFailure::NoEndpoint => 404,
        RuntimeFailure::Corrupt => 500,
    };
    if status >= 500 {
        tracing::warn!(%error, status, "component call failed");
    }
    Failure::from(laravel::abort(status))
}
