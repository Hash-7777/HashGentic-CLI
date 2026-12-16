use super::{
    encode::encode,
    presets::{Preset, NAMES},
};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use std::{fs, io::Cursor, path::Path, process::Command};

fn run(program: &Path, args: &[&str], input: &Path, tail: &[&str]) -> Vec<u8> {
    let result = Command::new(program).args(args).arg(input).args(tail).output().unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    result.stdout
}

fn frame(n: u32, preset: Preset) -> Vec<u8> {
    let (w, h) = preset.size();
    // Draw in the target aspect ratio at a small size to keep the live test quick.
    let (width, height) = (320 * w / w.max(h), 320 * h / w.max(h));
    let center = 40 + (width - 80) * n / 60;
    let pic = RgbaImage::from_fn(width, height, |x, y| {
        let r = (x as i32 - center as i32).pow(2) + (y as i32 - (height / 2) as i32).pow(2);
        if r < 32 * 32 {
            Rgba([255, 173, 59, 255])
        } else if r < 36 * 36 {
            Rgba([255, 246, 219, 255])
        } else {
            Rgba([18, (30 + y / 3) as u8, (74 + x / 2) as u8, 192])
        }
    });
    let mut buf = Cursor::new(Vec::new());
    let image = DynamicImage::ImageRgba8(pic);
    if preset.needs_png() {
        image.write_to(&mut buf, ImageFormat::Png).unwrap();
    } else {
        image.to_rgb8().write_to(&mut buf, ImageFormat::Jpeg).unwrap();
    }
    buf.into_inner()
}

#[tokio::test]
#[ignore = "needs ffmpeg and ffprobe"]
async fn every_preset() {
    let ff = crate::media::ffmpeg().expect("ffmpeg");
    let root = super::encode::Scratch::new(&std::env::temp_dir()).unwrap();
    let folder = root.0.join("film test");
    fs::create_dir(&folder).unwrap();
    let wav = folder.join("test tone.wav");
    run(
        &ff,
        &["-v", "error", "-f", "lavfi", "-i", "sine=frequency=440:duration=2"],
        &wav,
        &[],
    );
    for &name in NAMES {
        eprintln!("Encoding {name}");
        let p = Preset::new(name, (320, 180), 30).unwrap();
        let (tx, rx) = tokio::sync::mpsc::channel(2);
        let send = async {
            for n in 0..60 {
                if tx.send(frame(n, p)).await.is_err() {
                    break;
                }
            }
            drop(tx);
        };
        let mut count = 0;
        let ((), result) = tokio::join!(send, encode(p, &folder, name, Some(&wav), 60, rx, |n| count = n));
        let file = result.unwrap();
        assert_eq!(count, 60);
        let input = if name == "png" {
            assert!(file.join("sound.wav").metadata().unwrap().len() > 44);
            file.join("%06d.png")
        } else {
            file
        };
        let streams = run(
            Path::new("ffprobe"),
            &["-v", "error", "-count_frames", "-show_streams", "-of", "json"],
            &input,
            &[],
        );
        let info: serde_json::Value = serde_json::from_slice(&streams).unwrap();
        let video = &info["streams"][0];
        assert_eq!(video["nb_read_frames"], "60", "{info}");
        assert_eq!(video["width"], p.size().0);
        assert_eq!(video["height"], p.size().1);
        if !matches!(name, "png" | "gif") {
            assert_eq!(info["streams"][1]["sample_rate"], "48000");
            assert_eq!(info["streams"][1]["channels"], 2);
        }
        let bytes = run(
            &ff,
            &["-v", "error", "-i"],
            &input,
            &[
                "-vf",
                "select=eq(n\\,29),scale=320:-1",
                "-frames:v",
                "1",
                "-f",
                "image2pipe",
                "-c:v",
                "png",
                "pipe:1",
            ],
        );
        let still = image::load_from_memory(&bytes).unwrap().to_rgb8();
        let gold = |x, y| {
            let [r, g, b] = still.get_pixel(x, y).0;
            r > 200 && g > 100 && b < 130
        };
        let width = (0..still.width()).filter(|&x| gold(x, still.height() / 2)).count();
        let height = (0..still.height()).filter(|&y| gold(still.width() / 2, y)).count();
        assert!(
            width > 50 && width.abs_diff(height) <= 5,
            "{name} circle measured {width} by {height}"
        );
        if let Some(dir) = std::env::var_os("FILM_STILLS") {
            fs::create_dir_all(&dir).unwrap();
            fs::write(Path::new(&dir).join(format!("{name}.png")), bytes).unwrap();
        }
    }
}

#[tokio::test]
#[ignore = "needs a headless browser"]
async fn browser_page() {
    use super::{browser::Browser, serve::Server};
    use serde_json::json;
    let dir = super::encode::Scratch::new(&std::env::temp_dir()).unwrap();
    fs::write(
        dir.0.join("index.html"),
        r##"<!doctype html>
<meta charset="utf-8"><style>body{margin:0;background:#101725}</style>
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 540" width="960" height="540">
<rect width="960" height="540" fill="#101725"/>
<g fill="none" stroke="#6ed9be" stroke-width="3">
<circle cx="680" cy="270" r="180" opacity=".25"/>
<circle cx="710" cy="270" r="150" opacity=".45"/>
<circle cx="740" cy="270" r="120" opacity=".7"/>
<circle cx="770" cy="270" r="90"/>
</g><circle cx="800" cy="270" r="60" fill="#ffb959"/>
<g font-family="sans-serif" fill="#f6f8fc">
<text x="76" y="190" font-size="22" letter-spacing="4" fill="#6ed9be">HASHGENTIC 1.2</text>
<text x="70" y="285" font-size="92" font-weight="bold">Motion</text>
<text x="76" y="344" font-size="24">Private page test</text></g></svg>"##,
    )
    .unwrap();
    let server = Server::start(&dir.0).await.unwrap();
    let other = Server::start(&dir.0).await.unwrap();
    let mut browser = Browser::start(&server).await.unwrap();
    let profile = browser.profile().to_owned();
    let result = async {
        browser.test_data_page().await?;
        browser
            .call(
                "Emulation.setDeviceMetricsOverride",
                json!({"width":960,"height":540,"deviceScaleFactor":1,"mobile":false}),
            )
            .await?;
        browser.open().await?;
        let offline = browser
            .evaluate(&format!(
                "Promise.all([fetch('./').then(r=>r.ok),fetch({},{{mode:'no-cors'}}).then(()=>false,()=>true)])",
                json!(other.url())
            ))
            .await?;
        let picture = browser.screenshot(true).await?;
        Ok::<_, std::io::Error>((offline, picture))
    }
    .await;
    browser.stop().await;
    other.stop().await;
    server.stop().await;
    assert!(!profile.exists());
    let (offline, bytes) = result.unwrap();
    assert_eq!(offline, json!([true, true]));
    let image = image::load_from_memory(&bytes).unwrap().to_rgb8();
    assert_eq!(image.dimensions(), (960, 540));
    assert_eq!(image.get_pixel(800, 270).0, [255, 185, 89]);
    if let Some(dir) = std::env::var_os("FILM_STILLS") {
        fs::create_dir_all(&dir).unwrap();
        fs::write(Path::new(&dir).join("browser.png"), bytes).unwrap();
    }
}
