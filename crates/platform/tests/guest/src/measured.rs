use crate::Probe;
use crate::exports::acloud::platform::webhook_handler;
use crate::exports::acloud::serve::handler as serving;

impl webhook_handler::Guest for Probe {
    fn handle(delivery: webhook_handler::Delivery) -> Result<(), String> {
        match delivery.body.len() {
            0 => Err("no body".to_owned()),
            _ => Ok(()),
        }
    }
}

impl serving::Guest for Probe {
    fn handle(request: serving::Request) -> serving::Response {
        let length = request.query.parse().unwrap_or_default();
        serving::Response {
            status: 200,
            headers: Vec::new(),
            body: serving::AnswerBody::Bytes(vec![7; length]),
        }
    }
}
