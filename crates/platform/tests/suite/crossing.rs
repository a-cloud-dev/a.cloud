use std::io::Write;
use std::time::{Duration, Instant};

use acloud_runtime::{Budget, Call, Val};
use tokio_util::sync::CancellationToken;

use crate::drive::MAIN;
use crate::harness::{Env, NOTES};

const MIB: usize = 1024 * 1024;
fn number(name: &str, standard: usize) -> usize {
    std::env::var(name).map_or(standard, |found| found.parse().unwrap())
}

async fn timed(env: &Env, call: impl Fn() -> (Call, Option<Vec<u8>>)) -> Duration {
    let mut took = Vec::new();
    let rounds = number("CROSSING_ROUNDS", 5);
    for _ in 0..rounds {
        let budget = Budget {
            timeout: Duration::from_secs(30),
            fuel: 1_000_000_000,
            value_bytes: Some(number("CROSSING_MIB", 8) * MIB + MIB),
        };
        let (asked, block) = call();
        let start = Instant::now();
        let cancel = CancellationToken::new();
        let called = match block {
            Some(block) => {
                env.runtime
                    .invoke_carrying(asked, Some(block), budget, cancel, None)
                    .await
            }
            None => env.runtime.invoke(asked, budget, cancel).await,
        };
        let reply = called.unwrap();
        took.push(start.elapsed());
        if let [Val::List(lines)] = reply.results.as_slice()
            && let Some(Val::String(line)) = lines.first()
        {
            assert!(line.starts_with("ok:"), "{line}");
        }
    }
    took.sort_unstable();
    took[rounds / 2]
}

fn handler(env: &Env, interface: &str, fields: Vec<(&str, Val)>) -> Call {
    let mut call = env.invocation(NOTES, env.ada, MAIN, &[]);
    call.interface = interface.into();
    call.function = "handle".into();
    let fields = fields
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect();
    call.args = vec![Val::Record(fields)];
    call
}

fn text(found: &str) -> Val {
    Val::String(found.into())
}

fn delivery(env: &Env) -> Call {
    let fields = vec![
        ("name", text("measured")),
        ("about", text("measured")),
        ("body", Val::List(Vec::new())),
        ("attempt", Val::U32(1)),
    ];
    handler(env, "acloud:platform/webhook-handler@1.0.0", fields)
}

fn served(env: &Env, length: usize) -> Call {
    let body = Val::Variant("text".into(), Some(Box::new(text(""))));
    let fields = vec![
        ("method", text("GET")),
        ("path", text("/")),
        ("query", text(&length.to_string())),
        ("headers", Val::List(Vec::new())),
        ("body", body),
    ];
    handler(env, "acloud:serve/handler@1.0.0", fields)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement, run on request: CROSSING=none|write|read|answer|request"]
async fn bytes_across() {
    let which = std::env::var("CROSSING").unwrap();
    let env = Env::new().await;
    let pieces = number("CROSSING_PIECES", 16).to_string();
    let fill: &[&str] = &["fill", &pieces];
    let size = number("CROSSING_MIB", 8) * MIB;
    let steps = |steps: &[&[&str]]| (env.invocation(NOTES, env.ada, MAIN, steps), None);
    let took = match which.as_str() {
        "write" => timed(&env, || steps(&[fill])).await,
        "read" => timed(&env, || steps(&[fill, &["drain"]])).await,
        "answer" => timed(&env, || (served(&env, size), Some(Vec::new()))).await,
        "request" => timed(&env, || (delivery(&env), Some(vec![7; size]))).await,
        _ => Duration::ZERO,
    };
    writeln!(std::io::stdout(), "crossing {which}: median {took:?}").unwrap();
}
