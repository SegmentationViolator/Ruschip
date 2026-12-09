#![cfg(target_arch = "wasm32")]

use std::sync::Arc;

use eframe::egui_wgpu::WgpuSetup;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub async fn start(canvas: web_sys::HtmlCanvasElement) -> Result<(), JsValue> {

    let mut options = eframe::WebOptions::default();

    if let WgpuSetup::CreateNew(setup) =
        &mut options.wgpu_options.wgpu_setup
    {
        let original = setup.device_descriptor.clone();

        setup.device_descriptor = Arc::new(move |adapter| {
            let mut descriptor = original(adapter);

            descriptor.required_limits = descriptor
                .required_limits
                .or_worse_values_from(&adapter.limits());

            descriptor
        });
    }

    eframe::WebRunner::new()
        .start(
            canvas,
            options,
            Box::new(crate::ui::App::new),
        )
        .await
}
