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

/// A few frames spread over a video, as pictures.
pub async fn frames(path: &Path, count: usize) -> Result<Vec<Picture>, String> {
    let Some(ff) = ffmpeg() else {
        return Err("ffmpeg is not installed, so video cannot be opened here. With ffmpeg installed, videos are read as frames.".into());
    };
    let dir = std::env::temp_dir().join(format!("hashgentic-frames-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // Probe the length, then take frames evenly spaced through it.
    let probe = tokio::process::Command::new(&ff)
        .arg("-i")
        .arg(path)
        .stdin(std::process::Stdio::null())
        .output()
        .await
        .map_err(|e| e.to_string())?;
    let info = String::from_utf8_lossy(&probe.stderr).to_string();
    let seconds = info
        .split("Duration: ")
        .nth(1)
        .and_then(|d| d.split(',').next())
        .and_then(|d| {
            let p: Vec<f64> = d.trim().split(':').filter_map(|x| x.parse().ok()).collect();
            (p.len() == 3).then(|| p[0] * 3600.0 + p[1] * 60.0 + p[2])
        })
        .unwrap_or(10.0)
        .max(0.5);
    let count = count.clamp(1, 12);
    let mut out = Vec::new();
    for i in 0..count {
        let at = seconds * (i as f64 + 0.5) / count as f64;
        let file = dir.join(format!("f{i}.png"));
        let ok = tokio::process::Command::new(&ff)
            .args(["-hide_banner", "-loglevel", "error", "-ss", &format!("{at:.2}"), "-i"])
            .arg(path)
            .args(["-frames:v", "1", "-vf", "scale='min(1280,iw)':-2", "-y"])
            .arg(&file)
            .stdin(std::process::Stdio::null())
            .status()
            .await
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            if let Ok(b) = std::fs::read(&file) {
                out.push(picture(&b, &format!("frame at {at:.1}s of {seconds:.1}s"))?);
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    if out.is_empty() {
        return Err("no frame could be taken from this video".into());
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
    fn knows_pictures_and_videos_by_name() {
        assert!(is_image(Path::new("a/Shot.PNG")));
        assert!(is_video(Path::new("clip.mov")));
        assert!(!is_image(Path::new("notes.txt")));
    }
}
