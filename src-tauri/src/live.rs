// Sample offsets are in 16 kHz mono. Only split after a sustained pause.
// Continuous speech stays provisional until the final whole-utterance pass.
use crate::speech::{Result, voiced};
const SECOND: usize = 16000;
const FRAME: usize = 320;
#[derive(Default)]
pub struct Draft {
    end: usize,
    stable: String,
    last_preview: usize,
}
fn pause(pcm: &[f32]) -> Option<usize> {
    let mut quiet = 0;
    let mut cut = None;
    for (i, w) in pcm.chunks_exact(FRAME).enumerate() {
        if w.iter().all(|x| x.abs() < 0.004) {
            quiet += 1
        } else {
            quiet = 0
        }
        if quiet == 30 && i >= 100 {
            cut = Some((i + 1 - 15) * FRAME)
        }
    }
    cut
}
fn join(a: &str, b: &str) -> String {
    if a.is_empty() {
        b.into()
    } else {
        format!("{a} {b}")
    }
}
impl Draft {
    pub fn update(
        &mut self,
        pcm: &[f32],
        preview: bool,
        decode: impl FnOnce(&[f32]) -> Result<String>,
    ) -> Option<String> {
        let tail = &pcm[self.end..];
        if tail.len() < 2 * SECOND || !voiced(tail) {
            return None;
        }
        let cut = pause(tail).filter(|&n| voiced(&tail[..n]));
        if cut.is_none() && (!preview || pcm.len() < self.last_preview + 2 * SECOND) {
            return None;
        }
        let window = &tail[..cut.unwrap_or(tail.len())];
        if !voiced(window) {
            return None;
        }
        self.last_preview = pcm.len();
        let text = join(&self.stable, &decode(window).ok()?);
        if let Some(n) = cut {
            self.end += n;
            self.stable = text.clone();
        }
        preview.then_some(text)
    }
    pub fn finish(self, pcm: &[f32], decode: impl Fn(&[f32]) -> Result<String>) -> Result<String> {
        if self.end == 0 {
            return decode(pcm);
        }
        let tail = &pcm[self.end..];
        if tail.iter().all(|x| x.abs() < 0.004) {
            return Ok(self.stable);
        }
        // A weak or very short ending may still be part of a word.
        if tail.len() >= SECOND
            && voiced(tail)
            && let Ok(text) = decode(tail)
        {
            return Ok(join(&self.stable, &text));
        }
        decode(pcm)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn provisional_is_never_committed() {
        let mut draft = Draft::default();
        let pcm = vec![0.1; 3 * SECOND];
        assert_eq!(
            draft.update(&pcm, true, |_| Ok("guess".into())).unwrap(),
            "guess"
        );
        assert_eq!(draft.finish(&pcm, |_| Ok("final".into())).unwrap(), "final");
    }
    #[test]
    fn hidden_preview_reuses_pause_and_decodes_only_tail() {
        let mut draft = Draft::default();
        let mut pcm = vec![0.1; 3 * SECOND];
        pcm.extend(vec![0.; SECOND]);
        assert!(draft.update(&pcm, false, |_| Ok("Hola.".into())).is_none());
        pcm.extend(vec![0.1; 2 * SECOND]);
        assert_eq!(
            draft
                .finish(&pcm, |tail| {
                    assert!(tail.len() < 3 * SECOND);
                    Ok("Café.".into())
                })
                .unwrap(),
            "Hola. Café."
        );
    }
    #[test]
    fn quiet_tail_needs_no_second_pass() {
        let mut draft = Draft::default();
        let mut pcm = vec![0.1; 3 * SECOND];
        pcm.extend(vec![0.; SECOND]);
        draft.update(&pcm, false, |_| Ok("Done.".into()));
        assert_eq!(draft.finish(&pcm, |_| panic!()).unwrap(), "Done.");
    }
}
