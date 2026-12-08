//! Sonido de «ding» al completar una tarea.
//!
//! El sonido se sintetiza en memoria (una campanita con parciales que se
//! apagan), así que no hace falta ningún archivo de audio.

use std::f32::consts::TAU;
use std::num::NonZero;

use rodio::buffer::SamplesBuffer;
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Sample};

const SAMPLE_RATE: u32 = 44_100;

pub struct Sound {
    /// `None` si no hay dispositivo de audio: la app funciona igual, en silencio.
    sink: Option<MixerDeviceSink>,
    ding: SamplesBuffer,
}

impl Sound {
    pub fn new() -> Self {
        let sink = match DeviceSinkBuilder::open_default_sink() {
            Ok(mut sink) => {
                sink.log_on_drop(false);
                Some(sink)
            }
            Err(e) => {
                eprintln!("tasks_app: sin audio ({e}); los sonidos quedan desactivados");
                None
            }
        };
        Self { sink, ding: ding_buffer() }
    }

    /// Reproduce el ding sin bloquear la interfaz.
    pub fn ding(&self) {
        if let Some(sink) = &self.sink {
            sink.mixer().add(self.ding.clone());
        }
    }
}

/// Campanita: fundamental en Do6 + parciales inarmónicos típicos de una campana,
/// cada uno con su propio decaimiento exponencial.
fn ding_buffer() -> SamplesBuffer {
    const DURATION: f32 = 0.9;
    const VOLUME: f32 = 0.22;
    const ATTACK: f32 = 0.004;
    // (frecuencia Hz, amplitud relativa, velocidad de decaimiento)
    const PARTIALS: [(f32, f32, f32); 4] = [
        (1046.5, 1.00, 5.0),
        (2093.0, 0.30, 8.0),
        (2889.0, 0.18, 11.0),
        (5650.0, 0.06, 18.0),
    ];

    let n = (SAMPLE_RATE as f32 * DURATION) as usize;
    let norm: f32 = PARTIALS.iter().map(|p| p.1).sum();
    let samples: Vec<Sample> = (0..n)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            let attack = (t / ATTACK).min(1.0);
            let v: f32 = PARTIALS
                .iter()
                .map(|&(f, a, d)| a * (-d * t).exp() * (TAU * f * t).sin())
                .sum();
            (v / norm * attack * VOLUME) as Sample
        })
        .collect();

    SamplesBuffer::new(
        NonZero::new(1).unwrap(),
        NonZero::new(SAMPLE_RATE).unwrap(),
        samples,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::Source;

    #[test]
    fn ding_dura_lo_esperado_y_no_satura() {
        let buf = ding_buffer();
        let dur = buf.total_duration().unwrap();
        assert!((dur.as_secs_f32() - 0.9).abs() < 0.01);
        assert!(buf.into_iter().all(|s| s.abs() <= 1.0));
    }
}
