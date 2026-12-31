use super::compose::Compose;
use super::place::DATABASE_PORT;
use super::relay::Relay;
use crate::error::Result;

const FAR_PORT: u16 = 18433;
const NEAR: &str = "db:5432";

pub struct Far {
    pub relay: Relay,
    pub number: usize,
    compose: Compose,
}

impl Far {
    pub fn begin(compose: &Compose, number: usize) -> Result<Self> {
        let mut compose = compose.clone();
        let bind = compose.setting("RELAY_BIND").unwrap_or("127.0.0.1");
        let relay = Relay::start(
            &format!("{bind}:{FAR_PORT}"),
            format!("127.0.0.1:{DATABASE_PORT}"),
        )?;
        let far = format!("host.docker.internal:{}", relay.port);
        compose.set(&format!("SERVER_{number}_DB"), &far)?;
        let far = Self {
            relay,
            number,
            compose,
        };
        if let Err(error) = far.compose.start(number) {
            far.end()?;
            return Err(error);
        }
        Ok(far)
    }

    pub fn end(mut self) -> Result<()> {
        self.relay.cut(false);
        self.relay.set_round_trip(0);
        self.compose
            .set(&format!("SERVER_{}_DB", self.number), NEAR)?;
        self.compose.start(self.number).map(drop)
    }
}
