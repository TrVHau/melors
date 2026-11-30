use std::f32::consts::PI;

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use super::*;

const FFT_SIZE: usize = 512;
const FRAME_DURATION_SECS: f32 = 0.08;
const MAX_ANALYSIS_FRAMES: usize = 15_000;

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

    fn analyze_file(path: &Path) -> Result<VisualizerAnalysis> {
        let file =
            File::open(path).with_context(|| format!("failed to open {}", path.display()))?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }

        let mut probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions::default(),
                &MetadataOptions::default(),
            )
            .context("failed to probe audio stream for analysis")?;

        let (track_id, codec_params) = probed
            .format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .map(|t| (t.id, t.codec_params.clone()))
            .context("no decodable audio track found")?;

        let mut decoder = symphonia::default::get_codecs()
            .make(&codec_params, &DecoderOptions::default())
            .context("failed to create audio decoder for analysis")?;

        let mut sample_buf: Option<SampleBuffer<f32>> = None;
        let mut mono_accum = Vec::with_capacity(4096);
        let mut frames = Vec::new();
        let mut decoded_secs = 0.0f64;
        let mut hit_frame_cap = false;

        loop {
            if frames.len() >= MAX_ANALYSIS_FRAMES {
                hit_frame_cap = true;
                break;
            }

            let packet = match probed.format.next_packet() {
                Ok(packet) => packet,
                Err(SymphoniaError::IoError(err))
                    if err.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    break;
                }
                Err(SymphoniaError::ResetRequired) => {
                    decoder.reset();
                    continue;
                }
                Err(_) => break,
            };

            if packet.track_id() != track_id {
                continue;
            }

            let decoded = match decoder.decode(&packet) {
                Ok(decoded) => decoded,
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(_) => break,
            };

            let spec = *decoded.spec();
            let channels = spec.channels.count().max(1);
            let current_rate = spec.rate.max(8_000);
            let frame_samples = ((current_rate as f32) * FRAME_DURATION_SECS)
                .round()
                .max(FFT_SIZE as f32) as usize;

            let buf = sample_buf
                .get_or_insert_with(|| SampleBuffer::<f32>::new(decoded.capacity() as u64, spec));
            if buf.capacity() < decoded.capacity() {
                *buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
            }
            buf.copy_interleaved_ref(decoded);

            let packet_frames = buf.samples().len() / channels;
            decoded_secs += packet_frames as f64 / f64::from(current_rate);

            for frame in buf.samples().chunks_exact(channels) {
                let mono = frame.iter().copied().sum::<f32>() / channels as f32;
                mono_accum.push(mono);
            }

            while mono_accum.len() >= frame_samples && frames.len() < MAX_ANALYSIS_FRAMES {
                let start = (frame_samples - FFT_SIZE) / 2;
                let window = &mono_accum[start..start + FFT_SIZE];
                frames.push(compute_fft_bands(window, ANALYSIS_BANDS));
                mono_accum.drain(..frame_samples);
            }
        }

        if !mono_accum.is_empty() && frames.len() < MAX_ANALYSIS_FRAMES {
            let mut padded = [0.0f32; FFT_SIZE];
            let copy_len = mono_accum.len().min(FFT_SIZE);
            padded[..copy_len].copy_from_slice(&mono_accum[mono_accum.len() - copy_len..]);
            frames.push(compute_fft_bands(&padded, ANALYSIS_BANDS));
        }

        if frames.is_empty() {
            frames.push(vec![0.0; ANALYSIS_BANDS]);
        }

        let duration_secs = if hit_frame_cap {
            None
        } else {
            let secs = decoded_secs.round() as i64;
            (secs > 0).then_some(secs)
        };

        Ok(VisualizerAnalysis {
            frames,
            frame_duration_secs: FRAME_DURATION_SECS,
            duration_secs,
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

fn compute_fft_bands(samples: &[f32], bands: usize) -> Vec<f32> {
    if bands == 0 || samples.len() < FFT_SIZE {
        return vec![0.0; bands];
    }

    let mut real = [0.0f32; FFT_SIZE];
    let mut imag = [0.0f32; FFT_SIZE];

    for (i, sample) in samples.iter().take(FFT_SIZE).enumerate() {
        let hann = 0.5 * (1.0 - (2.0 * PI * i as f32 / (FFT_SIZE - 1) as f32).cos());
        real[i] = sample * hann;
    }

    fft_in_place(&mut real, &mut imag);

    let max_bin = (FFT_SIZE / 2).min(180);
    let min_bin = 1usize;
    let mut out = Vec::with_capacity(bands);

    for band in 0..bands {
        let t0 = band as f32 / bands as f32;
        let t1 = (band + 1) as f32 / bands as f32;
        let bin0 = ((min_bin as f32) * ((max_bin as f32 / min_bin as f32).powf(t0)))
            .floor()
            .clamp(min_bin as f32, (max_bin - 1) as f32) as usize;
        let bin1 = ((min_bin as f32) * ((max_bin as f32 / min_bin as f32).powf(t1)))
            .ceil()
            .clamp((bin0 + 1) as f32, max_bin as f32) as usize;

        let mut peak = 0.0f32;
        for bin in bin0..bin1 {
            let mag =
                (real[bin] * real[bin] + imag[bin] * imag[bin]).sqrt() / (FFT_SIZE as f32 * 0.25);
            peak = peak.max(mag);
        }

        // Log loudness curve keeps bass and quieter harmonics visually balanced.
        let level = ((1.0 + peak * 24.0).ln() / (1.0 + 24.0f32).ln()).clamp(0.0, 1.0);
        out.push(level);
    }

    out
}

fn fft_in_place(real: &mut [f32; FFT_SIZE], imag: &mut [f32; FFT_SIZE]) {
    let mut j = 0usize;
    for i in 1..FFT_SIZE {
        let mut bit = FFT_SIZE >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            real.swap(i, j);
            imag.swap(i, j);
        }
    }

    let mut len = 2usize;
    while len <= FFT_SIZE {
        let half = len / 2;
        let angle_step = -2.0 * PI / len as f32;
        for start in (0..FFT_SIZE).step_by(len) {
            for k in 0..half {
                let angle = angle_step * k as f32;
                let (sin_a, cos_a) = angle.sin_cos();
                let even = start + k;
                let odd = even + half;
                let tr = real[odd] * cos_a - imag[odd] * sin_a;
                let ti = real[odd] * sin_a + imag[odd] * cos_a;
                real[odd] = real[even] - tr;
                imag[odd] = imag[even] - ti;
                real[even] += tr;
                imag[even] += ti;
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_distinguishes_low_and_high_frequency_tones() {
        let sample_rate = 44_100.0f32;
        let low_samples: Vec<f32> = (0..FFT_SIZE)
            .map(|i| (2.0 * PI * 220.0 * i as f32 / sample_rate).sin())
            .collect();
        let high_samples: Vec<f32> = (0..FFT_SIZE)
            .map(|i| (2.0 * PI * 6_000.0 * i as f32 / sample_rate).sin())
            .collect();

        let low_bands = compute_fft_bands(&low_samples, 12);
        let high_bands = compute_fft_bands(&high_samples, 12);

        let low_bass: f32 = low_bands[..4].iter().sum();
        let low_treble: f32 = low_bands[8..].iter().sum();
        assert!(low_bass > low_treble);

        let high_bass: f32 = high_bands[..4].iter().sum();
        let high_treble: f32 = high_bands[8..].iter().sum();
        assert!(high_treble > high_bass);
    }
}
