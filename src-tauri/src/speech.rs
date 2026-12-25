pub const BASE_HASH: &str = "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe";
use sha2::{Digest, Sha256};
use whisper_rs::*;
pub type Result<T> = std::result::Result<T, &'static str>;
pub fn load(path: &std::path::Path, gpu: bool) -> Result<WhisperContext> {
    let err = "Install the verified Whisper Base model and reopen VocalType.";
    if path.metadata().map_err(|_| err)?.len() != 147951465 {
        return Err(err);
    }
    let data = std::fs::read(path).map_err(|_| err)?;
    if format!("{:x}", Sha256::digest(&data)) != BASE_HASH {
        return Err(err);
    }
    let mut config = WhisperContextParameters::default();
    config.use_gpu(gpu);
    WhisperContext::new_from_buffer_with_params(&data, config)
        .map_err(|_| "Cannot load speech engine.")
}
pub fn recognize(ctx: &WhisperContext, pcm: &[f32], english: bool) -> Result<String> {
    if !voiced(pcm) {
        return Err("No speech detected. Try again closer to the mic.");
    }
    let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    p.set_language(Some(if english { "en" } else { "auto" }));
    p.set_print_progress(false);
    p.set_print_realtime(false);
    p.set_print_timestamps(false);
    p.set_print_special(false);
    p.set_suppress_nst(true);
    let mut state = ctx.create_state().map_err(|_| "Engine unavailable.")?;
    state.full(p, pcm).map_err(|_| "Recognition failed.")?;
    let mut text = String::new();
    for segment in state.as_iter() {
        text.push_str(&segment.to_str_lossy().map_err(|_| "Invalid text.")?)
    }
    let text = text.trim();
    if text.is_empty() {
        Err("No speech recognized.")
    } else {
        Ok(text.into())
    }
}
pub fn voiced(pcm: &[f32]) -> bool {
    pcm.chunks_exact(320)
        .filter(|w| w.iter().map(|x| x * x).sum::<f32>() > 320. * 0.005_f32.powi(2))
        .take(6)
        .count()
        == 6
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "benchmark with the pinned speech fixture and Base model"]
    fn latency() {
        whisper_rs::install_logging_hooks();
        let ctx = load(
            std::path::Path::new(&std::env::var("MODEL").unwrap()),
            false,
        )
        .unwrap();
        let bytes = std::fs::read("../target/jfk.pcm").unwrap();
        let pcm: Vec<_> = bytes
            .chunks_exact(2)
            .map(|v| i16::from_le_bytes([v[0], v[1]]) as f32 / 32768.)
            .collect();
        assert_eq!(pcm.len(), 11 * 16000);
        for english in [true, false] {
            let mut times = Vec::new();
            let runs = if option_env!("GGML_AVX2") == Some("OFF") {
                1
            } else {
                3
            };
            for _ in 0..runs {
                let start = std::time::Instant::now();
                let text = recognize(&ctx, &pcm[6 * 16000..], english).unwrap();
                times.push(start.elapsed().as_millis());
                assert!(text.to_lowercase().contains("country"));
            }
            times.sort_unstable();
            println!(
                "VT_BENCH avx2={} english={english} clip_ms=5000 median_ms={} runs={times:?}",
                option_env!("GGML_AVX2").unwrap_or("OFF"),
                times[times.len() / 2]
            );
        }
    }
    #[test]
    fn silence() {
        assert!(!voiced(&[0.; 16000]));
        assert!(!voiced(&[1.; 320]));
    }
    #[test]
    #[ignore = "needs local model and upstream JFK WAV converted to raw mono s16le"]
    fn fixture() {
        whisper_rs::install_logging_hooks();
        let ctx = load(
            std::path::Path::new(&std::env::var("MODEL").unwrap()),
            std::env::var_os("GPU").is_some(),
        )
        .unwrap();
        let bytes = std::fs::read("../target/jfk.pcm").unwrap();
        let pcm: Vec<_> = bytes
            .chunks_exact(2)
            .map(|v| i16::from_le_bytes([v[0], v[1]]) as f32 / 32768.)
            .collect();
        assert!(
            recognize(&ctx, &pcm, true)
                .unwrap()
                .to_lowercase()
                .contains("country")
        );
        let mut draft = crate::live::Draft::default();
        let mut paused = pcm.clone();
        paused.extend(vec![0.; 16000]);
        let preview = draft
            .update(&paused, true, |w| recognize(&ctx, w, false))
            .unwrap();
        assert!(preview.to_lowercase().contains("country"));
        let final_text = draft
            .finish(&paused, |_| panic!("quiet tail was decoded twice"))
            .unwrap();
        assert_eq!(final_text, preview);
    }
}
