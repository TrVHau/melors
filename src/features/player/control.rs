use super::*;

impl Player {
    fn effective_volume(&self) -> f32 {
        if self.muted { 0.0 } else { self.volume }
    }

    pub fn play_file(&mut self, path: &Path, mtime: i64, start_secs: i64) -> Result<Option<i64>> {
        self.poll_analysis_results();

        let cache_key = AnalysisCacheKey {
            path: path.to_path_buf(),
            mtime,
        };
        self.current_analysis_key = Some(cache_key.clone());

        if self.current_path.as_deref() != Some(path) || self.current_mtime != Some(mtime) {
            if let Some(analysis) = self.analysis_cache.get(&cache_key).cloned() {
                self.analysis = analysis;
            } else {
                self.analysis = VisualizerAnalysis::default();
                self.spawn_analysis(path.to_path_buf(), cache_key.clone());
            }
        }

        let (sink, probed_duration_secs) =
            Self::build_sink(self.backend.stream.mixer(), path, start_secs.max(0) as u64)?;
        sink.set_volume(self.effective_volume());
        self.stop_current();
        self.backend.sink = Some(sink);
        self.current_path = Some(path.to_path_buf());
        self.current_mtime = Some(mtime);
        self.base_position_secs = start_secs.max(0);
        self.started_at = Some(Instant::now());
        self.paused = false;
        Ok(probed_duration_secs)
    }

    pub fn toggle_pause(&mut self) -> bool {
        if let Some(sink) = self.backend.sink.as_ref() {
            if self.paused {
                sink.play();
                self.started_at = Some(Instant::now());
                self.paused = false;
            } else {
                self.base_position_secs = self.current_position_secs();
                sink.pause();
                self.started_at = None;
                self.paused = true;
            }
        }
        self.paused
    }

    pub fn pause_if_playing(&mut self) -> bool {
        if let Some(sink) = self.backend.sink.as_ref()
            && !self.paused
        {
            self.base_position_secs = self.current_position_secs();
            sink.pause();
            self.started_at = None;
            self.paused = true;
            return true;
        }
        false
    }

    pub fn resume_if_paused(&mut self) -> bool {
        if let Some(sink) = self.backend.sink.as_ref()
            && self.paused
        {
            sink.play();
            self.started_at = Some(Instant::now());
            self.paused = false;
            return true;
        }
        false
    }

    pub fn seek_to(&mut self, position_secs: i64) -> Result<()> {
        let target = position_secs.max(0);
        if let Some(sink) = self.backend.sink.as_ref()
            && sink.try_seek(Duration::from_secs(target as u64)).is_ok()
        {
            self.base_position_secs = target;
            if !self.paused {
                self.started_at = Some(Instant::now());
            }
            return Ok(());
        }

        let was_paused = self.paused;
        if let Some(path) = self.current_path.clone() {
            let (sink, _) = Self::build_sink(self.backend.stream.mixer(), &path, target as u64)?;
            sink.set_volume(self.effective_volume());
            self.stop_current();
            if was_paused {
                sink.pause();
                self.started_at = None;
                self.paused = true;
            } else {
                self.started_at = Some(Instant::now());
                self.paused = false;
            }
            self.backend.sink = Some(sink);
            self.base_position_secs = target;
        }
        Ok(())
    }

    pub fn current_position_secs(&self) -> i64 {
        if self.paused || self.started_at.is_none() {
            return self.base_position_secs.max(0);
        }

        let elapsed = self
            .started_at
            .map(|t| t.elapsed().as_secs() as i64)
            .unwrap_or(0);
        (self.base_position_secs + elapsed).max(0)
    }

    pub fn current_position_f32(&self) -> f32 {
        let base = self.base_position_secs.max(0) as f32;
        if self.paused || self.started_at.is_none() {
            return base;
        }
        base + self.started_at.map_or(0.0, |t| t.elapsed().as_secs_f32())
    }

