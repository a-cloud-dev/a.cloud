use std::{
    hint::black_box,
    sync::atomic::{AtomicU32, Ordering},
};

use wasip2::{
    clocks::monotonic_clock::subscribe_duration,
    exports::http::incoming_handler::Guest,
    http::types::{Fields, IncomingRequest, OutgoingBody, OutgoingResponse, ResponseOutparam},
};

wit_bindgen::generate!({ path: "wit", world: "consumer" });

const SIXTY_FOUR_MEGABYTES_IN_PAGES: usize = 1024;
const ONE_MEGABYTE_IN_PAGES: usize = 16;
const SIXTY_SECONDS_IN_NANOS: u64 = 60_000_000_000;

static VISITS: AtomicU32 = AtomicU32::new(0);

struct Consumer;

impl Guest for Consumer {
    fn handle(request: IncomingRequest, out: ResponseOutparam) {
        let path = request.path_with_query().unwrap_or_default();
        let (status, body) = answer(path.trim_start_matches('/'));
        respond(out, status, body.as_bytes());
    }
}

fn answer(path: &str) -> (u16, String) {
    match path {
        "spin" => spin(),
        "sleep" => {
            subscribe_duration(SIXTY_SECONDS_IN_NANOS).block();
            (200, "slept".into())
        }
        "grow-small" => (200, grow(ONE_MEGABYTE_IN_PAGES)),
        "grow-large" => (200, grow(SIXTY_FOUR_MEGABYTES_IN_PAGES)),
        "visits" => (200, (VISITS.fetch_add(1, Ordering::Relaxed) + 1).to_string()),
        sku => match vendor::catalog::inventory::quote(sku) {
            Ok(price) => (200, format!("{}:{}", price.sku, price.cents)),
            Err(status) => (status, String::new()),
        },
    }
}

fn spin() -> ! {
    let mut turns = 0_u64;
    loop {
        turns = black_box(turns.wrapping_add(1));
    }
}

fn grow(pages: usize) -> String {
    let refused = core::arch::wasm32::memory_grow(0, pages) == usize::MAX;
    if refused { "refused" } else { "granted" }.into()
}

fn respond(out: ResponseOutparam, status: u16, bytes: &[u8]) {
    let response = OutgoingResponse::new(Fields::new());
    let body = response.body();
    let status_set = response.set_status_code(status);
    ResponseOutparam::set(out, Ok(response));
    let (Ok(()), Ok(body)) = (status_set, body) else {
        return;
    };
    let written = body
        .write()
        .is_ok_and(|stream| stream.blocking_write_and_flush(bytes).is_ok());
    if written {
        let _finished = OutgoingBody::finish(body, None);
    }
}

wasip2::http::proxy::export!(Consumer);
