mod catalog;
mod convert;
mod error;
mod fh2m;
mod mp2;
mod stream;

pub use convert::{convert_bytes, convert_map, Converted};
pub use error::{Error, Result};
pub use fh2m::{inspect, Inspected, CURRENT_VERSION};
pub use mp2::Mp2Map;

#[cfg(target_arch = "wasm32")]
mod wasm_api {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    pub struct ConvertResult {
        bytes: Vec<u8>,
        warnings: Vec<String>,
        name: String,
        width: u32,
    }

    #[wasm_bindgen]
    impl ConvertResult {
        #[wasm_bindgen(getter)]
        pub fn name(&self) -> String {
            self.name.clone()
        }

        #[wasm_bindgen(getter)]
        pub fn width(&self) -> u32 {
            self.width
        }

        #[wasm_bindgen(getter)]
        pub fn bytes(&self) -> Vec<u8> {
            self.bytes.clone()
        }

        #[wasm_bindgen(getter)]
        pub fn warnings(&self) -> js_sys::Array {
            self.warnings.iter().map(JsValue::from).collect()
        }
    }

    #[wasm_bindgen]
    pub fn convert_map(data: &[u8]) -> Result<ConvertResult, JsValue> {
        match crate::convert_bytes(data) {
            Ok(c) => Ok(ConvertResult {
                bytes: c.bytes,
                warnings: c.warnings,
                name: c.name,
                width: c.width,
            }),
            Err(e) => Err(JsValue::from_str(&e.to_string())),
        }
    }
}
