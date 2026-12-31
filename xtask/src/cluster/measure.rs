use super::compose::Compose;
use super::far::Far;
use super::load::{Crowd, Plan, Work};
use super::people::Person;
use super::place::{Door, MOST_SERVERS};
use super::tally::Tally;
use crate::error::{Error, Result};
use crate::smoke::expect;
use crate::smoke::steps::status_error;
use std::io::Write;
use std::thread::sleep;
use std::time::{Duration, Instant};

const SLOWEST_MILLIS: f64 = 500.0;
const MOST_FAULTS: f64 = 0.001;
const FROM_TWO: f64 = 1.6;
const FROM_FOUR: f64 = 2.5;
const MOST_SLOWED: f64 = 1.25;
const MOST_CONNECTIONS: i64 = 160;
const DELAYS: [u64; 4] = [0, 10, 30, 80];
const FAR_BUT_USABLE: u64 = 30;
const FAR_PAGE_MILLIS: f64 = 1000.0;
const PAUSE: Duration = Duration::from_millis(500);
const WARM_UP: u64 = 15;
const LOOKS: usize = 20;
const PAGES: [&str; 5] = ["/home", "/files", "/account", "/apps/chat", "/apps/mail"];

pub struct Options {
    pub people: usize,
    pub seconds: u64,
}

pub fn run(
    compose: &Compose,
    which: Option<&str>,
    options: &Options,
    out: &mut impl Write,
) -> Result<bool> {
    match which {
        Some("growth") => growth(compose, options, out),
        Some("limits") => limits(compose, options, out),
        Some("quiet") => quiet(compose, options, out),
        Some("cost") => cost(compose, options, out),
        Some("edge") => edge(compose, out),
        _ => Err(Error::new(
            "say which: growth, limits, quiet, cost or edge; the fifth, correctness, is `cluster check all`",
        )),
    }
}

fn plan(people: usize, seconds: u64, work: Work) -> Plan {
    Plan {
        people,
        seconds,
        pause: PAUSE,
        work,
        door: Door::Front,
    }
}

fn verdict(out: &mut impl Write, is_good: bool, what: &str) -> Result<bool> {
    writeln!(out, "{}  {what}", if is_good { "yes" } else { "NO " })?;
    out.flush()?;
    Ok(is_good)
}

fn per_second(tally: &Tally, seconds: u64) -> f64 {
    tally.count() as f64 / seconds.max(1) as f64
}

fn is_healthy(tally: &Tally) -> bool {
    tally.millis("", 95) <= SLOWEST_MILLIS && tally.fault_share() < MOST_FAULTS
}

fn steps_up_to(most: usize) -> Vec<usize> {
    let mut steps: Vec<usize> = std::iter::successors(Some(25), |people| Some(people * 2))
        .take_while(|people| *people < most)
        .collect();
    steps.push(most);
    steps
}

fn growth(compose: &Compose, options: &Options, out: &mut impl Write) -> Result<bool> {
    let crowd = Crowd::gather(compose, options.people)?;
    let mut rates = Vec::new();
    for servers in [1, 2, 4] {
        compose.only_servers(&(1..=servers).collect::<Vec<_>>())?;
        crowd.work(plan(25.min(options.people), WARM_UP, Work::Everything));
        let mut best = 0.0_f64;
        let mut is_limit_seen = false;
        for people in steps_up_to(options.people) {
            let tally = crowd.work(plan(people, options.seconds, Work::Everything));
            let rate = per_second(&tally, options.seconds);
            writeln!(
                out,
                "{servers} servers, {people} people: {rate:.0} per s, p95 {:.0} ms, faults {:.2} %",
                tally.millis("", 95),
                tally.fault_share() * 100.0
            )?;
            out.flush()?;
            if !is_healthy(&tally) {
                is_limit_seen = true;
                break;
            }
            best = best.max(rate);
        }
        if !is_limit_seen {
            writeln!(
                out,
                "{servers} servers were never full: more --people are needed"
            )?;
        }
        rates.push((best, is_limit_seen));
    }
    let all_full = rates.iter().all(|(_, is_limit_seen)| *is_limit_seen);
    let times = |place: usize| rates[place].0 / rates[0].0.max(0.001);
    let two = verdict(
        out,
        all_full && times(1) >= FROM_TWO,
        &format!("2 servers carry {:.2} times, {FROM_TWO} wanted", times(1)),
    )?;
    let four = verdict(
        out,
        all_full && times(2) >= FROM_FOUR,
        &format!("4 servers carry {:.2} times, {FROM_FOUR} wanted", times(2)),
    )?;
    Ok(two && four)
}

