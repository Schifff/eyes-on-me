//! Her voice: recorded lines that are built into the program.

use crate::voice_clips::CLIPS;
use std::{ptr::null_mut, sync::{mpsc::{channel, Receiver, RecvTimeoutError, Sender}, OnceLock}, time::Duration};
use windows::{core::Interface, Win32::{
    Media::Audio::{eConsole, eRender, Endpoints::{IAudioEndpointVolume, IAudioMeterInformation}, IAudioClient, IAudioRenderClient, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, WAVEFORMATEX, WAVE_FORMAT_PCM},
    System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED},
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
    // Played faster she sounds higher. Only the simple way of playing cannot do that.
    let rate = rate * crate::settings::get().voice as u32 / 100;
    let step = rate as usize * STEP_MS as usize / 1000;
    let mouth = lips(sound, step, rate);
    let _ = player().send(Order::Play { wav, rate, sound });
    Some(Speech { mouth, started: now })
}

pub fn silence() {
    let _ = player().send(Order::Silence);
}

enum Order {
    Play { wav: &'static [u8], rate: u32, sound: &'static [u8] },
    Silence,
}

/// Without a word for so long she closes her channel, so that Windows can end its sound process.
const QUIET: Duration = Duration::from_secs(5 * 60);

/// The effects of some sound drivers (Realtek with DTS) lose a megabyte in the sound process of Windows whenever a
/// program opens a channel. So she opens one and says everything through it.
fn player() -> &'static Sender<Order> {
    static PLAYER: OnceLock<Sender<Order>> = OnceLock::new();
    PLAYER.get_or_init(|| {
        let (orders, todo) = channel();
        crate::named("voice", move || speak_all(todo));
        orders
    })
}

