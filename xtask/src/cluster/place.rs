use crate::smoke::http::Client;
use std::time::Duration;

pub const FRONT_PORT: u16 = 18100;
pub const DATABASE_PORT: u16 = 18432;
pub const MOST_SERVERS: usize = 5;
const LONGEST_ANSWER: Duration = Duration::from_secs(30);
const PEOPLE_PER_BLOCK: usize = 250;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    Front,
    Server(usize),
}

pub fn address(door: Door) -> String {
    let port = match door {
        Door::Front => FRONT_PORT,
        Door::Server(number) => FRONT_PORT + u16::try_from(number).unwrap_or(0),
    };
    format!("http://127.0.0.1:{port}")
}

pub fn origin() -> String {
    format!("http://localhost:{FRONT_PORT}")
}

pub fn client(door: Door, person: usize) -> Client {
    Client::new(&address(door))
        .waiting_at_most(LONGEST_ANSWER)
        .always("Host", &format!("localhost:{FRONT_PORT}"))
        .always("X-Forwarded-For", &network_of(person))
}

pub fn network_of(person: usize) -> String {
    let block = person / PEOPLE_PER_BLOCK;
    format!("198.18.{}.{}", block % 256, person % PEOPLE_PER_BLOCK + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_person_comes_from_an_address_of_their_own() {
        let all: BTreeSet<String> = (0..2000).map(network_of).collect();

        assert_eq!(all.len(), 2000);
        assert!(all.iter().all(|address| address.starts_with("198.18.")));
    }

    #[test]
    fn each_server_has_its_own_port_beside_the_front_door() {
        assert_eq!(address(Door::Front), "http://127.0.0.1:18100");
        assert_eq!(address(Door::Server(5)), "http://127.0.0.1:18105");
    }
}
