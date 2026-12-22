use std::{
    hint::black_box,
    process::Command,
    time::{Duration, Instant},
};

use crate::{
    hop_subjects::{Broker, Direct},
    shapes::{PAYLOAD, Shape},
};

fn rounds(shape: Shape) -> usize {
    match shape {
        Shape::Small => 600,
        Shape::Records => 400,
        Shape::Bytes => 100,
    }
}

pub fn report(name: &str, mut samples: Vec<Duration>) {
    samples.sort_unstable();
    let at = |percent: usize| samples[(samples.len() - 1) * percent / 100];
    println!(
        "{name}: n={} p50={:.2}us p99={:.2}us",
        samples.len(),
        at(50).as_secs_f64() * 1e6,
        at(99).as_secs_f64() * 1e6
    );
}

pub fn load() -> String {
    let output = Command::new("uptime").output().unwrap();
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

pub struct Copies {
    source: Vec<u8>,
    middle: Vec<u8>,
    last: Vec<u8>,
}

impl Copies {
    pub fn new() -> Self {
        let size = PAYLOAD as usize;
        Self {
            source: vec![1; size],
            middle: vec![0; size],
            last: vec![0; size],
        }
    }

    pub fn sample(&mut self) -> Duration {
        let begun = Instant::now();
        self.middle.copy_from_slice(black_box(&self.source));
        self.last.copy_from_slice(black_box(&self.middle));
        black_box(&self.last);
        begun.elapsed()
    }
}

trait Native {
    fn run(&self, data: &[u8]) -> u32;
}

struct Length;

impl Native for Length {
    fn run(&self, data: &[u8]) -> u32 {
        data.len() as u32
    }
}

fn native() {
    let service: Box<dyn Native> = Box::new(Length);
    let data = vec![1u8; PAYLOAD as usize];
    let mut calls = Vec::new();
    for _ in 0..2000 {
        let begun = Instant::now();
        for _ in 0..1000 {
            black_box(black_box(&service).run(black_box(&data)));
        }
        calls.push(begun.elapsed() / 1000);
    }
    report("native trait call", calls);
    let mut plain = Copies::new();
    let copies = (0..500).map(|_| plain.sample()).collect();
    report("two memory copies of 1 MiB", copies);
}

async fn linked(shape: Shape) {
    let direct = Direct::new(shape);
    let (mut first, mut repeated) = (Vec::new(), Vec::new());
    for _ in 0..rounds(shape) {
        let (once, again) = direct.sample().await;
        first.push(once);
        repeated.push(again);
    }
    report(&format!("direct link {} first", shape.name()), first);
    report(&format!("direct link {} repeated", shape.name()), repeated);
}

async fn broker(shape: Shape) {
    let broker = Broker::start(shape).await;
    let (mut first, mut repeated) = (Vec::new(), Vec::new());
    for _ in 0..rounds(shape) {
        let mut gaps = broker.sample().await.into_iter();
        first.extend(gaps.next());
        repeated.extend(gaps);
    }
    report(&format!("broker {} first", shape.name()), first);
    report(&format!("broker {} repeated", shape.name()), repeated);
    broker.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "benchmark: run in release with --ignored --nocapture"]
async fn hop_benchmark() {
    println!("load before: {}", load());
    native();
    for shape in Shape::ALL {
        linked(shape).await;
        broker(shape).await;
    }
    println!("load after: {}", load());
}
