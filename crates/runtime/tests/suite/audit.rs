#[tokio::test(flavor = "multi_thread")]
async fn every_rejected_call_is_recorded_exactly_once() {
    let limits = acloud_runtime::Limits {
        max_value_bytes: 64,
        ..acloud_runtime::Limits::default()
    };
    let world = crate::world::World::new(limits).await;
    let front = crate::fixtures::plus("front", 1);
    world.prepare("g", &[("a", &front)], &[]).await.unwrap();
    let good = || crate::world::call("g", "a", "front", 1);
    let mut unknown_function = good();
    unknown_function.function = "missing".into();
    let mut too_many = good();
    too_many.args.push(acloud_runtime::Val::U32(2));
    let mut too_large = good();
    too_large.args = vec![acloud_runtime::Val::String("x".repeat(100))];
    let rejected = [
        crate::world::call("nowhere", "a", "front", 1),
        crate::world::call("g", "nobody", "front", 1),
        unknown_function,
        too_many,
        too_large,
    ];

    for (count, call) in rejected.into_iter().enumerate() {
        let outcome = world.run(call).await;
        let entries = world.audit.entries();
        assert_eq!(entries.len(), count + 1, "{outcome:?}");
        assert_eq!(Err(entries[count].outcome.clone().unwrap_err()), outcome);
    }
}
