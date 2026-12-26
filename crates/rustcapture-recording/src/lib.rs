/*
 * FFmpeg screen & GIF recorder inspired by ShareX's ScreenRecorder & FFmpegCLIManager
 * (Copyright (c) 2007-2026 ShareX Team, GPL-3.0).
 */

use regex::Regex;
use rustcapture_core::{CaptureError, Rect, Result};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordingFormat {
    Mp4,
    Webm,
    Gif,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordingOptions {
    pub format: RecordingFormat,
    pub region: Option<Rect>,
    pub fps: u32,
    pub codec: String,
    pub audio_device: Option<String>,
    pub include_cursor: bool,
    pub output_path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDevice {
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordingStatus {
    pub is_recording: bool,
    pub elapsed_ms: u64,
    pub format: Option<RecordingFormat>,
    pub output_path: Option<String>,
}

pub fn find_ffmpeg(custom_path: Option<&str>) -> Option<PathBuf> {
    if let Some(p) = custom_path.filter(|s| !s.trim().is_empty()) {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for candidate in [
                dir.join("ffmpeg.exe"),
                dir.join("ffmpeg"),
                dir.join("binaries").join("ffmpeg.exe"),
            ] {
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    if let Ok(path_var) = std::env::var("PATH") {
        let sep = if cfg!(windows) { ';' } else { ':' };
        let bin_name = if cfg!(windows) {
            "ffmpeg.exe"
        } else {
            "ffmpeg"
        };
        for dir in path_var.split(sep) {
            let candidate = Path::new(dir).join(bin_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    #[cfg(windows)]
    {
        if let Some(local) = dirs_winget_ffmpeg() {
            return Some(local);
        }
    }

    None
}

#[cfg(windows)]
fn dirs_winget_ffmpeg() -> Option<PathBuf> {
    let local_app = std::env::var_os("LOCALAPPDATA")?;
    let link = PathBuf::from(&local_app)
        .join("Microsoft")
        .join("WinGet")
        .join("Links")
        .join("ffmpeg.exe");
    if link.is_file() {
        return Some(link);
    }
    let packages = PathBuf::from(local_app)
        .join("Microsoft")
        .join("WinGet")
        .join("Packages");
    if let Ok(entries) = std::fs::read_dir(packages) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("Gyan.FFmpeg") {
                if let Some(found) = find_exe_recursive(&entry.path(), "ffmpeg.exe", 4) {
                    return Some(found);
                }
            }
        }
    }
    None
}

#[cfg(windows)]
fn find_exe_recursive(dir: &Path, target: &str, depth: usize) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() && p.file_name().and_then(|n| n.to_str()) == Some(target) {
            return Some(p);
        }
        if p.is_dir() {
            if let Some(found) = find_exe_recursive(&p, target, depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

pub fn list_audio_devices(ffmpeg_path: &Path) -> Result<Vec<AudioDevice>> {
    #[cfg(windows)]
    {
        let mut cmd = Command::new(ffmpeg_path);
        cmd.args(["-list_devices", "true", "-f", "dshow", "-i", "dummy"]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        let output = cmd
            .output()
            .map_err(|e| CaptureError::RecordingError(format!("Failed to run ffmpeg: {e}")))?;
        let stderr = String::from_utf8_lossy(&output.stderr);
        Ok(parse_dshow_audio_devices(&stderr))
    }
    #[cfg(not(windows))]
    {
        let _ = ffmpeg_path;
        Ok(Vec::new())
    }
}

pub fn parse_dshow_audio_devices(stderr: &str) -> Vec<AudioDevice> {
    let re = Regex::new(r#"\[dshow[^\]]*\]\s+"([^"]+)"\s+\(audio\)"#).unwrap();
    let mut devices = Vec::new();
    for line in stderr.lines() {
        if let Some(cap) = re.captures(line) {
            let name = cap[1].to_string();
            if !devices.iter().any(|d: &AudioDevice| d.name == name) {
                devices.push(AudioDevice {
                    name,
                    kind: "dshow".to_string(),
                });
            }
        }
    }
    devices
}

pub fn build_capture_args(opts: &RecordingOptions, target_file: &Path) -> Vec<String> {
    let fps = opts.fps.clamp(1, 120);
    let mut args = vec![
        "-y".to_string(),
        "-f".to_string(),
        "gdigrab".to_string(),
        "-thread_queue_size".to_string(),
        "1024".to_string(),
        "-rtbufsize".to_string(),
        "256M".to_string(),
        "-framerate".to_string(),
        fps.to_string(),
        "-draw_mouse".to_string(),
        if opts.include_cursor { "1" } else { "0" }.to_string(),
    ];

    if let Some(r) = opts.region {
        let w = (r.width.max(2) / 2) * 2;
        let h = (r.height.max(2) / 2) * 2;
        args.extend([
            "-offset_x".to_string(),
            r.x.to_string(),
            "-offset_y".to_string(),
            r.y.to_string(),
            "-video_size".to_string(),
            format!("{w}x{h}"),
        ]);
    }

    args.extend(["-i".to_string(), "desktop".to_string()]);

    if opts.format != RecordingFormat::Gif {
        if let Some(audio) = opts
            .audio_device
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            args.extend([
                "-f".to_string(),
                "dshow".to_string(),
                "-thread_queue_size".to_string(),
                "1024".to_string(),
                "-rtbufsize".to_string(),
                "256M".to_string(),
                "-i".to_string(),
                format!("audio={audio}"),
            ]);
        }
    }

    match opts.format {
        RecordingFormat::Gif => {
            // Capture fast lossless intermediate MP4 before 2-pass palettegen/paletteuse (ShareX pattern)
            args.extend([
                "-c:v".to_string(),
                "libx264".to_string(),
                "-preset".to_string(),
                "ultrafast".to_string(),
                "-tune".to_string(),
                "zerolatency".to_string(),
                "-qp".to_string(),
                "0".to_string(),
                "-vf".to_string(),
                "scale=trunc(iw/2)*2:trunc(ih/2)*2".to_string(),
            ]);
        }
        RecordingFormat::Webm => {
            args.extend([
                "-c:v".to_string(),
                "libvpx-vp9".to_string(),
                "-deadline".to_string(),
                "realtime".to_string(),
                "-cpu-used".to_string(),
                "6".to_string(),
                "-b:v".to_string(),
                "0".to_string(),
                "-crf".to_string(),
                "30".to_string(),
                "-pix_fmt".to_string(),
                "yuv420p".to_string(),
            ]);
            if opts.audio_device.is_some() {
                args.extend(["-c:a".to_string(), "libopus".to_string()]);
            }
        }
        RecordingFormat::Mp4 => {
            let codec = if opts.codec.trim().is_empty() {
                "libx264"
            } else {
                opts.codec.as_str()
            };
            args.extend([
                "-c:v".to_string(),
                codec.to_string(),
                "-preset".to_string(),
                "veryfast".to_string(),
                "-crf".to_string(),
                "22".to_string(),
                "-pix_fmt".to_string(),
                "yuv420p".to_string(),
                "-vf".to_string(),
                "scale=trunc(iw/2)*2:trunc(ih/2)*2".to_string(),
                "-movflags".to_string(),
                "+faststart".to_string(),
            ]);
            if opts.audio_device.is_some() {
                args.extend([
                    "-c:a".to_string(),
                    "aac".to_string(),
                    "-b:a".to_string(),
                    "160k".to_string(),
                ]);
            }
        }
    }

    args.push(target_file.to_string_lossy().to_string());
    args
}

pub fn build_gif_encode_args(input_mp4: &Path, output_gif: &Path, fps: u32) -> Vec<String> {
    let fps = fps.clamp(1, 50);
    let filter = format!(
        "fps={fps},split[s0][s1];[s0]palettegen=stats_mode=diff[p];[s1][p]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle"
    );
    vec![
        "-y".to_string(),
        "-i".to_string(),
        input_mp4.to_string_lossy().to_string(),
        "-lavfi".to_string(),
        filter,
        output_gif.to_string_lossy().to_string(),
    ]
}

pub struct RecordingSession {
    child: Child,
    ffmpeg_path: PathBuf,
    options: RecordingOptions,
    intermediate_path: PathBuf,
    started_at: Instant,
}

impl RecordingSession {
    pub fn start(ffmpeg_path: PathBuf, options: RecordingOptions) -> Result<Self> {
        if let Some(parent) = options.output_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let intermediate_path = if options.format == RecordingFormat::Gif {
            options.output_path.with_extension("tmp.mp4")
        } else {
            options.output_path.clone()
        };

        let args = build_capture_args(&options, &intermediate_path);
        let mut cmd = Command::new(&ffmpeg_path);
        cmd.args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let child = cmd
            .spawn()
            .map_err(|e| CaptureError::RecordingError(format!("Failed to start FFmpeg: {e}")))?;

        Ok(Self {
            child,
            ffmpeg_path,
            options,
            intermediate_path,
            started_at: Instant::now(),
        })
    }

    pub fn elapsed_ms(&self) -> u64 {
        self.started_at.elapsed().as_millis() as u64
    }

    pub fn format(&self) -> RecordingFormat {
        self.options.format
    }

    pub fn output_path(&self) -> &Path {
        &self.options.output_path
    }

    pub fn stop(mut self) -> Result<PathBuf> {
        if let Some(mut stdin) = self.child.stdin.take() {
            let _ = stdin.write_all(b"q\n");
            let _ = stdin.flush();
        }

        let deadline = Instant::now() + Duration::from_secs(6);
        loop {
            match self.child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(80));
                }
                _ => {
                    let _ = self.child.kill();
                    let _ = self.child.wait();
                    break;
                }
            }
        }

        if !self.intermediate_path.exists() {
            return Err(CaptureError::RecordingError(
                "FFmpeg exited without producing an output file".into(),
            ));
        }

        if self.options.format == RecordingFormat::Gif {
            let args = build_gif_encode_args(
                &self.intermediate_path,
                &self.options.output_path,
                self.options.fps,
            );
            let mut cmd = Command::new(&self.ffmpeg_path);
            cmd.args(&args);
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);
            let out = cmd.output().map_err(|e| {
                CaptureError::RecordingError(format!("GIF encoding failed to start: {e}"))
            })?;
            let _ = std::fs::remove_file(&self.intermediate_path);
            if !out.status.success() {
                let err = String::from_utf8_lossy(&out.stderr);
                return Err(CaptureError::RecordingError(format!(
                    "GIF encoding failed: {err}"
                )));
            }
        }

        Ok(self.options.output_path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_dshow_audio_devices_from_ffmpeg_stderr() {
        let sample = r#"
[dshow @ 000001] "Integrated Webcam" (video)
[dshow @ 000001] "Microphone Array (Realtek(R) Audio)" (audio)
[dshow @ 000001] "Stereo Mix (Realtek(R) Audio)" (audio)
"#;
        let devices = parse_dshow_audio_devices(sample);
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[0].name, "Microphone Array (Realtek(R) Audio)");
        assert_eq!(devices[1].name, "Stereo Mix (Realtek(R) Audio)");
    }

    #[test]
    fn builds_even_dimensions_for_region_mp4_and_gif_args() {
        let opts = RecordingOptions {
            format: RecordingFormat::Mp4,
            region: Some(Rect::new(10, 20, 801, 601)),
            fps: 60,
            codec: "libx264".into(),
            audio_device: None,
            include_cursor: true,
            output_path: PathBuf::from("out.mp4"),
        };
        let args = build_capture_args(&opts, Path::new("out.mp4"));
        assert!(args.contains(&"800x600".to_string()));
        assert!(args.contains(&"libx264".to_string()));

        let gif_args = build_gif_encode_args(Path::new("tmp.mp4"), Path::new("out.gif"), 15);
        assert!(gif_args.iter().any(|a| a.contains("palettegen")));
    }
}
