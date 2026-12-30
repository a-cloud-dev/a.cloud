use super::Ground;
use crate::cluster::apps::{letters, mail_address, send_mail};
use crate::cluster::people::Person;
use crate::cluster::place::Door;
use crate::error::{Error, Result};
use crate::smoke::unique;
use std::collections::BTreeMap;
use std::thread::sleep;
use std::time::{Duration, Instant};

const LETTERS: usize = 120;
const READERS: usize = 4;
const FIRST_READER: usize = 2;
const LONGEST: Duration = Duration::from_secs(360);
const QUIET: Duration = Duration::from_secs(150);
const BETWEEN: Duration = Duration::from_secs(3);

pub fn jobs(ground: &Ground) -> Result<String> {
    let post = Post::new(ground)?;
    post.send(ground, 0..LETTERS)?;
    post.count(ground)
}

pub fn jobs_when_a_server_dies(ground: &Ground) -> Result<String> {
    let post = Post::new(ground)?;
    let dying = *ground
        .servers
        .last()
        .ok_or_else(|| Error::new("no server runs"))?;
    let survivors = ground.servers.len() - 1;
    post.send(ground, 0..LETTERS / 2)?;
    ground.compose.kill(dying)?;
    let left = Ground {
        compose: ground.compose.clone(),
        servers: ground.servers[..survivors].to_vec(),
    };
    post.send(&left, LETTERS / 2..LETTERS)?;
    let found = post.count(&left);
    ground.compose.start(dying)?;
    found
}

struct Post {
    mark: String,
    sender: Person,
    from: String,
    readers: Vec<(Person, String)>,
}

impl Post {
    fn new(ground: &Ground) -> Result<Self> {
        let sender = ground.person(1)?;
        let from = mail_address(&sender, Door::Front)?;
        let readers = (FIRST_READER..FIRST_READER + READERS)
            .map(|number| {
                let person = ground.person(number)?;
                let address = mail_address(&person, Door::Front)?;
                Ok((person, address))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            mark: unique(),
            sender,
            from,
            readers,
        })
    }

    fn send(&self, ground: &Ground, numbers: std::ops::Range<usize>) -> Result<()> {
        for number in numbers {
            let (_, address) = &self.readers[number % READERS];
            let subject = self.subject(number);
            send_mail(
                &self.sender,
                ground.door(number),
                (&self.from, address),
                (&subject, &subject),
            )?;
        }
        Ok(())
    }

    fn subject(&self, number: usize) -> String {
        format!("Proof {} {number}", self.mark)
    }

    fn arrived(&self, ground: &Ground) -> Result<BTreeMap<String, u64>> {
        let mut found = BTreeMap::new();
        for (person, _) in &self.readers {
            for (subject, count) in letters(person, ground.door(0))? {
                if subject.contains(&self.mark) {
                    *found.entry(subject).or_default() += count;
                }
            }
        }
        Ok(found)
    }

    fn count(&self, ground: &Ground) -> Result<String> {
        let begun = Instant::now();
        let mut found = self.arrived(ground)?;
        while found.len() < LETTERS && begun.elapsed() < LONGEST {
            sleep(BETWEEN);
            found = self.arrived(ground)?;
        }
        let took = begun.elapsed();
        sleep(QUIET);
        verdict(&self.arrived(ground)?, |number| self.subject(number))?;
        Ok(format!(
            "{LETTERS} letters arrived once, the last after {} s",
            took.as_secs()
        ))
    }
}

fn verdict(found: &BTreeMap<String, u64>, subject: impl Fn(usize) -> String) -> Result<()> {
    let lost = (0..LETTERS)
        .filter(|number| !found.contains_key(&subject(*number)))
        .count();
    let twice = found.values().filter(|count| **count > 1).count();
    if lost + twice == 0 {
        return Ok(());
    }
    Err(Error::new(format!(
        "of {LETTERS} letters {lost} never arrived and {twice} arrived more than once"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lost_and_a_doubled_letter_are_both_named() {
        let subject = |number: usize| format!("letter {number}");
        let mut found: BTreeMap<String, u64> =
            (0..LETTERS).map(|number| (subject(number), 1)).collect();
        assert!(verdict(&found, subject).is_ok());

        found.remove("letter 4");
        found.insert("letter 7".to_owned(), 2);

        let message = verdict(&found, subject).unwrap_err().to_string();
        assert!(message.contains("1 never arrived and 1 arrived more"));
    }
}
