use acloud_runtime::*;

use crate::{
    shapes::{self, PAYLOAD, Shape},
    world::{World, call},
};

async fn copying(limits: Limits) -> std::sync::Arc<World> {
    let world = World::new(limits).await;
    let (front, back) = (
        shapes::consumer(Shape::Bytes),
        shapes::provider(Shape::Bytes),
    );
    world
        .prepare("g", &[("a", &front), ("b", &back)], &[("a", "shape", "b")])
        .await
        .unwrap();
    world
}

#[tokio::test(flavor = "multi_thread")]
async fn a_list_of_bytes_crosses_whole_and_counts_as_before() {
    let exact = Limits {
        max_value_bytes: PAYLOAD as usize + 8,
        ..Limits::default()
    };
    let short = Limits {
        max_value_bytes: PAYLOAD as usize + 7,
        ..Limits::default()
    };

    let fits = copying(exact)
        .await
        .number(call("g", "a", "front", 2))
        .await;
    let refused = copying(short).await;
    let result = refused.number(call("g", "a", "front", 1)).await;

    assert_eq!(fits, Ok(2 * PAYLOAD));
    assert_eq!(result, Err(Error::Budget(Resource::ValueSize)));
    let records = refused.audit.records();
    assert_eq!(records[0].outcome, Err(Error::Budget(Resource::ValueSize)));
    assert_eq!(records[0].fuel_used, 0);
}