    pub fn has_active_sink(&self) -> bool {
        self.backend.sink.is_some()
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn apply_audio_settings(&mut self, volume_percent: u8, muted: bool) {
        self.volume = (f32::from(volume_percent.min(150))) / 100.0;
        self.muted = muted;
        if let Some(sink) = self.backend.sink.as_ref() {
            sink.set_volume(self.effective_volume());
        }
    }

    pub fn toggle_mute(&mut self) -> bool {
        self.muted = !self.muted;
        if let Some(sink) = self.backend.sink.as_ref() {
            sink.set_volume(self.effective_volume());
        }
        self.muted
    }

    pub fn is_muted(&self) -> bool {
        self.muted
    }

    pub fn adjust_volume(&mut self, delta: f32) -> u8 {
        let next = (self.volume + delta).clamp(0.0, 1.5);
        self.volume = next;
        if delta > 0.0 && self.muted {
            self.muted = false;
        }
        if let Some(sink) = self.backend.sink.as_ref() {
            sink.set_volume(self.effective_volume());
        }
        self.volume_percent()
    }

    pub fn volume_percent(&self) -> u8 {
        (self.volume * 100.0).round() as u8
    }

    pub fn has_analysis(&self) -> bool {
        self.analysis.frames.len() > 1
    }

    pub fn visualizer_levels(&self, bars: usize) -> Vec<(f32, f32)> {
        if bars == 0 || self.analysis.frames.is_empty() {
            return vec![(0.0, 0.0); bars];
        }

        let frame_duration = self.analysis.frame_duration_secs.max(0.001);
        let frame_idx = (self.current_position_f32().max(0.0) / frame_duration) as usize;
        let frame_idx = frame_idx.min(self.analysis.frames.len().saturating_sub(1));
        let frame = &self.analysis.frames[frame_idx];

        if bars >= ANALYSIS_BANDS {
            return (0..bars)
                .map(|bar_idx| {
                    let pos = if bars <= 1 {
                        0.0
                    } else {
                        bar_idx as f32 * (ANALYSIS_BANDS - 1) as f32 / (bars - 1) as f32
                    };
                    let i0 = (pos.floor() as usize).min(frame.len().saturating_sub(1));
                    let i1 = (i0 + 1).min(frame.len().saturating_sub(1));
                    let t = pos - i0 as f32;
                    let v = (frame[i0] * (1.0 - t) + frame[i1] * t).clamp(0.0, 1.0);
                    (v, v)
                })
                .collect();
        }

        (0..bars)
            .map(|bar_idx| {
                let start_band = bar_idx * ANALYSIS_BANDS / bars.max(1);
                let end_band = ((bar_idx + 1) * ANALYSIS_BANDS / bars.max(1))
                    .max(start_band + 1)
                    .min(ANALYSIS_BANDS);
                let mut level = 0.0f32;
                let mut peak = 0.0f32;
                for value in frame.iter().take(end_band).skip(start_band) {
                    level += *value;
                    peak = peak.max(*value);
                }
                let width = (end_band - start_band).max(1) as f32;
                let level = (level / width).clamp(0.0, 1.0);
                let peak = peak.clamp(0.0, 1.0);
                (level, peak)
            })
            .collect()
    }

    pub fn poll_analysis_results(&mut self) -> Vec<(PathBuf, i64)> {
        let mut discovered_durations = Vec::new();
        while let Ok((key, analysis)) = self.analysis_rx.try_recv() {
            self.analysis_pending.remove(&key);
            self.analysis_active_jobs = self.analysis_active_jobs.saturating_sub(1);

            if let Some(analysis) = analysis {
                if let Some(secs) = analysis.duration_secs {
                    discovered_durations.push((key.path.clone(), secs));
                }
                if self.current_analysis_key.as_ref() == Some(&key) {
                    self.analysis = analysis.clone();
                }
                self.insert_analysis_cache(key, analysis);
            }
        }

        self.try_start_analysis_jobs();
        discovered_durations
    }

    pub fn update_current_path(&mut self, old_path: &Path, new_path: &Path) {
        if self.current_path.as_deref() == Some(old_path) {
            self.current_path = Some(new_path.to_path_buf());
        }
        if let Some(key) = self.current_analysis_key.as_mut()
            && key.path == old_path
        {
            key.path = new_path.to_path_buf();
        }
    }

    pub fn stop(&mut self) {
        self.stop_current();
        self.current_path = None;
        self.current_mtime = None;
        self.current_analysis_key = None;
        self.base_position_secs = 0;
        self.started_at = None;
        self.paused = true;
        self.analysis = VisualizerAnalysis::default();
    }

    pub fn consume_track_finished(&mut self) -> bool {
        let finished = self
            .backend
            .sink
            .as_ref()
            .map(|sink| !self.paused && sink.empty())
            .unwrap_or(false);

        if finished {
            self.backend.sink = None;
            self.started_at = None;
            self.base_position_secs = 0;
            self.paused = true;
        }

        finished
    }

    pub(super) fn stop_current(&mut self) {
        if let Some(old) = self.backend.sink.take() {
            old.stop();
        }
    }
}
