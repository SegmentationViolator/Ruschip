//    Ruschip - a multi-variant CHIP-8 emulator
//    Copyright (C) 2023 Segmentation Violator <segmentationviolator@proton.me>

//    This program is free software: you can redistribute it and/or modify
//    it under the terms of the GNU General Public License as published by
//    the Free Software Foundation, either version 3 of the License, or
//    (at your option) any later version.

//    This program is distributed in the hope that it will be useful,
//    but WITHOUT ANY WARRANTY; without even the implied warranty of
//    MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//    GNU General Public License for more details.

//    You should have received a copy of the GNU General Public License
//    along with this program.  If not, see <https://www.gnu.org/licenses/>.

use eframe::egui;
use web_time as time;

use crate::backend::{
    self,
    interfaces::{display_buffer, keypad_state},
};
use crate::defaults;

mod audio;
mod error;

const MAX_ELAPSED_TIME: f64 = 0.1;

pub use error::FrontendError;

#[derive(Clone, Copy)]
pub struct Colors {
    pub active: egui::Color32,
    pub inactive: egui::Color32,
}

pub struct Frontend {
    #[cfg(target_arch = "wasm32")]
    audio: audio::web::WebAudio,
    #[cfg(not(target_arch = "wasm32"))]
    audio: audio::rodio::RodioAudio,
    pub backend: backend::Backend,
    pub colors: Colors,
    pub display_buffer: display_buffer::DisplayBuffer,
    display_texture: egui::TextureHandle,
    pub keypad_state: keypad_state::KeypadState,
    last_tick: Option<time::Instant>,
    pub persistent_storage: [u8; backend::REGISTER_COUNT],
    time_accumulator: f64,
}

impl Colors {
    fn get(&self, pixel: bool) -> egui::Color32 {
        match pixel {
            true => self.active,
            false => self.inactive,
        }
    }
}

impl Frontend {
    #[inline]
    pub fn display_texture(&self) -> egui::TextureId {
        self.display_texture.id()
    }

    pub fn new(
        ctx: &egui::Context,
        backend: backend::Backend,
        mut display_buffer: display_buffer::DisplayBuffer,
        persistent_storage: [u8; backend::REGISTER_COUNT],
    ) -> Result<Self, FrontendError> {
        #[cfg(target_arch = "wasm32")]
        let audio = audio::web::WebAudio::new().map_err(FrontendError::Audio)?;
        #[cfg(not(target_arch = "wasm32"))]
        let audio = audio::rodio::RodioAudio::new().map_err(FrontendError::Audio)?;

        let pixels: Vec<egui::Color32> = display_buffer
            .flattened()
            .map(|pixel| defaults::COLORS.get(pixel))
            .collect();

        Ok(Self {
            audio,
            backend,
            colors: defaults::COLORS,
            display_texture: ctx.load_texture(
                "Display Texture",
                egui::ColorImage::new(display_buffer.size(), pixels),
                egui::TextureOptions::default(),
            ),
            display_buffer,
            keypad_state: keypad_state::KeypadState::new(),
            last_tick: None,
            persistent_storage,
            time_accumulator: 0.,
        })
    }

    pub fn reset(&mut self) {
        self.backend.reset(&mut self.display_buffer);
        self.suspend();
    }

    pub fn suspend(&mut self) {
        self.audio.set_enabled(false);
        self.last_tick = None;
        self.time_accumulator = 0.;
    }

    pub fn tick(&mut self) -> Result<backend::ProgramState, FrontendError> {
        self.audio.set_enabled(self.backend.sound() > 0);

        self.time_accumulator += self
            .last_tick
            .map(|instant| instant.elapsed().as_secs_f64().min(MAX_ELAPSED_TIME))
            .unwrap_or_default();
        self.last_tick = Some(time::Instant::now());

        let tick_interval = 1. / backend::TICK_RATE;
        let mut program_state = Ok(backend::ProgramState::Running);

        while self.time_accumulator >= tick_interval {
            match self.backend.tick(
                &mut self.display_buffer,
                &mut self.keypad_state,
                &mut self.persistent_storage,
            ) {
                Ok(backend::ProgramState::Running) => (),

                Ok(state) => {
                    program_state = Ok(state);
                    break;
                }

                Err(error) => {
                    program_state = Err(FrontendError::Backend(error));
                    break;
                }
            }

            self.time_accumulator -= tick_interval;
        }

        if self.display_buffer.is_dirty() {
            self.update_texture();
        }

        program_state
    }

    pub fn update_texture(&mut self) {
        let pixels: Vec<egui::Color32> = self
            .display_buffer
            .flattened()
            .map(|pixel| self.colors.get(pixel))
            .collect();

        let size = self.display_buffer.size();

        self.display_texture.set(
            egui::ColorImage::new(size, pixels),
            egui::TextureOptions::NEAREST,
        );
    }
}
