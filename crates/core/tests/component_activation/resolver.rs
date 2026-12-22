use acloud_core::plugins::{
    ArtifactRef, ComponentCandidate, ComponentEdge, ComponentImport, MAX_COMPONENT_DEPTH,
    MAX_COMPONENT_NODES, ResolveError, resolve_components,
};

fn node(plugin: &str, imports: &[(&str, bool)], exports: &[&str]) -> ComponentCandidate {
    ComponentCandidate {
        artifact: ArtifactRef::new(plugin, format!("digest-{plugin}")),
        trusted: true,
        enabled: true,
        imports: imports
            .iter()
            .map(|(interface, required)| ComponentImport::new(*interface, *required))
            .collect(),
        exports: exports.iter().map(|id| (*id).to_owned()).collect(),
    }
}

fn edge(consumer: &str, interface: &str, provider: &str) -> ComponentEdge {
    ComponentEdge {
        consumer: consumer.to_owned(),
        consumer_digest: format!("digest-{consumer}"),
        interface: interface.to_owned(),
        provider: provider.to_owned(),
        provider_digest: format!("digest-{provider}"),
    }
}

fn pair(import: &str, export: &str) -> Result<(), ResolveError> {
    resolve_components(
        &[
            node("app", &[(import, true)], &[]),
            node("lib", &[], &[export]),
        ],
        &[edge("app", import, "lib")],
    )
    .map(|_| ())
}

#[test]
fn version_compatibility_table() {
    for (import, export, compatible) in [
        ("1.0.0", "1.0.0", true),
        ("1.2.0", "1.2.1", true),
        ("1.2.0", "1.9.0", true),
        ("1.2.1", "1.2.0", false),
        ("1.2.0", "2.0.0", false),
        ("2.0.0", "1.9.0", false),
        ("0.1.0", "0.1.3", true),
        ("0.1.3", "0.1.0", false),
        ("0.1.0", "0.2.0", false),
        ("0.0.1", "0.0.1", true),
        ("0.0.1", "0.0.2", false),
        ("0.0.2", "0.0.1", false),
        ("0.0.1", "0.1.1", false),
        ("1.0.0-rc.1", "1.0.0-rc.1", true),
        ("1.0.0-rc.1", "1.0.0", false),
        ("1.0.0", "1.1.0-rc.1", false),
        ("1.0.0+a", "1.0.0+b", true),
    ] {
        let import = format!("vendor:pkg/query@{import}");
        let export = format!("vendor:pkg/query@{export}");
        let outcome = pair(&import, &export);
        if compatible {
            assert_eq!(outcome, Ok(()), "{import} <- {export}");
        } else {
            assert!(
                matches!(outcome, Err(ResolveError::IncompatibleVersion { .. })),
                "{import} <- {export}: {outcome:?}"
            );
        }
    }
}

#[test]
fn a_diamond_orders_providers_before_consumers() -> Result<(), ResolveError> {
    let nodes = [
        node("app", &[("v:p/b@1.0.0", true), ("v:p/c@1.0.0", true)], &[]),
        node("b", &[("v:p/d@1.0.0", true)], &["v:p/b@1.0.0"]),
        node("c", &[("v:p/d@1.0.0", true)], &["v:p/c@1.0.0"]),
        node("d", &[], &["v:p/d@1.0.0"]),
    ];
    let edges = [
        edge("app", "v:p/b@1.0.0", "b"),
        edge("app", "v:p/c@1.0.0", "c"),
        edge("b", "v:p/d@1.0.0", "d"),
        edge("c", "v:p/d@1.0.0", "d"),
    ];
    let graph = resolve_components(&nodes, &edges)?;
    let order: Vec<&str> = graph.order.iter().map(|a| a.plugin.as_str()).collect();
    assert_eq!(order, ["d", "b", "c", "app"]);
    assert_eq!(graph.edges.len(), 4);
    Ok(())
}

#[test]
fn two_versions_of_one_interface_bind_to_different_providers() -> Result<(), ResolveError> {
    let graph = resolve_components(
        &[
            node("app", &[("v:p/q@1.0.0", true), ("v:p/q@2.0.0", true)], &[]),
            node("old", &[], &["v:p/q@1.4.0"]),
            node("new", &[], &["v:p/q@2.0.0"]),
        ],
        &[
            edge("app", "v:p/q@1.0.0", "old"),
            edge("app", "v:p/q@2.0.0", "new"),
        ],
    )?;
    let bound: Vec<(&str, &str)> = graph
        .edges
        .iter()
        .map(|e| (e.provider.as_str(), e.export.as_str()))
        .collect();
    assert_eq!(bound, [("old", "v:p/q@1.4.0"), ("new", "v:p/q@2.0.0")]);
    Ok(())
}

