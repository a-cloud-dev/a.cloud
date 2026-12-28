use std::time::Duration;

use crate::{
    hop_bench::{Copies, load},
    hop_subjects::{Broker, Direct},
    shapes::Shape,
};

const TOLERATED: f64 = 1.2;
const ROUNDS: usize = 300;
const ATTEMPTS: usize = 3;

const SMALL_FIRST_PER_DIRECT_FIRST: f64 = 0.75;
const SMALL_REPEATED_PER_DIRECT_FIRST: f64 = if cfg!(target_arch = "x86_64") {
    0.26
} else {
    0.22
};
const RECORDS_REPEATED_PER_DIRECT_REPEATED: f64 = if cfg!(target_arch = "x86_64") {
    25.5
} else {
    18.0
};
const BYTES_REPEATED_PER_TWO_COPIES: f64 = 1.1;

struct Ratio {
    name: &'static str,
    reference: f64,
    measured: f64,
}

impl Ratio {
    fn regressed(&self) -> bool {
        self.measured > self.reference * TOLERATED
    }
}

fn median(mut ratios: Vec<f64>) -> f64 {
    ratios.sort_by(f64::total_cmp);
    ratios[ratios.len() / 2]
}

fn over(subject: Duration, control: Duration) -> f64 {
    subject.as_secs_f64() / control.as_secs_f64().max(f64::EPSILON)
}

fn typical(mut gaps: Vec<Duration>) -> Duration {
    gaps.sort_unstable();
    gaps[gaps.len() / 2]
}

async fn small() -> [Ratio; 2] {
    let (direct, broker) = (Direct::new(Shape::Small), Broker::start(Shape::Small).await);
    let (mut first, mut repeated) = (Vec::new(), Vec::new());
    for _ in 0..ROUNDS {
        let (control, _) = direct.sample().await;
        let mut gaps = broker.sample().await;
        first.push(over(gaps.remove(0), control));
        repeated.push(over(typical(gaps), control));
    }
    broker.stop().await;
    [
        Ratio {
            name: "small value, first hop",
            reference: SMALL_FIRST_PER_DIRECT_FIRST,
            measured: median(first),
        },
        Ratio {
            name: "small value, repeated hop",
            reference: SMALL_REPEATED_PER_DIRECT_FIRST,
            measured: median(repeated),
        },
    ]
}

async fn records() -> Ratio {
    let (direct, broker) = (
        Direct::new(Shape::Records),
        Broker::start(Shape::Records).await,
    );
    let mut ratios = Vec::new();
    for _ in 0..ROUNDS {
        let (_, control) = direct.sample().await;
        let mut gaps = broker.sample().await;
        gaps.remove(0);
        ratios.push(over(typical(gaps), control));
    }
    broker.stop().await;
    Ratio {
        name: "100 records, repeated hop",
        reference: RECORDS_REPEATED_PER_DIRECT_REPEATED,
        measured: median(ratios),
    }
}

async fn bytes() -> Ratio {
    let (mut copies, broker) = (Copies::new(), Broker::start(Shape::Bytes).await);
    let mut ratios = Vec::new();
    for _ in 0..ROUNDS {
        let control = copies.sample();
        let mut gaps = broker.sample().await;
        gaps.remove(0);
        ratios.push(over(typical(gaps), control));
    }
    broker.stop().await;
    Ratio {
        name: "1 MiB, repeated hop",
        reference: BYTES_REPEATED_PER_TWO_COPIES,
        measured: median(ratios),
    }
}

async fn measure() -> Vec<Ratio> {
    let mut ratios = Vec::from(small().await);
    ratios.push(records().await);
    ratios.push(bytes().await);
    ratios
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "run by cargo xtask ci in release"]
async fn no_hop_is_a_fifth_slower_than_its_reference() {
    let mut failed = Vec::new();
    for attempt in 1..=ATTEMPTS {
        println!("attempt {attempt}, load: {}", load());
        failed.clear();
        for ratio in measure().await {
            println!(
                "{}: {:.3} of its control, reference {:.3}",
                ratio.name, ratio.measured, ratio.reference
            );
            if ratio.regressed() {
                failed.push(ratio.name);
            }
        }
        if failed.is_empty() {
            return;
        }
    }
    assert!(failed.is_empty(), "slower than the reference: {failed:?}");
}

#[test]
fn more_than_a_fifth_slower_counts_as_a_regression() {
    let ratio = |measured| Ratio {
        name: "hop",
        reference: 1.0,
        measured,
    };

    assert!(!ratio(1.19).regressed());
    assert!(ratio(1.21).regressed());
    assert!(!ratio(0.5).regressed());
}
