//! Stops a video for a break and starts it again afterwards. Asks Windows what is playing instead of
//! pressing the play/pause key blindly: that key would start what is already stopped.

use std::sync::atomic::{AtomicBool, Ordering};
use windows::{core::Result, Media::Control::{GlobalSystemMediaTransportControlsSession as Player, GlobalSystemMediaTransportControlsSessionManager as Players, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status}};

/// She stopped something that should go on after the break.
static STOPPED: AtomicBool = AtomicBool::new(false);

fn player(status: Status) -> Result<Option<Player>> {
    let all = Players::RequestAsync()?.get()?.GetSessions()?;
    Ok(all.into_iter().find(|p| p.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|s| s == status)))
}

/// Windows may take a moment to answer, so both happen in the background.
pub fn stop() {
    std::thread::spawn(|| {
        let stopped = || Result::Ok(match player(Status::Playing)? {
            Some(p) => p.TryPauseAsync()?.get()?,
            None => false,
        });
        STOPPED.store(stopped().unwrap_or(false), Ordering::SeqCst);
    });
}

/// Starts only what `stop` has stopped.
pub fn go_on() {
    std::thread::spawn(|| {
        if STOPPED.swap(false, Ordering::SeqCst) {
            let _ = player(Status::Paused).and_then(|p| p.map_or(Ok(false), |p| p.TryPlayAsync()?.get()));
        }
    });
}
