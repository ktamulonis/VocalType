use crate::speech::Result;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
};
pub struct Recording {
    stream: cpal::Stream,
    samples: Arc<Mutex<Vec<f32>>>,
    rate: u32,
    pub failed: Arc<AtomicBool>,
    pub level: Arc<AtomicUsize>,
}
impl Recording {
    pub fn start() -> Result<Self> {
        let device = cpal::default_host()
            .default_input_device()
            .ok_or("No microphone available.")?;
        let input = device
            .default_input_config()
            .map_err(|_| "Check your microphone.")?;
        if input.sample_format() != cpal::SampleFormat::F32 {
            return Err("Choose a float audio input.");
        }
        let config = input.config();
        let rate = config.sample_rate.0;
        if !(16000..=192000).contains(&rate) || config.channels == 0 {
            return Err("Unsupported microphone format.");
        }
        let channels = config.channels as usize;
        let samples = Arc::new(Mutex::new(Vec::with_capacity(rate as usize * 31)));
        let failed = Arc::new(AtomicBool::new(false));
        let level = Arc::new(AtomicUsize::new(0));
        let (buf, err, overflow, meter) = (
            samples.clone(),
            failed.clone(),
            failed.clone(),
            level.clone(),
        );
        let stream = device
            .build_input_stream(
                &config,
                move |data: &[f32], _| {
                    let Ok(mut out) = buf.try_lock() else {
                        return overflow.store(true, Relaxed);
                    };
                    let mut peak = 0f32;
                    for frame in data.chunks_exact(channels) {
                        if out.len() == out.capacity() {
                            return overflow.store(true, Relaxed);
                        }
                        let s = frame.iter().sum::<f32>() / channels as f32;
                        peak = peak.max(s.abs());
                        out.push(s);
                    }
                    meter.store((peak * 50.).min(8.) as usize, Relaxed);
                },
                move |_| err.store(true, Relaxed),
                None,
            )
            .map_err(|_| "Cannot open microphone.")?;
        stream.play().map_err(|_| "Cannot start microphone.")?;
        Ok(Self {
            stream,
            samples,
            rate,
            failed,
            level,
        })
    }
    pub fn stop(self) -> Result<Vec<f32>> {
        drop(self.stream);
        if self.failed.load(Relaxed) {
            return Err("Input interrupted. Check the microphone.");
        }
        let samples = self.samples.lock().unwrap();
        Ok(resample(&samples, self.rate))
    }
}
// Average each source interval into one 16 kHz sample.
fn resample(input: &[f32], rate: u32) -> Vec<f32> {
    let rate = rate as usize;
    (0..input.len() * 16000 / rate)
        .map(|i| {
            let slice = &input[i * rate / 16000..(i + 1) * rate / 16000];
            slice.iter().sum::<f32>() / slice.len() as f32
        })
        .collect()
}
#[test]
fn rates() {
    for rate in [16000, 44100, 48000] {
        assert_eq!(resample(&vec![0.25; rate], rate as u32), vec![0.25; 16000])
    }
}
