use crate::speech::Result;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{
    Arc,
    atomic::{
        AtomicBool, AtomicU32, AtomicUsize,
        Ordering::{Acquire, Relaxed, Release},
    },
};
pub struct Recording {
    stream: Option<cpal::Stream>,
    samples: Arc<[AtomicU32]>,
    published: Arc<AtomicUsize>,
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
        match input.sample_format() {
            cpal::SampleFormat::F32 => Self::open::<f32>(device, input),
            cpal::SampleFormat::I16 => Self::open::<i16>(device, input),
            cpal::SampleFormat::U16 => Self::open::<u16>(device, input),
            cpal::SampleFormat::I32 => Self::open::<i32>(device, input),
            _ => Err("Unsupported microphone sample format."),
        }
    }
    fn open<T: cpal::SizedSample>(
        device: cpal::Device,
        input: cpal::SupportedStreamConfig,
    ) -> Result<Self>
    where
        f32: cpal::FromSample<T>,
    {
        let config = input.config();
        let rate = config.sample_rate.0;
        if !(16000..=192000).contains(&rate) || config.channels == 0 {
            return Err("Unsupported microphone format.");
        }
        let channels = config.channels as usize;
        let samples: Arc<[AtomicU32]> = (0..rate * 31).map(|_| AtomicU32::new(0)).collect();
        let published = Arc::new(AtomicUsize::new(0));
        let cursor = published.clone();
        let mut offset = 0;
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
                move |data: &[T], _| {
                    let mut peak = 0f32;
                    for frame in data.chunks_exact(channels) {
                        if offset == buf.len() {
                            return overflow.store(true, Relaxed);
                        }
                        let s = frame.iter().map(|x| x.to_sample::<f32>()).sum::<f32>()
                            / channels as f32;
                        peak = peak.max(s.abs());
                        buf[offset].store(s.to_bits(), Relaxed);
                        offset += 1;
                    }
                    cursor.store(offset, Release);
                    meter.store((peak * 50.).min(8.) as usize, Relaxed);
                },
                move |_| err.store(true, Relaxed),
                None,
            )
            .map_err(|_| "Cannot open microphone.")?;
        stream.play().map_err(|_| "Cannot start microphone.")?;
        Ok(Self {
            stream: Some(stream),
            samples,
            published,
            rate,
            failed,
            level,
        })
    }
    // Only the callback writes, and published samples are never overwritten.
    pub fn snapshot(&self) -> Vec<f32> {
        let n = self.published.load(Acquire);
        let input: Vec<_> = self.samples[..n]
            .iter()
            .map(|v| f32::from_bits(v.load(Relaxed)))
            .collect();
        resample(&input, self.rate)
    }
    pub fn stop(mut self) -> Result<Vec<f32>> {
        drop(self.stream.take());
        if self.failed.load(Relaxed) {
            return Err("Input interrupted. Check the microphone.");
        }
        Ok(self.snapshot())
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
