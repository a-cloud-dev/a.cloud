use acloud_component_bindings_experiment::{
    Binding, Component, Digest, Endpoint, Interface, InvalidBinding, validate,
};

const ISSUES: Interface<'static> = Interface {
    namespace: "acloud",
    package: "projects",
    name: "issues",
    version: [0, 1, 0],
};
const SHAPE: &str = "summary: func(issue: u64) -> option<string>";

fn endpoint(tenant: &'static str, component: &'static str) -> Endpoint<'static> {
    Endpoint { tenant, component }
}

fn fixture() -> ([Component<'static, &'static str>; 2], Binding<'static>) {
    let consumer = endpoint("work", "integration");
    let provider = endpoint("work", "projects");
    (
        [
            Component {
                endpoint: consumer,
                verified_digest: Digest([1; 32]),
                required_imports: [(ISSUES, SHAPE)].into(),
                exports: [].into(),
            },
            Component {
                endpoint: provider,
                verified_digest: Digest([2; 32]),
                required_imports: [].into(),
                exports: [(ISSUES, SHAPE)].into(),
            },
        ],
        Binding {
            consumer,
            provider,
            interface: ISSUES,
            expected_provider_digest: Digest([2; 32]),
        },
    )
}

#[test]
fn accepts_explicit_acyclic_binding() {
    let (components, edge) = fixture();
    assert_eq!(validate(&components, &[edge]), Ok(()));
}

#[test]
fn rejects_duplicate_binding_and_duplicate_inventory() {
    let (mut components, edge) = fixture();
    let (_, duplicate) = fixture();
    assert_eq!(
        validate(&components, &[edge, duplicate]),
        Err(InvalidBinding::DuplicateBinding)
    );
    components[1].endpoint = components[0].endpoint;
    assert_eq!(
        validate(&components, &[]),
        Err(InvalidBinding::DuplicateComponent)
    );
}

#[test]
fn rejects_unbound_import_or_missing_provider() {
    let (components, edge) = fixture();
    assert_eq!(
        validate(&components, &[]),
        Err(InvalidBinding::UnboundRequiredImport)
    );
    assert_eq!(
        validate(&components[..1], &[edge]),
        Err(InvalidBinding::MissingProvider)
    );
}

#[test]
fn rejects_another_tenant() {
    let (mut components, mut edge) = fixture();
    edge.provider.tenant = "other";
    components[1].endpoint = edge.provider;
    assert_eq!(
        validate(&components, &[edge]),
        Err(InvalidBinding::DifferentTenant)
    );
}

#[test]
fn rejects_digest_change() {
    let (mut components, edge) = fixture();
    components[1].verified_digest = Digest([3; 32]);
    assert_eq!(
        validate(&components, &[edge]),
        Err(InvalidBinding::DigestMismatch)
    );
}

#[test]
fn rejects_inexact_version_or_shape() {
    let (mut components, edge) = fixture();
    let (_, same_edge) = fixture();
    let other_interface = Interface {
        version: [0, 2, 0],
        ..ISSUES
    };
    components[1].exports = [(other_interface, SHAPE)].into();
    assert_eq!(
        validate(&components, &[edge]),
        Err(InvalidBinding::MissingExactExport)
    );
    components[1].exports = [(ISSUES, "summary: func(issue: string)")].into();
    assert_eq!(
        validate(&components, &[same_edge]),
        Err(InvalidBinding::TypeMismatch)
    );
}

#[test]
fn rejects_cycles_even_when_every_edge_matches() {
    let (mut components, edge) = fixture();
    let back = Binding {
        consumer: edge.provider,
        provider: edge.consumer,
        interface: ISSUES,
        expected_provider_digest: Digest([1; 32]),
    };
    components[1].required_imports = [(ISSUES, SHAPE)].into();
    components[0].exports = [(ISSUES, SHAPE)].into();
    assert_eq!(
        validate(&components, &[edge, back]),
        Err(InvalidBinding::Cycle)
    );
}
