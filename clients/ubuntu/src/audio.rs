//! PCM16 24 kHz mono, the format the brain's push-to-talk path expects.
//!
//! `resample_mono` is linear interpolation. It is good enough for speech
//! and has no extra dependency.

pub const SAMPLE_RATE: u32 = 24_000;

/// Pack mono `f32` samples in -1..1 into little-endian PCM16.
pub fn f32_to_pcm16(samples: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(samples.len() * 2);
    for sample in samples {
        let clamped = sample.clamp(-1.0, 1.0);
        let value = if clamped >= 0.0 {
            (clamped * 32767.0).round() as i16
        } else {
            (clamped * 32768.0).round() as i16
        };
        out.extend_from_slice(&value.to_le_bytes());
    }
    out
}

/// Resample mono audio to `to_hz`. An empty input or a zero rate returns nothing.
pub fn resample_mono(input: &[f32], from_hz: u32, to_hz: u32) -> Vec<f32> {
    if input.is_empty() || from_hz == 0 || to_hz == 0 {
        return Vec::new();
    }
    if from_hz == to_hz {
        return input.to_vec();
    }
    let out_len = ((input.len() as u64) * u64::from(to_hz) / u64::from(from_hz)).max(1) as usize;
    let mut out = Vec::with_capacity(out_len);
    let last = input.len() - 1;
    for index in 0..out_len {
        let src = index as f64 * f64::from(from_hz) / f64::from(to_hz);
        let left = (src.floor() as usize).min(last);
        let right = (left + 1).min(last);
        let frac = (src - left as f64) as f32;
        out.push(input[left] + (input[right] - input[left]) * frac);
    }
    out
}

/// Arguments for `pw-record` writing 24 kHz mono PCM16 WAV.
pub fn pipewire_record_args(wav_path: &str) -> Vec<String> {
    vec![
        "--rate".into(),
        SAMPLE_RATE.to_string(),
        "--channels".into(),
        "1".into(),
        "--format".into(),
        "s16".into(),
        wav_path.into(),
    ]
}

/// Pull the PCM16 payload out of a simple WAV file. The rate must be 24 kHz
/// and the channel count must be 1.
pub fn wav_pcm16(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a WAV file".into());
    }
    let mut offset = 12;
    let mut pcm = None;
    let mut rate = None;
    let mut channels = None;
    let mut bits = None;
    while offset + 8 <= bytes.len() {
        let id = &bytes[offset..offset + 4];
        let size = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap()) as usize;
        let start = offset + 8;
        let end = start.saturating_add(size).min(bytes.len());
        if id == b"fmt " && end >= start + 16 {
            channels = Some(u16::from_le_bytes(bytes[start + 2..start + 4].try_into().unwrap()));
            rate = Some(u32::from_le_bytes(bytes[start + 4..start + 8].try_into().unwrap()));
            bits = Some(u16::from_le_bytes(bytes[start + 14..start + 16].try_into().unwrap()));
        } else if id == b"data" {
            pcm = Some(bytes[start..end].to_vec());
        }
        offset = end + (size % 2);
    }
    if channels != Some(1) || rate != Some(SAMPLE_RATE) || bits != Some(16) {
        return Err("Talk needs 24 kHz mono PCM16".into());
    }
    let pcm = pcm.ok_or("WAV has no audio")?;
    if pcm.is_empty() || pcm.len() % 2 != 0 {
        return Err("audio must be non-empty even-length PCM16".into());
    }
    Ok(pcm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_and_full_scale_pack_to_pcm16() {
        let packed = f32_to_pcm16(&[0.0, 1.0, -1.0]);
        assert_eq!(&packed[0..2], &0i16.to_le_bytes());
        assert_eq!(&packed[2..4], &32767i16.to_le_bytes());
        assert_eq!(&packed[4..6], &(-32768i16).to_le_bytes());
    }

    #[test]
    fn a_constant_signal_keeps_its_value_when_halved() {
        let input = vec![0.5_f32; 480];
        let out = resample_mono(&input, 48_000, SAMPLE_RATE);
        assert_eq!(out.len(), 240);
        assert!(out.iter().all(|sample| (*sample - 0.5).abs() < 0.001));
    }

    #[test]
    fn wav_parser_returns_the_pcm_payload() {
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&36u32.to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
        wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&4u32.to_le_bytes());
        wav.extend_from_slice(&[9, 8, 7, 6]);
        // Fix the RIFF size (file length minus 8).
        let size = (wav.len() - 8) as u32;
        wav[4..8].copy_from_slice(&size.to_le_bytes());
        assert_eq!(wav_pcm16(&wav).unwrap(), vec![9, 8, 7, 6]);
        assert!(pipewire_record_args("/tmp/talk.wav").contains(&"24000".to_string()));
    }
}