fn limits(compose: &Compose, options: &Options, out: &mut impl Write) -> Result<bool> {
    let crowd = Crowd::gather(compose, options.people)?;
    let mut busiest: Vec<String> = Vec::new();
    for people in steps_up_to(options.people) {
        let (tally, looked) = std::thread::scope(|scope| {
            let working =
                scope.spawn(|| crowd.work(plan(people, options.seconds, Work::Everything)));
            sleep(Duration::from_secs(options.seconds / 2));
            let looked = look(compose);
            (working.join().unwrap_or_default(), looked)
        });
        let looked = looked?;
        writeln!(out, "\n{people} people")?;
        tally.write(options.seconds as f64, out)?;
        writeln!(out, "{looked}")?;
        out.flush()?;
        busiest.push(looked);
        if !is_healthy(&tally) {
            return verdict(
                out,
                true,
                &format!("the first limit shows at {people} people; the lines above name it"),
            );
        }
    }
    verdict(out, false, "no limit was reached: more --people are needed")
}

fn look(compose: &Compose) -> Result<String> {
    let used: Vec<String> = compose
        .usage()?
        .iter()
        .map(|one| format!("{} {:.0} % {}", one.name, one.processor, one.memory))
        .collect();
    let connections = compose.ask("connections.sql")?;
    let work = compose.ask("work.sql")?;
    Ok(format!(
        "{}; connections {}; jobs due {}, given up {}",
        used.join(", "),
        connections.first().unwrap_or(&0),
        work.first().unwrap_or(&0),
        work.get(1).unwrap_or(&0)
    ))
}

fn quiet(compose: &Compose, options: &Options, out: &mut impl Write) -> Result<bool> {
    compose.only_servers(&[1, 2, 3])?;
    let crowd = Crowd::gather(compose, options.people)?;
    let readers = (options.people / 10).max(5);
    let mut compose = compose.clone();
    let mut slowed = Vec::new();
    for (routes, name) in [
        ("shared", "as today"),
        ("fixed", "Chat on a server of its own"),
    ] {
        compose.set("CLUSTER_ROUTES", routes)?;
        compose.run(&["up", "-d", "--no-deps", "proxy"])?;
        sleep(Duration::from_secs(WARM_UP));
        let alone = crowd.work(plan(readers, options.seconds, Work::Mail));
        let both = std::thread::scope(|scope| {
            let storm = scope.spawn(|| {
                crowd.work(Plan {
                    pause: Duration::ZERO,
                    ..plan(options.people, options.seconds, Work::Chat)
                })
            });
            let mail = crowd.work(plan(readers, options.seconds, Work::Mail));
            (mail, storm.join().unwrap_or_default())
        });
        let (before, during) = (alone.millis("mail", 95), both.0.millis("mail", 95));
        let times = during / before.max(0.001);
        writeln!(
            out,
            "{name}: Mail p95 {before:.0} ms alone, {during:.0} ms in a storm of {:.0} Chat requests per s",
            per_second(&both.1, options.seconds)
        )?;
        slowed.push(verdict(
            out,
            times <= MOST_SLOWED,
            &format!("{name}: Mail is {times:.2} times as slow, {MOST_SLOWED} allowed"),
        )?);
    }
    compose.set("CLUSTER_ROUTES", "shared")?;
    compose.run(&["up", "-d", "--no-deps", "proxy"])?;
    writeln!(
        out,
        "not measurable yet: shares per app (step 2) and pools for jobs (step 3); in the fixed way every server still does the jobs of Chat"
    )?;
    Ok(slowed.first().copied().unwrap_or(false))
}

