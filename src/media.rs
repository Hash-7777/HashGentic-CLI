//! Pictures and video for the model to see, and pictures it makes.
//!
//! A picture is read, made smaller when it is larger than models take, and
//! sent to the model inside the conversation. A video is turned into a few
//! frames with ffmpeg, when it is installed, and sent the same way.

use base64::Engine;
use image::GenericImageView;
use std::path::{Path, PathBuf};

/// The longest side a picture is sent at.
const MOST_SIDE: u32 = 1568;
/// Frames taken from a video.
pub const FRAMES: usize = 6;

/// A picture ready to send: its media type and base64 data.
#[derive(Clone, Debug)]
pub struct Picture {
    pub media_type: String,
    pub data: String,
    pub note: String,
}

pub fn is_image(path: &Path) -> bool {
    matches!(
        path.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref(),
        Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp")
    )
}

pub fn is_video(path: &Path) -> bool {
    matches!(
        path.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref(),
        Some("mp4" | "mov" | "m4v" | "webm" | "mkv" | "avi")
    )
}

/// A picture from bytes, scaled down to at most MOST_SIDE and sent as PNG
/// (or JPEG for photographs that would be large).
pub fn picture(bytes: &[u8], note: &str) -> Result<Picture, String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("not a picture HashGentic can read: {e}"))?;
    let (w, h) = img.dimensions();
    let img = if w.max(h) > MOST_SIDE {
        img.resize(MOST_SIDE, MOST_SIDE, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let (nw, nh) = img.dimensions();
    let mut out = std::io::Cursor::new(Vec::new());
    let mut media_type = "image/png";
    img.write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    if out.get_ref().len() > 1_500_000 {
        out = std::io::Cursor::new(Vec::new());
        img.to_rgb8()
            .write_to(&mut out, image::ImageFormat::Jpeg)
            .map_err(|e| e.to_string())?;
        media_type = "image/jpeg";
    }
    Ok(Picture {
        media_type: media_type.into(),
        data: base64::engine::general_purpose::STANDARD.encode(out.get_ref()),
        note: format!("{note} ({w}x{h}, sent at {nw}x{nh})"),
    })
}

pub fn ffmpeg() -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = vec![
        "/opt/homebrew/bin/ffmpeg".into(),
        "/usr/local/bin/ffmpeg".into(),
        "/usr/bin/ffmpeg".into(),
    ];
    #[cfg(windows)]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            c.push(PathBuf::from(local).join(r"Microsoft\WinGet\Links\ffmpeg.exe"));
        }
        c.push(r"C:\ProgramData\chocolatey\bin\ffmpeg.exe".into());
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for d in std::env::split_paths(&paths) {
            c.push(d.join(if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" }));
        }
    }
    c.into_iter().find(|p| p.is_file())
}

/// A few frames spread over the video, or requested instants in caller order.
pub async fn frames(path: &Path, count: usize) -> Result<Vec<Picture>, String> {
    sample(path, count, None).await
}

pub fn video_times(value: &serde_json::Value) -> Result<Vec<f64>, String> {
    let times = value
        .as_array()
        .filter(|v| (1..=12).contains(&v.len()))
        .ok_or("Use one to twelve video times in seconds.")?;
    times
        .iter()
        .map(|t| {
            t.as_f64()
                .filter(|t| *t >= 0. && t.is_finite())
                .ok_or_else(|| "Video times must be nonnegative seconds.".to_string())
        })
        .collect()
}

fn duration(info: &str) -> Option<f64> {
    let parts = info.split_once("Duration: ")?.1.split(',').next()?.trim();
    let mut fields = parts.split(':');
    let h = fields.next()?.parse::<f64>().ok()?;
    let m = fields.next()?.parse::<f64>().ok()?;
    let s = fields.next()?.parse::<f64>().ok()?;
    let seconds = h * 3600. + m * 60. + s;
    (seconds.is_finite() && seconds > 0. && fields.next().is_none()).then_some(seconds)
}

