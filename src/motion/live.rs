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
