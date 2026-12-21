#[cfg(not(feature = "wrong-shape"))]
wit_bindgen::generate!({ path: "../wit", world: "provider", generate_all });
#[cfg(feature = "wrong-shape")]
wit_bindgen::generate!({ path: "../wit-incompatible", world: "provider", generate_all });

use exports::vendor::catalog::inventory::{Guest, Price};

struct Catalog;

impl Guest for Catalog {
    fn quote(sku: String) -> Result<Price, u16> {
        #[cfg(not(feature = "wrong-shape"))]
        let cents = 1599;
        #[cfg(feature = "wrong-shape")]
        let cents = "1599".into();
        (sku == "lamp").then_some(Price { sku, cents }).ok_or(404)
    }
}

export!(Catalog);
