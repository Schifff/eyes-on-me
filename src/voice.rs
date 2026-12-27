//! Her voice: recorded lines that are built into the program.

use crate::voice_clips::CLIPS;
use std::ptr::null_mut;
use windows::{core::Interface, Win32::{
    Media::Audio::{eConsole, eRender, Endpoints::{IAudioEndpointVolume, IAudioMeterInformation}, IMMDeviceEnumerator, MMDeviceEnumerator},
    System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_APARTMENTTHREADED},
}};
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

/// Length of one step of the mouth movement.
const STEP_MS: u64 = 30;

/// The mouth at one moment.
#[derive(Clone, Copy, Default)]
pub struct Lips {
    /// 0 closed, 1 wide open.
    pub open: f32,
    /// 0 round like "o", 1 wide like "ee".
    pub wide: f32,
}

pub struct Speech {
    mouth: Vec<Lips>,
    started: u64,
}

fn samples(wav: &'static [u8]) -> Option<(u32, &'static [u8])> {
    let rate = u32::from_le_bytes(wav.get(24..28)?.try_into().ok()?);
    // The recorder writes 16-bit mono with the shortest possible header.
    (wav.get(..4)? == b"RIFF" && wav.get(36..40)? == b"data").then_some((rate, wav.get(44..)?))
}

/// Guesses the lip shapes from the sound: how loud it is, and how bright.
fn lips(sound: &[u8], step: usize, rate: u32) -> Vec<Lips> {
    let mut out: Vec<Lips> = sound
        .chunks(step * 2)
        .map(|part| {
            let s: Vec<f32> = part.chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0).collect();
            let loud = (s.iter().map(|v| v * v).sum::<f32>() / step as f32).sqrt();
            // Bright sounds cross zero more often.
            let crossings = s.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count() as f32;
            let hertz = crossings / 2.0 * rate as f32 / s.len().max(1) as f32;
            Lips { open: loud, wide: ((hertz - 250.0) / 900.0).clamp(0.0, 1.0) }
        })
        .collect();
    // Quiet lines need moving lips too.
    let loudest = out.iter().map(|l| l.open).fold(0.001, f32::max);
    for l in &mut out {
        l.open = ((l.open / loudest - 0.06) * 1.5).clamp(0.0, 1.0);
    }
    out
}

/// Starts a line, replacing the one before. None if it has no recording.
pub fn say(text: &str, now: u64) -> Option<Speech> {
    let Some(wav) = CLIPS.iter().find(|c| c.0 == text).map(|c| c.1) else {
        // This line will be written instead. The one before must not talk over it.
        silence();
        return None;
    };
    let (rate, sound) = samples(wav)?;
    let step = rate as usize * STEP_MS as usize / 1000;
    let mouth = lips(sound, step, rate);
    // NODEFAULT: never play the Windows alert sound instead.
    unsafe { PlaySoundW(wav.as_ptr() as *const u16, null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
    Some(Speech { mouth, started: now })
}

pub fn silence() {
    unsafe { PlaySoundW(std::ptr::null(), null_mut(), 0) };
}

fn speakers<T: Interface>() -> windows::core::Result<T> {
    unsafe {
        // Harmless when it was already done on this thread.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        devices.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)
    }
}

/// Whether the sound of Windows is muted or at zero. If Windows does not answer, it is not.
pub fn is_silent() -> bool {
    let level = || unsafe {
        let speakers: IAudioEndpointVolume = speakers()?;
        windows::core::Result::Ok((speakers.GetMute()?.as_bool(), speakers.GetMasterVolumeLevelScalar()?))
    };
    level().is_ok_and(|(muted, volume)| counts_as_silent(muted, volume))
}

/// Whether anything is playing at the moment, for example a video.
pub fn is_anything_playing() -> bool {
    let level = || unsafe { speakers::<IAudioMeterInformation>()?.GetPeakValue() };
    level().is_ok_and(|peak| peak > 0.0005)
}

fn counts_as_silent(muted: bool, volume: f32) -> bool {
    muted || volume < 0.005 // shown as 0 in Windows
}

impl Speech {
    pub fn mouth(&self, now: u64) -> Lips {
        self.mouth.get((now.saturating_sub(self.started) / STEP_MS) as usize).copied().unwrap_or_default()
    }

    pub fn ends(&self) -> u64 {
        self.started + self.mouth.len() as u64 * STEP_MS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_is_recorded() {
        let lines = crate::mood::all_lines();
        for (text, _) in &lines {
            let clip = CLIPS.iter().find(|c| c.0 == *text).unwrap_or_else(|| panic!("run tools/record_voice.ps1: no recording of {text:?}"));
            let (rate, sound) = samples(clip.1).expect("a plain wav file");
            let seconds = sound.len() as f32 / 2.0 / rate as f32;
            assert!((0.5..9.0).contains(&seconds), "{text:?} takes {seconds} s");
            let shapes = lips(sound, rate as usize * STEP_MS as usize / 1000, rate);
            let (most, least) = shapes.iter().fold((0.0f32, 1.0f32), |(a, b), l| (a.max(l.open), b.min(l.open)));
            assert!(most > 0.9 && least < 0.1, "{text:?}: the lips must open and close");
            assert!(text.len() <= 64, "{text:?} is too long for the bubble");
        }
        assert_eq!(CLIPS.len(), lines.len(), "old recordings are left over");
    }

    #[test]
    fn only_zero_is_silent() {
        assert!(counts_as_silent(true, 0.8) && counts_as_silent(false, 0.0) && counts_as_silent(false, 0.004));
        assert!(!counts_as_silent(false, 0.01) && !counts_as_silent(false, 1.0));
        println!("Windows is silent now: {}", is_silent());
    }

    /// Used by tools/record_voice.ps1
    #[test]
    #[ignore = "writes the list of lines to record"]
    fn list_lines() {
        let lines: Vec<_> = crate::mood::all_lines().into_iter().map(|(text, tone)| serde_json::json!({ "text": text, "tone": format!("{tone:?}") })).collect();
        std::fs::write("voice/lines.json", serde_json::to_string_pretty(&lines).unwrap()).unwrap();
    }
}