fn cost(compose: &Compose, options: &Options, out: &mut impl Write) -> Result<bool> {
    let crowd = Crowd::gather(compose, options.people)?;
    let mut most = 0;
    for servers in 1..=MOST_SERVERS {
        compose.only_servers(&(1..=servers).collect::<Vec<_>>())?;
        let looked = std::thread::scope(|scope| {
            scope.spawn(|| {
                crowd.work(plan(options.people, options.seconds, Work::Everything));
            });
            sleep(Duration::from_secs(options.seconds / 2));
            look(compose)
        })?;
        most = most.max(*compose.ask("connections.sql")?.first().unwrap_or(&0));
        writeln!(out, "{servers} servers: {looked}")?;
        out.flush()?;
    }
    verdict(
        out,
        most <= MOST_CONNECTIONS,
        &format!("at most {most} connections to the database, {MOST_CONNECTIONS} allowed"),
    )
}

fn edge(compose: &Compose, out: &mut impl Write) -> Result<bool> {
    let person = Person::sign_in(compose, 1, Door::Front)?;
    let far = Far::begin(compose, 1)?;
    let looked = look_from_far(&person, &far, out);
    far.end()?;
    looked
}

fn look_from_far(person: &Person, far: &Far, out: &mut impl Write) -> Result<bool> {
    let mut is_usable = true;
    writeln!(out, "delay ms  page          trips  p50 ms  p95 ms")?;
    for delay in DELAYS {
        far.relay.set_round_trip(delay);
        for path in PAGES {
            let mut client = person.at(Door::Server(far.number));
            let mut tally = Tally::default();
            opened(&mut client, path)?;
            let before = far.relay.round_trips();
            for _ in 0..LOOKS {
                let begun = Instant::now();
                opened(&mut client, path)?;
                tally.answered("page", begun.elapsed());
            }
            let trips = (far.relay.round_trips() - before) as f64 / LOOKS as f64;
            let slow = tally.millis("page", 95);
            writeln!(
                out,
                "{delay:>8}  {path:<12} {trips:>6.1} {:>7.0} {slow:>7.0}",
                tally.millis("page", 50)
            )?;
            out.flush()?;
            is_usable &= delay != FAR_BUT_USABLE || slow <= FAR_PAGE_MILLIS;
        }
    }
    writeln!(
        out,
        "the trips include what the server asks by itself in the background; not measurable yet: a replica at the edge (step 8)"
    )?;
    verdict(
        out,
        is_usable,
        &format!(
            "every page within {FAR_PAGE_MILLIS:.0} ms when the database is {FAR_BUT_USABLE} ms away"
        ),
    )
}

fn opened(client: &mut crate::smoke::http::Client, path: &str) -> Result<()> {
    let reply = client.page(path)?;
    expect(reply.is_success_or_redirect(), || {
        status_error(&format!("GET {path}"), &reply)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crowd_doubles_until_everybody_is_there() {
        assert_eq!(steps_up_to(100), [25, 50, 100]);
        assert_eq!(steps_up_to(130), [25, 50, 100, 130]);
        assert_eq!(steps_up_to(10), [10]);
    }

    #[test]
    fn slow_or_faulty_answers_are_not_healthy() {
        let mut tally = Tally::default();
        tally.answered("files.open", Duration::from_millis(80));
        assert!(is_healthy(&tally));

        tally.failed("status 503".to_owned());
        assert!(!is_healthy(&tally));
        assert!(!is_healthy(&Tally::default()));
    }
}