#[test]
fn a_cycle_reports_its_path() {
    let outcome = resolve_components(
        &[
            node("a", &[("v:p/b@1.0.0", true)], &["v:p/a@1.0.0"]),
            node("b", &[("v:p/c@1.0.0", true)], &["v:p/b@1.0.0"]),
            node("c", &[("v:p/a@1.0.0", false)], &["v:p/c@1.0.0"]),
        ],
        &[
            edge("a", "v:p/b@1.0.0", "b"),
            edge("b", "v:p/c@1.0.0", "c"),
            edge("c", "v:p/a@1.0.0", "a"),
        ],
    );
    let path = ["a", "b", "c", "a"].map(str::to_owned).to_vec();
    assert_eq!(outcome, Err(ResolveError::Cycle { path }));
}

#[test]
fn required_imports_fail_typed_and_optional_ones_stay_unbound() {
    let app = |required| node("app", &[("v:p/q@1.0.0", required)], &[]);
    let lib = node("lib", &[], &["v:p/q@1.0.0"]);
    assert!(matches!(
        resolve_components(&[app(true)], &[]),
        Err(ResolveError::MissingProvider { .. })
    ));
    assert!(matches!(
        resolve_components(&[app(true), lib.clone()], &[]),
        Err(ResolveError::UnapprovedEdge { provider, .. }) if provider == "lib"
    ));
    let unbound = resolve_components(&[app(false), lib.clone()], &[]);
    assert!(unbound.is_ok_and(|graph| graph.edges.is_empty() && graph.order.len() == 2));
    assert!(resolve_components(&[app(false)], &[]).is_ok());
    let twin = node("twin", &[], &["v:p/q@1.0.0"]);
    let approved = [
        edge("app", "v:p/q@1.0.0", "lib"),
        edge("app", "v:p/q@1.0.0", "twin"),
    ];
    for required in [true, false] {
        assert_eq!(
            resolve_components(&[app(required), lib.clone(), twin.clone()], &approved),
            Err(ResolveError::AmbiguousProvider {
                consumer: "app".to_owned(),
                interface: "v:p/q@1.0.0".to_owned(),
                providers: vec!["lib".to_owned(), "twin".to_owned()],
            })
        );
    }
}

#[test]
fn an_approval_for_another_digest_does_not_count() {
    let mut stale = edge("app", "v:p/q@1.0.0", "lib");
    stale.provider_digest = "digest-older".to_owned();
    assert!(matches!(
        resolve_components(
            &[
                node("app", &[("v:p/q@1.0.0", true)], &[]),
                node("lib", &[], &["v:p/q@1.0.0"]),
            ],
            &[stale],
        ),
        Err(ResolveError::UnapprovedEdge { .. })
    ));
}

#[test]
fn disabled_untrusted_duplicate_and_malformed_candidates_are_refused() {
    let mut disabled = node("lib", &[], &[]);
    disabled.enabled = false;
    assert_eq!(
        resolve_components(&[disabled], &[]),
        Err(ResolveError::DisabledPlugin {
            plugin: "lib".to_owned()
        })
    );
    let mut untrusted = node("lib", &[], &[]);
    untrusted.trusted = false;
    assert!(matches!(
        resolve_components(&[untrusted], &[]),
        Err(ResolveError::UntrustedArtifact { .. })
    ));
    assert!(matches!(
        resolve_components(&[node("lib", &[], &[]), node("lib", &[], &[])], &[]),
        Err(ResolveError::DuplicatePlugin { .. })
    ));
    for malformed in ["query", "v:p/q", "v:p/q@one", "v/q@1.0.0", "v:p@1.0.0"] {
        assert!(matches!(
            resolve_components(&[node("lib", &[], &[malformed])], &[]),
            Err(ResolveError::InvalidInterface { .. })
        ));
    }
}

fn chain(length: usize) -> (Vec<ComponentCandidate>, Vec<ComponentEdge>) {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    for index in 0..length {
        let name = format!("n{index:03}");
        let export = format!("v:p/i{index}@1.0.0");
        let next = format!("v:p/i{}@1.0.0", index + 1);
        let imports = [(next.as_str(), false)];
        nodes.push(node(&name, &imports, &[&export]));
        if index + 1 < length {
            edges.push(edge(&name, &next, &format!("n{:03}", index + 1)));
        }
    }
    (nodes, edges)
}

#[test]
fn depth_and_node_limits_are_enforced() {
    let (nodes, edges) = chain(MAX_COMPONENT_DEPTH + 1);
    assert!(resolve_components(&nodes, &edges).is_ok());
    let (nodes, edges) = chain(MAX_COMPONENT_DEPTH + 2);
    assert!(matches!(
        resolve_components(&nodes, &edges),
        Err(ResolveError::TooDeep { .. })
    ));
    let many: Vec<_> = (0..=MAX_COMPONENT_NODES)
        .map(|index| node(&format!("n{index:03}"), &[], &[]))
        .collect();
    assert_eq!(
        resolve_components(&many, &[]),
        Err(ResolveError::TooManyNodes {
            count: MAX_COMPONENT_NODES + 1
        })
    );
}
