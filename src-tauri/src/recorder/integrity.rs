//! Check the saved streams against the capture clock, not the frame counter.
//! A container can have eight minutes of audio and only two minutes of video;
//! probing its overall duration would incorrectly call that a successful take.

use crate::error::{AppError, AppResult};
use crate::proc;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

#[derive(Default, Deserialize)]
struct Probe {
    #[serde(default)]
    streams: Vec<Stream>,
}

#[derive(Deserialize)]
struct Stream {
    codec_type: String,
    duration: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Check {
    expected_seconds: f64,
    video_seconds: Option<f64>,
    audio_seconds: Option<f64>,
    audio_required: bool,
    passed: bool,
    error: Option<String>,
}

fn stream_duration(probe: &Probe, kind: &str) -> Option<f64> {
    probe
        .streams
        .iter()
        .filter(|s| s.codec_type == kind)
        .filter_map(|s| s.duration.as_deref()?.parse::<f64>().ok())
        .filter(|s| s.is_finite() && *s > 0.0)
        .reduce(f64::max)
}

fn duration_problem(expected: f64, actual: Option<f64>, label: &str) -> Option<String> {
    let Some(actual) = actual else {
        return Some(format!(
            "The saved recording has no readable {label} track."
        ));
    };
    // Allow startup/stop scheduling and less than half a percent of clock drift.
    // This is not a license to silently lose long still stretches.
    let tolerance = 1.0_f64.max(expected * 0.005);
    if (actual - expected).abs() > tolerance {
        return Some(format!(
            "Recording length mismatch: {expected:.1} seconds were recorded, but the saved {label} is {actual:.1} seconds."
        ));
    }
    None
}

fn probe(path: &Path) -> AppResult<Probe> {
    let mut child = proc::command(super::encoder::ffprobe_path())
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=codec_type,duration",
            "-of",
            "json",
        ])
        .arg(path)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| AppError::Other(format!("Could not verify the saved recording: {e}")))?;
    let status = super::encoder::wait_child(&mut child, Duration::from_secs(15))?;
    if !status.success() {
        return Err(AppError::Other(
            "The saved recording could not be read for verification.".into(),
        ));
    }
    let mut json = String::new();
    child
        .stdout
        .take()
        .ok_or_else(|| AppError::Other("Recording verification returned no data.".into()))?
        .read_to_string(&mut json)?;
    Ok(serde_json::from_str(&json)?)
}

pub fn verify_recording(path: &Path, expected: f64, audio_required: bool) -> AppResult<()> {
    let mut check = Check {
        expected_seconds: expected,
        video_seconds: None,
        audio_seconds: None,
        audio_required,
        passed: false,
        error: None,
    };
    match probe(path) {
        Ok(probe) => {
            check.video_seconds = stream_duration(&probe, "video");
            check.audio_seconds = stream_duration(&probe, "audio");
            check.error = duration_problem(expected, check.video_seconds, "video").or_else(|| {
                audio_required
                    .then(|| duration_problem(expected, check.audio_seconds, "audio"))
                    .flatten()
            });
        }
        Err(e) => check.error = Some(e.to_string()),
    }
    check.passed = check.error.is_none();
    std::fs::write(
        path.with_file_name("recording-check.json"),
        serde_json::to_vec_pretty(&check)?,
    )?;
    match check.error {
        Some(message) => Err(AppError::Other(format!(
            "{message} The available video and original audio files have been kept in the project. Do not use this take without checking it."
        ))),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_video_cannot_hide_behind_full_length_audio() {
        let data: Probe = serde_json::from_str(r#"{"streams":[{"codec_type":"video","duration":"128.821"},{"codec_type":"audio","duration":"513.204"}]}"#).unwrap();
        assert!(duration_problem(513.204, stream_duration(&data, "video"), "video").is_some());
        assert!(duration_problem(513.204, stream_duration(&data, "audio"), "audio").is_none());
    }

    #[test]
    fn missing_or_invalid_audio_is_not_a_successful_audio_recording() {
        for duration in [None, Some("N/A"), Some("NaN"), Some("0")] {
            let data = Probe {
                streams: vec![Stream {
                    codec_type: "audio".into(),
                    duration: duration.map(str::to_string),
                }],
            };
            assert!(duration_problem(10.0, stream_duration(&data, "audio"), "audio").is_some());
        }
        assert!(duration_problem(513.2, Some(513.1), "video").is_none());
    }
}
