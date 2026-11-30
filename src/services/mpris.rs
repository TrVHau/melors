use crate::core::model::RepeatMode;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MprisCommand {
    Play,
    Pause,
    PlayPause,
    Stop,
    Next,
    Previous,
    SeekBySecs(i64),
    SetPositionSecs(i64),
    SetRepeat(RepeatMode),
    SetShuffle(bool),
    SetVolumePercent(u8),
    Quit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MprisSnapshot {
    pub track_id: Option<i64>,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub url: Option<String>,
    pub duration_secs: Option<i64>,
    pub position_secs: i64,
    pub is_playing: bool,
    pub has_track: bool,
    pub repeat_mode: RepeatMode,
    pub shuffle_enabled: bool,
    pub volume_percent: u8,
    pub muted: bool,
    pub can_go_next: bool,
    pub can_go_previous: bool,
}

pub use platform::MprisService;

#[cfg(target_os = "linux")]
mod platform {
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::sync::{Arc, Mutex};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};

    use mpris_server::zbus::{Result as ZbusResult, fdo};
    use mpris_server::{
        LoopStatus, Metadata, PlaybackRate, PlaybackStatus, PlayerInterface, Property,
        RootInterface, Server, Signal, Time, TrackId, Volume,
    };

    use super::{MprisCommand, MprisSnapshot};
    use crate::core::model::RepeatMode;

    struct SharedState {
        snapshot: MprisSnapshot,
        captured_at: Instant,
    }

    impl SharedState {
        fn live_position(&self) -> Time {
            let mut secs = self.snapshot.position_secs.max(0) as f64;
            if self.snapshot.is_playing {
                secs += self.captured_at.elapsed().as_secs_f64();
            }
            if let Some(dur) = self.snapshot.duration_secs.filter(|&d| d > 0) {
                secs = secs.min(dur as f64);
            }
            Time::from_micros((secs * 1_000_000.0).round() as i64)
        }
    }

    enum WorkerMsg {
        Properties(Vec<Property>),
        Seeked(Time),
    }

    struct MelorsMpris {
        state: Arc<Mutex<SharedState>>,
        cmd_tx: Sender<MprisCommand>,
    }

    impl MelorsMpris {
        fn send(&self, cmd: MprisCommand) {
            let _ = self.cmd_tx.send(cmd);
        }

        fn snapshot(&self) -> MprisSnapshot {
            self.state
                .lock()
                .map(|g| g.snapshot.clone())
                .unwrap_or_else(|e| e.into_inner().snapshot.clone())
        }
    }

    impl RootInterface for MelorsMpris {
        async fn raise(&self) -> fdo::Result<()> {
            Ok(())
        }

        async fn quit(&self) -> fdo::Result<()> {
            self.send(MprisCommand::Quit);
            Ok(())
        }

        async fn can_quit(&self) -> fdo::Result<bool> {
            Ok(true)
        }

        async fn fullscreen(&self) -> fdo::Result<bool> {
            Ok(false)
        }

        async fn set_fullscreen(&self, _fullscreen: bool) -> ZbusResult<()> {
            Ok(())
        }

        async fn can_set_fullscreen(&self) -> fdo::Result<bool> {
            Ok(false)
        }

        async fn can_raise(&self) -> fdo::Result<bool> {
            Ok(false)
        }

        async fn has_track_list(&self) -> fdo::Result<bool> {
            Ok(false)
        }

        async fn identity(&self) -> fdo::Result<String> {
            Ok(String::from("melors"))
        }

        async fn desktop_entry(&self) -> fdo::Result<String> {
            Ok(String::from("melors"))
        }

        async fn supported_uri_schemes(&self) -> fdo::Result<Vec<String>> {
            Ok(vec![String::from("file")])
        }

        async fn supported_mime_types(&self) -> fdo::Result<Vec<String>> {
            Ok(vec![
                String::from("audio/mpeg"),
                String::from("audio/flac"),
                String::from("audio/ogg"),
                String::from("audio/wav"),
                String::from("audio/mp4"),
                String::from("audio/aac"),
            ])
        }
    }

    impl PlayerInterface for MelorsMpris {
        async fn next(&self) -> fdo::Result<()> {
            self.send(MprisCommand::Next);
            Ok(())
        }

        async fn previous(&self) -> fdo::Result<()> {
            self.send(MprisCommand::Previous);
            Ok(())
        }

        async fn pause(&self) -> fdo::Result<()> {
            self.send(MprisCommand::Pause);
            Ok(())
        }

        async fn play_pause(&self) -> fdo::Result<()> {
            self.send(MprisCommand::PlayPause);
            Ok(())
        }

        async fn stop(&self) -> fdo::Result<()> {
            self.send(MprisCommand::Stop);
            Ok(())
        }

        async fn play(&self) -> fdo::Result<()> {
            self.send(MprisCommand::Play);
            Ok(())
        }

        async fn seek(&self, offset: Time) -> fdo::Result<()> {
            let secs = (offset.as_micros() as f64 / 1_000_000.0).round() as i64;
            self.send(MprisCommand::SeekBySecs(secs));
            Ok(())
        }

        async fn set_position(&self, _track_id: TrackId, position: Time) -> fdo::Result<()> {
            let secs = (position.as_micros().max(0) as f64 / 1_000_000.0).round() as i64;
            self.send(MprisCommand::SetPositionSecs(secs));
            Ok(())
        }

        async fn open_uri(&self, _uri: String) -> fdo::Result<()> {
            Ok(())
        }

        async fn playback_status(&self) -> fdo::Result<PlaybackStatus> {
            Ok(to_playback_status(&self.snapshot()))
        }

        async fn loop_status(&self) -> fdo::Result<LoopStatus> {
            Ok(to_loop_status(self.snapshot().repeat_mode))
        }

        async fn set_loop_status(&self, loop_status: LoopStatus) -> ZbusResult<()> {
            self.send(MprisCommand::SetRepeat(from_loop_status(loop_status)));
            Ok(())
        }

        async fn rate(&self) -> fdo::Result<PlaybackRate> {
            Ok(PlaybackRate::default())
        }

        async fn set_rate(&self, _rate: PlaybackRate) -> ZbusResult<()> {
            Ok(())
        }

        async fn shuffle(&self) -> fdo::Result<bool> {
            Ok(self.snapshot().shuffle_enabled)
        }

        async fn set_shuffle(&self, shuffle: bool) -> ZbusResult<()> {
            self.send(MprisCommand::SetShuffle(shuffle));
            Ok(())
        }

        async fn metadata(&self) -> fdo::Result<Metadata> {
            Ok(to_metadata(&self.snapshot()))
        }

        async fn volume(&self) -> fdo::Result<Volume> {
            Ok(to_volume(&self.snapshot()))
        }

        async fn set_volume(&self, volume: Volume) -> ZbusResult<()> {
            let percent = (volume.clamp(0.0, 1.5) * 100.0).round() as u8;
            self.send(MprisCommand::SetVolumePercent(percent));
            Ok(())
        }

        async fn position(&self) -> fdo::Result<Time> {
            Ok(self
                .state
                .lock()
                .map(|g| g.live_position())
                .unwrap_or(Time::ZERO))
        }

        async fn minimum_rate(&self) -> fdo::Result<PlaybackRate> {
            Ok(PlaybackRate::default())
        }

        async fn maximum_rate(&self) -> fdo::Result<PlaybackRate> {
            Ok(PlaybackRate::default())
        }

        async fn can_go_next(&self) -> fdo::Result<bool> {
            Ok(self.snapshot().can_go_next)
        }

        async fn can_go_previous(&self) -> fdo::Result<bool> {
            Ok(self.snapshot().can_go_previous)
        }

        async fn can_play(&self) -> fdo::Result<bool> {
            Ok(self.snapshot().has_track || self.snapshot().can_go_next)
        }

        async fn can_pause(&self) -> fdo::Result<bool> {
            Ok(self.snapshot().has_track)
        }

        async fn can_seek(&self) -> fdo::Result<bool> {
            Ok(self.snapshot().has_track)
        }

        async fn can_control(&self) -> fdo::Result<bool> {
            Ok(true)
        }
    }

    pub struct MprisService {
        shared: Arc<Mutex<SharedState>>,
        last: MprisSnapshot,
        cmd_rx: Receiver<MprisCommand>,
        worker_tx: Option<Sender<WorkerMsg>>,
        worker: Option<JoinHandle<()>>,
    }

    impl MprisService {
        pub fn start(initial: MprisSnapshot) -> Option<Self> {
            std::env::var_os("DBUS_SESSION_BUS_ADDRESS")?;

            let shared = Arc::new(Mutex::new(SharedState {
                snapshot: initial.clone(),
                captured_at: Instant::now(),
            }));
            let (cmd_tx, cmd_rx) = mpsc::channel();
            let (worker_tx, worker_rx) = mpsc::channel::<WorkerMsg>();
            let (ready_tx, ready_rx) = mpsc::channel::<bool>();

            let imp_state = Arc::clone(&shared);
            let worker = std::thread::spawn(move || {
                let server = pollster::block_on(async {
                    let primary = Server::new(
                        "melors",
                        MelorsMpris {
                            state: Arc::clone(&imp_state),
                            cmd_tx: cmd_tx.clone(),
                        },
                    )
                    .await;
                    match primary {
                        Ok(s) => Ok(s),
                        Err(_) => {
                            let fallback_name = format!("melors.instance{}", std::process::id());
                            Server::new(
                                &fallback_name,
                                MelorsMpris {
                                    state: Arc::clone(&imp_state),
                                    cmd_tx,
                                },
                            )
                            .await
                        }
                    }
                });

                let Ok(server) = server else {
                    let _ = ready_tx.send(false);
                    return;
                };
                let _ = ready_tx.send(true);

                while let Ok(msg) = worker_rx.recv() {
                    match msg {
                        WorkerMsg::Properties(props) => {
                            let _ = pollster::block_on(server.properties_changed(props));
                        }
                        WorkerMsg::Seeked(position) => {
                            let _ = pollster::block_on(server.emit(Signal::Seeked { position }));
                        }
                    }
                }
            });

            if ready_rx.recv_timeout(Duration::from_secs(2)) != Ok(true) {
                drop(worker_tx);
                let _ = worker.join();
                return None;
            }

            Some(Self {
                shared,
                last: initial,
                cmd_rx,
                worker_tx: Some(worker_tx),
                worker: Some(worker),
            })
        }

        pub fn try_recv(&self) -> Option<MprisCommand> {
            self.cmd_rx.try_recv().ok()
        }

        pub fn sync(&mut self, next: MprisSnapshot) {
            let now = Instant::now();
            let mut prev_pos = 0i64;
            let mut prev_playing = false;
            let mut elapsed = 0.0f64;
            if let Ok(mut guard) = self.shared.lock() {
                prev_pos = guard.snapshot.position_secs;
                prev_playing = guard.snapshot.is_playing;
                elapsed = guard.captured_at.elapsed().as_secs_f64();
                guard.snapshot = next.clone();
                guard.captured_at = now;
            }

            let mut changed = Vec::new();
            let same_track = self.last.track_id == next.track_id
                && self.last.title == next.title
                && self.last.artist == next.artist
                && self.last.album == next.album
                && self.last.duration_secs == next.duration_secs;
            if !same_track {
                changed.push(Property::Metadata(to_metadata(&next)));
            }
            if to_playback_status(&self.last) != to_playback_status(&next) {
                changed.push(Property::PlaybackStatus(to_playback_status(&next)));
            }
            if self.last.repeat_mode != next.repeat_mode {
                changed.push(Property::LoopStatus(to_loop_status(next.repeat_mode)));
            }
            if self.last.shuffle_enabled != next.shuffle_enabled {
                changed.push(Property::Shuffle(next.shuffle_enabled));
            }
            if (to_volume(&self.last) - to_volume(&next)).abs() > 0.005 {
                changed.push(Property::Volume(to_volume(&next)));
            }
            if self.last.can_go_next != next.can_go_next {
                changed.push(Property::CanGoNext(next.can_go_next));
            }
            if self.last.can_go_previous != next.can_go_previous {
                changed.push(Property::CanGoPrevious(next.can_go_previous));
            }
            if self.last.has_track != next.has_track {
                changed.push(Property::CanPause(next.has_track));
                changed.push(Property::CanSeek(next.has_track));
            }

            if let Some(tx) = self.worker_tx.as_ref() {
                if !changed.is_empty() {
                    let _ = tx.send(WorkerMsg::Properties(changed));
                }
                let expected_pos = prev_pos as f64 + if prev_playing { elapsed } else { 0.0 };
                if same_track && (next.position_secs as f64 - expected_pos).abs() >= 1.5 {
                    let _ = tx.send(WorkerMsg::Seeked(Time::from_secs(
                        next.position_secs.max(0),
                    )));
                }
            }

            self.last = next;
        }
    }

    impl Drop for MprisService {
        fn drop(&mut self) {
            drop(self.worker_tx.take());
            if let Some(handle) = self.worker.take() {
                let _ = handle.join();
            }
        }
    }

    fn to_playback_status(snapshot: &MprisSnapshot) -> PlaybackStatus {
        if snapshot.is_playing {
            PlaybackStatus::Playing
        } else if snapshot.has_track {
            PlaybackStatus::Paused
        } else {
            PlaybackStatus::Stopped
        }
    }

    fn to_loop_status(mode: RepeatMode) -> LoopStatus {
        match mode {
            RepeatMode::Off => LoopStatus::None,
            RepeatMode::RepeatOne => LoopStatus::Track,
            RepeatMode::RepeatAll => LoopStatus::Playlist,
        }
    }

    fn from_loop_status(status: LoopStatus) -> RepeatMode {
        match status {
            LoopStatus::None => RepeatMode::Off,
            LoopStatus::Track => RepeatMode::RepeatOne,
            LoopStatus::Playlist => RepeatMode::RepeatAll,
        }
    }

    fn to_volume(snapshot: &MprisSnapshot) -> Volume {
        if snapshot.muted {
            0.0
        } else {
            f64::from(snapshot.volume_percent) / 100.0
        }
    }

    fn to_metadata(snapshot: &MprisSnapshot) -> Metadata {
        let mut meta = Metadata::new();
        let track_id = snapshot
            .track_id
            .and_then(|id| {
                TrackId::try_from(format!("/org/mpris/MediaPlayer2/Track/{}", id.max(0))).ok()
            })
            .unwrap_or(TrackId::NO_TRACK);
        meta.set_trackid(Some(track_id));
        if snapshot.has_track {
            meta.set_title(Some(snapshot.title.as_str()));
            if let Some(artist) = snapshot.artist.as_deref() {
                meta.set_artist(Some([artist]));
            }
            if let Some(album) = snapshot.album.as_deref().filter(|a| !a.is_empty()) {
                meta.set_album(Some(album));
            }
            if let Some(url) = snapshot.url.as_deref() {
                meta.set_url(Some(url));
            }
            if let Some(secs) = snapshot.duration_secs.filter(|&d| d > 0) {
                meta.set_length(Some(Time::from_secs(secs)));
            }
        }
        meta
    }
}

#[cfg(not(target_os = "linux"))]
mod platform {
    use super::{MprisCommand, MprisSnapshot};

    pub struct MprisService;

    impl MprisService {
        pub fn start(_initial: MprisSnapshot) -> Option<Self> {
            None
        }

        pub fn try_recv(&self) -> Option<MprisCommand> {
            None
        }

        pub fn sync(&mut self, _next: MprisSnapshot) {}
    }
}
