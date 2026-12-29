use super::{Asked, Room};
use crate::service::{Trust, event::Event};

const ORDER_BYTES: usize = 64;

pub(crate) enum Order {
    Receive,
    Send(Vec<u8>),
    Secure(Vec<u8>),
    Encrypt(Trust),
    Secret(Asked),
    Close,
}

impl Room {
    pub(crate) fn receive(&self, line: u64) {
        self.order(line, Order::Receive);
    }

    pub(crate) fn send(&self, line: u64, bytes: Vec<u8>) {
        if !bytes.is_empty() && self.admit(line, bytes.len()) {
            self.order(line, Order::Send(bytes));
        }
    }

    pub(crate) fn secure(&self, line: u64, last: Vec<u8>) {
        let begins = self.state().begin_switch(line);
        if begins && self.admit(line, last.len()) {
            self.order(line, Order::Secure(last));
        }
    }

    pub(crate) fn encrypt(&self, line: u64, trust: Trust) {
        if self.state().begin_switch(line) {
            self.order(line, Order::Encrypt(trust));
        }
    }

    pub(crate) fn close(&self, line: u64) {
        self.order(line, Order::Close);
    }

    fn order(&self, line: u64, order: Order) {
        if let Some(found) = self.state().lines.get(&line)
            && found.orders.try_send(order).is_err()
        {
            found.cut.cancel();
        }
    }

    fn admit(&self, line: u64, bytes: usize) -> bool {
        let mut state = self.state();
        let total = state.held_bytes.saturating_add(bytes);
        let Some(found) = state.lines.get_mut(&line) else {
            return false;
        };
        let waiting = found.waiting_out.saturating_add(bytes);
        if waiting > self.limits.max_line_out_bytes || total > self.limits.max_part_held_bytes {
            found.cut.cancel();
            return false;
        }
        found.waiting_out = waiting;
        state.held_bytes = total;
        true
    }

    pub(crate) fn sent(&self, line: u64, bytes: usize) {
        let is_empty = {
            let mut state = self.state();
            state.held_bytes = state.held_bytes.saturating_sub(bytes);
            state.lines.get_mut(&line).is_some_and(|found| {
                found.waiting_out = found.waiting_out.saturating_sub(bytes);
                found.waiting_out == 0 && !std::mem::replace(&mut found.has_unread_sent, true)
            })
        };
        if is_empty {
            self.push(Event::Sent(line));
        }
    }
}

pub(crate) fn cost(bytes: usize) -> u64 {
    bytes.saturating_add(ORDER_BYTES) as u64
}
