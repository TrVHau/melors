use super::*;

impl Player {
    pub(super) fn build_sink(
        mixer: &rodio::mixer::Mixer,
        path: &Path,
        start_secs: u64,
    ) -> Result<(RodioPlayer, Option<i64>)> {
        let file =
            File::open(path).with_context(|| format!("failed to open {}", path.display()))?;
        let mut decoder = Decoder::try_from(file).context("failed to decode audio file")?;
        let duration_secs = decoder
            .total_duration()
            .map(|d| d.as_secs().min(i64::MAX as u64) as i64)
            .filter(|&secs| secs > 0);
        let player = RodioPlayer::connect_new(mixer);
        if start_secs > 0 {
            let start = Duration::from_secs(start_secs);
            if decoder.try_seek(start).is_ok() {
                player.append(decoder);
            } else {
                player.append(decoder.skip_duration(start));
            }
        } else {
            player.append(decoder);
        }
        Ok((player, duration_secs))
    }

    fn analyze_file(_path: &Path) -> Result<VisualizerAnalysis> {
        Ok(VisualizerAnalysis {
            frames: vec![vec![0.0; ANALYSIS_BANDS]],
            frame_duration_secs: 0.2,
        })
    }

    pub(super) fn insert_analysis_cache(
        &mut self,
        key: AnalysisCacheKey,
        analysis: VisualizerAnalysis,
    ) {
        if let Some(cached) = self.analysis_cache.get_mut(&key) {
            *cached = analysis;
            return;
        }

        if self.analysis_cache_order.len() >= MAX_ANALYSIS_CACHE_ITEMS
            && let Some(oldest) = self.analysis_cache_order.pop_front()
        {
            self.analysis_cache.remove(&oldest);
        }

        self.analysis_cache_order.push_back(key.clone());
        self.analysis_cache.insert(key, analysis);
    }

    pub(super) fn spawn_analysis(&mut self, path: PathBuf, key: AnalysisCacheKey) {
        if self.analysis_pending.contains(&key) {
            return;
        }
        self.analysis_pending.insert(key.clone());
        self.analysis_queue.push_back((path, key));

        while self.analysis_queue.len() > MAX_QUEUED_ANALYSIS_JOBS {
            if let Some((_, dropped_key)) = self.analysis_queue.pop_front() {
                self.analysis_pending.remove(&dropped_key);
            }
        }

        self.try_start_analysis_jobs();
    }

    pub(super) fn try_start_analysis_jobs(&mut self) {
        while self.analysis_active_jobs < MAX_CONCURRENT_ANALYSIS_JOBS {
            let Some((path, key)) = self.analysis_queue.pop_front() else {
                break;
            };

            self.analysis_active_jobs += 1;
            let tx = self.analysis_tx.clone();
            std::thread::spawn(move || {
                let analysis = Self::analyze_file(&path).ok();
                let _ = tx.send((key, analysis));
            });
        }
    }
}