fn speak_all(todo: Receiver<Order>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut channel: Option<Channel> = None;
    let mut next: Option<Order> = None;
    loop {
        let order = match next.take().map_or_else(|| todo.recv_timeout(QUIET), Ok) {
            Ok(order) => order,
            Err(RecvTimeoutError::Timeout) => {
                channel = None;
                match todo.recv() {
                    Ok(order) => order,
                    Err(_) => return,
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let Order::Play { wav, rate, sound } = order else { continue };
        // She may speak through other speakers than the last time, or those may just be gone.
        let is_right = channel.as_ref().is_some_and(|c| c.rate == rate && default_device().is_ok_and(|d| d.1 == c.device));
        if !is_right {
            drop(channel.take()); // first the old one, then the new one
            channel = Channel::open(rate).ok();
        }
        let played = channel.as_ref().map(|c| c.play(sound, &todo));
        match played {
            Some(Ok(more)) => next = more,
            // The simple way still works where this one does not. NODEFAULT: never the Windows alert sound instead.
            _ => unsafe {
                channel = None;
                PlaySoundW(wav.as_ptr() as *const u16, null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
                next = todo.recv().ok();
                PlaySoundW(std::ptr::null(), null_mut(), 0);
                if next.is_none() {
                    return;
                }
            },
        }
    }
}

/// The speakers that Windows uses now, and their name.
fn default_device() -> windows::core::Result<(IMMDevice, String)> {
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let id = device.GetId()?;
        let name = id.to_string().unwrap_or_default();
        CoTaskMemFree(Some(id.0 as _));
        Ok((device, name))
    }
}

struct Channel {
    client: IAudioClient,
    out: IAudioRenderClient,
    /// Samples that fit into it
    room: u32,
    rate: u32,
    device: String,
}

impl Channel {
    fn open(rate: u32) -> windows::core::Result<Channel> {
        unsafe {
            let (device, name) = default_device()?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            // As the recordings are: 16 bits, one ear. Windows turns that into what the speakers want.
            let format = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 1, nSamplesPerSec: rate, nAvgBytesPerSec: rate * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
            const FIFTH_OF_A_SECOND: i64 = 2_000_000;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, FIFTH_OF_A_SECOND, 0, &format, None)?;
            Ok(Channel { out: client.GetService()?, room: client.GetBufferSize()?, client, rate, device: name })
        }
    }

    /// Plays all of it, or until there is something else to do. Gives that.
    fn play(&self, sound: &[u8], todo: &Receiver<Order>) -> windows::core::Result<Option<Order>> {
        let result = self.feed(sound, todo);
        // Standing still it costs nothing, and the next sentence begins with an empty channel.
        unsafe {
            let _ = self.client.Stop();
            let _ = self.client.Reset();
        }
        result
    }

    fn feed(&self, mut sound: &[u8], todo: &Receiver<Order>) -> windows::core::Result<Option<Order>> {
        let mut started = false;
        loop {
            unsafe {
                let waiting = self.client.GetCurrentPadding()?;
                let samples = (self.room - waiting).min(sound.len() as u32 / 2);
                if samples > 0 {
                    let to = self.out.GetBuffer(samples)?;
                    let (now, later) = sound.split_at(samples as usize * 2);
                    let loud = crate::settings::get().volume.min(100) as i32;
                    let to = std::slice::from_raw_parts_mut(to, now.len());
                    for (to, from) in to.chunks_exact_mut(2).zip(now.chunks_exact(2)) {
                        to.copy_from_slice(&((i16::from_le_bytes([from[0], from[1]]) as i32 * loud / 100) as i16).to_le_bytes());
                    }
                    self.out.ReleaseBuffer(samples, 0)?;
                    sound = later;
                } else if waiting == 0 && sound.len() < 2 {
                    return Ok(None); // everything has been heard
                }
                if !started {
                    self.client.Start()?;
                    started = true;
                }
            }
            // Four fifths of the channel are still full by then.
            match todo.recv_timeout(Duration::from_millis(40)) {
                Ok(order) => return Ok(Some(order)),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Ok(None),
            }
        }
    }
}

fn speakers<T: Interface>() -> windows::core::Result<T> {
    unsafe {
        // Harmless when it was already done on this thread.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        devices.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)
    }
}

/// Whether you cannot hear her: the sound of Windows is muted or at zero, or you have made her silent. If Windows does
/// not answer, you can.
pub fn is_silent() -> bool {
    if crate::settings::get().volume == 0 {
        return true;
    }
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


    /// The same sentence the simple way and through the channel. It must be as loud and as long. You hear it twice.
    /// Run with: cargo test sounds_as_before -- --ignored --nocapture
    #[test]
    #[ignore = "needs speakers, and speaks"]
    fn sounds_as_before() {
        let (_, wav) = CLIPS[0];
        let (rate, sound) = samples(wav).unwrap();
        let meter: IAudioMeterInformation = speakers().unwrap();
        let listen = || {
            let (began, mut last, mut sum, mut most) = (std::time::Instant::now(), 0, 0.0, 0.0f32);
            while began.elapsed().as_millis() < sound.len() as u128 * 1000 / 2 / rate as u128 + 700 {
                let peak = unsafe { meter.GetPeakValue() }.unwrap();
                if peak > 0.002 {
                    last = began.elapsed().as_millis();
                }
                sum += peak;
                most = most.max(peak);
                std::thread::sleep(Duration::from_millis(5));
            }
            (last as i64, sum / (began.elapsed().as_millis() as f32 / 5.0), most)
        };
        unsafe { PlaySoundW(wav.as_ptr() as *const u16, null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
        let simple = listen();
        player().send(Order::Play { wav, rate, sound }).unwrap();
        let channel = listen();
        println!("until (ms), average, loudest: simple {simple:?}, channel {channel:?}");
        assert!(channel.2 > 0.01, "nothing was heard");
        assert!((channel.0 - simple.0).abs() < 250 && (channel.2 / simple.2 - 1.0).abs() < 0.15 && (channel.1 / simple.1 - 1.0).abs() < 0.2);
    }

    /// Thirty sentences must not leave anything behind in the sound process of Windows. Silent, but it needs real speakers.
    /// Run with: cargo test leaves_nothing_behind -- --ignored --nocapture
    #[test]
    #[ignore = "needs speakers"]
    fn leaves_nothing_behind() {
        let handles = || {
            let out = std::process::Command::new("powershell").args(["-NoProfile", "-Command", "(Get-Process audiodg | Measure-Object HandleCount -Sum).Sum"]).output().unwrap();
            String::from_utf8_lossy(&out.stdout).trim().parse::<i64>().unwrap_or(0)
        };
        static QUIET_SOUND: [u8; 7_200] = [0; 7_200];
        let play = || player().send(Order::Play { wav: &QUIET_SOUND, rate: 24_000, sound: &QUIET_SOUND }).unwrap();
        play();
        std::thread::sleep(Duration::from_secs(2));
        let before = handles();
        for i in 0..30 {
            play();
            std::thread::sleep(Duration::from_millis(if i % 3 == 0 { 30 } else { 400 })); // some are cut short
        }
        std::thread::sleep(Duration::from_secs(1));
        let after = handles();
        println!("handles of the sound process: {before} before, {after} after 30 sentences");
        assert!(before > 0 && after - before < 100, "with a new channel for each it would be about 1000 more");
    }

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