pub(crate) async fn sample(path: &Path, count: usize, requested: Option<&[f64]>) -> Result<Vec<Picture>, String> {
    let ff = ffmpeg().ok_or("Video sampling needs ffmpeg.")?;
    let path = path.canonicalize().map_err(|e| e.to_string())?;
    if !path.is_file() {
        return Err("Choose a local movie.".into());
    }
    let decoder = || {
        let mut cmd = tokio::process::Command::new(&ff);
        cmd.args([
            "-hide_banner",
            "-nostdin",
            "-protocol_whitelist",
            "file",
            "-format_whitelist",
            "mov,mp4,m4a,3gp,3g2,mj2,matroska,webm,avi",
        ])
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true);
        cmd
    };
    let wait = std::time::Duration::from_secs(30);
    let probe = tokio::time::timeout(wait, decoder().arg("-i").arg(&path).output())
        .await
        .map_err(|_| "Video probe timed out.")?
        .map_err(|e| e.to_string())?;
    let seconds = duration(&String::from_utf8_lossy(&probe.stderr));
    let count = count.clamp(1, 12);
    let times: Vec<f64> = if let Some(samples) = requested {
        if !(1..=12).contains(&samples.len())
            || samples
                .iter()
                .any(|t| !t.is_finite() || *t < 0. || seconds.is_some_and(|end| *t >= end))
        {
            return Err("Supply up to twelve times inside the source video.".into());
        }
        samples.to_vec()
    } else {
        let length = seconds.ok_or("Could not measure video duration. Supply explicit times in seconds.")?;
        (0..count).map(|i| length * (i as f64 + 0.5) / count as f64).collect()
    };
    let mut out = Vec::new();
    for at in times {
        // Pipe a single scaled picture. A seek is a request, not a measured presentation timestamp.
        let frame = tokio::time::timeout(
            wait,
            decoder()
                .args(["-v", "error", "-ss", &format!("{at:.6}"), "-i"])
                .arg(&path)
                .args([
                    "-map",
                    "0:v:0",
                    "-frames:v",
                    "1",
                    "-vf",
                    "scale=1280:1280:force_original_aspect_ratio=decrease:force_divisible_by=2",
                    "-c:v",
                    "png",
                    "-f",
                    "image2pipe",
                    "pipe:1",
                ])
                .output(),
        )
        .await
        .map_err(|_| "Frame sampling timed out.")?
        .map_err(|e| e.to_string())?;
        if !frame.status.success() || frame.stdout.is_empty() {
            if requested.is_some() {
                return Err(format!("No frame decoded for the requested seek at {at:.6}s."));
            }
            continue;
        }
        let length = seconds.map(|n| format!(" of {n:.3}s")).unwrap_or_default();
        out.push(picture(
            &frame.stdout,
            &format!("requested video time {at:.6}s{length}"),
        )?);
    }
    if out.is_empty() {
        return Err("No frame could be taken from this video.".into());
    }
    Ok(out)
}

/// A picture made by an image model, as PNG bytes. Uses the OpenAI images
/// API with the person's key.
pub async fn generate(prompt: &str, size: &str, model: &str, key: &str) -> Result<Vec<u8>, String> {
    let c = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(180))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = c
        .post("https://api.openai.com/v1/images/generations")
        .bearer_auth(key)
        .json(&serde_json::json!({ "model": model, "prompt": prompt, "size": size, "n": 1 }))
        .send()
        .await
        .map_err(|e| format!("the image service could not be reached: {e}"))?;
    let status = resp.status();
    let v: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        let msg = v.pointer("/error/message").and_then(|m| m.as_str()).unwrap_or("error");
        return Err(format!(
            "the image service answered {}: {}",
            status.as_u16(),
            crate::secrets::redact(msg)
        ));
    }
    if let Some(b64) = v.pointer("/data/0/b64_json").and_then(|x| x.as_str()) {
        return base64::engine::general_purpose::STANDARD
            .decode(b64)
            .map_err(|e| e.to_string());
    }
    if let Some(url) = v.pointer("/data/0/url").and_then(|x| x.as_str()) {
        let page = crate::web::fetch(url).await?;
        return page
            .bytes
            .ok_or_else(|| "the picture could not be downloaded".to_string());
    }
    Err("the image service sent no picture".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_large_picture_is_made_smaller_for_the_model() {
        let img = image::RgbImage::from_fn(3000, 1000, |x, _| image::Rgb([(x % 255) as u8, 80, 120]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        let p = picture(bytes.get_ref(), "test").unwrap();
        assert!(
            p.note.contains("3000x1000") && p.note.contains("1568x523"),
            "{}",
            p.note
        );
        assert!(p.media_type == "image/png" || p.media_type == "image/jpeg");
        assert!(!p.data.is_empty());
    }

    #[test]
    fn timestamp_requests_keep_order_and_avoid_invented_durations() {
        use serde_json::json;
        assert_eq!(duration("Duration: 01:02:03.25, start: 0"), Some(3723.25));
        assert!(duration("Duration: N/A, start: 0").is_none());
        assert_eq!(video_times(&json!([1.25, 0, 1.25])).unwrap(), [1.25, 0., 1.25]);
        for bad in [json!([]), json!([-1]), json!(["1s"]), json!(vec![0; 13])] {
            assert!(video_times(&bad).is_err());
        }
    }

    #[test]
    fn knows_pictures_and_videos_by_name() {
        assert!(is_image(Path::new("a/Shot.PNG")));
        assert!(is_video(Path::new("clip.mov")));
        assert!(!is_image(Path::new("notes.txt")));
    }
}
