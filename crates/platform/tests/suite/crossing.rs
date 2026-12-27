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

async fn timed(env: &Env, call: impl Fn() -> Call) -> Duration {
    let mut took = Vec::new();
    let rounds = number("CROSSING_ROUNDS", 5);
    for _ in 0..rounds {
        let budget = Budget {
            timeout: Duration::from_secs(30),
            fuel: 1_000_000_000,
            value_bytes: Some(number("CROSSING_MIB", 8) * MIB + MIB),
        };
        let asked = call();
        let start = Instant::now();
        let reply = env
            .runtime
            .invoke(asked, budget, CancellationToken::new())
            .await
            .unwrap();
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

fn probe(env: &Env, function: &str, args: Vec<Val>) -> Call {
    let mut call = env.invocation(NOTES, env.ada, MAIN, &[]);
    call.function = function.into();
    call.args = args;
    call
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement, run on request: CROSSING=none|write|read|answer|request"]
async fn bytes_across() {
    let which = std::env::var("CROSSING").unwrap();
    let env = Env::new().await;
    let pieces = number("CROSSING_PIECES", 16).to_string();
    let fill: &[&str] = &["fill", &pieces];
    let size = number("CROSSING_MIB", 8) * MIB;
    let steps = |steps: &[&[&str]]| env.invocation(NOTES, env.ada, MAIN, steps);
    let body = || Val::List(vec![Val::U8(7); size]);
    let took = match which.as_str() {
        "write" => timed(&env, || steps(&[fill])).await,
        "read" => timed(&env, || steps(&[fill, &["drain"]])).await,
        "answer" => {
            let length = Val::U32(u32::try_from(size).unwrap());
            timed(&env, || probe(&env, "give", vec![length.clone()])).await
        }
        "request" => timed(&env, || probe(&env, "take", vec![body()])).await,
        _ => Duration::ZERO,
    };
    writeln!(std::io::stdout(), "crossing {which}: median {took:?}").unwrap();
}
