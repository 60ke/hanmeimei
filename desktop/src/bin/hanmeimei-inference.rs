use anyhow::{Context, Result, bail, ensure};
use std::path::Path;
fn main() -> Result<()> {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    if args.len() == 1 && args[0] == "--self-test" {
        println!("OK");
        return Ok(());
    }
    ensure!(args.len() >= 3, "缺少推理参数");
    let dir = Path::new(&args[1]);
    let p = Path::new(&args[2]);
    if args[0] == "qwen" {
        println!("{}", qwen(dir, p)?);
    } else if args[0] == "ocr" {
        paddle(
            dir,
            p,
            args.get(3).and_then(|v| v.to_str()).unwrap_or("auto"),
        )?;
    } else {
        bail!("未知模型")
    }
    Ok(())
}
fn qwen(dir: &Path, p: &Path) -> Result<String> {
    let path = |name: &str| Some(dir.join(name).to_string_lossy().into_owned());
    let mut cfg = sherpa_onnx::OfflineRecognizerConfig::default();
    cfg.model_config.num_threads = 4;
    cfg.model_config.qwen3_asr = sherpa_onnx::OfflineQwen3ASRModelConfig {
        conv_frontend: path("conv_frontend.onnx"),
        encoder: path("encoder.int8.onnx"),
        decoder: path("decoder.int8.onnx"),
        tokenizer: path("tokenizer"),
        ..Default::default()
    };
    let wav = sherpa_onnx::Wave::read(&p.to_string_lossy()).context("录音读取失败")?;
    let recognizer = sherpa_onnx::OfflineRecognizer::create(&cfg).context("千问模型加载失败")?;
    let stream = recognizer.create_stream();
    stream.accept_waveform(wav.sample_rate(), wav.samples());
    recognizer.decode(&stream);

    let result = stream.get_result().context("千问语音识别失败")?;
    Ok(result
        .text
        .rsplit("<asr_text>")
        .next()
        .unwrap_or_default()
        .trim()
        .to_owned())
}

use image::{
    RgbImage,
    imageops::{self, FilterType},
};
use ort::{session::Session, value::Tensor};
fn load(path: &Path) -> Result<Session> {
    let mut builder = Session::builder()?
        .with_intra_threads(3)
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(builder.commit_from_file(path)?)
}
fn input(img: &RgbImage, w: usize, det: bool) -> Result<Tensor<f32>> {
    let h = img.height() as usize;
    let mut v = vec![0.; 3 * h * w];
    for (x, y, p) in img.enumerate_pixels() {
        for c in 0..3 {
            let n = p[2 - c] as f32 / 255.;
            v[(c * h + y as usize) * w + x as usize] = if det {
                (n - [0.485, 0.456, 0.406][c]) / [0.229, 0.224, 0.225][c]
            } else {
                n * 2. - 1.
            };
        }
    }
    Ok(Tensor::from_array(([1, 3, h, w], v))?)
}
fn paddle(root: &Path, p: &Path, lang: &str) -> Result<()> {
    let (w, h) = image::image_dimensions(p)?;
    ensure!(
        w > 0 && h > 0 && w as u64 * h as u64 <= 100_000_000,
        "图片尺寸不支持"
    );
    let img = image::open(p)?.into_rgb8();
    let scale = (1536. / w.max(h) as f32).min(1.);
    let dim = |a: u32| ((a as f32 * scale / 32.).round() as u32).max(1) * 32;
    let small = imageops::resize(&img, dim(w), dim(h), FilterType::Triangle);
    let mut detector = load(&root.join("pp-ocrv6-small/PP-OCRv6_small_det.onnx"))?;
    let out = detector.run(ort::inputs![input(&small, dim(w) as usize, true)?])?;
    let (shape, scores) = out[0].try_extract_tensor::<f32>()?;
    ensure!(shape.len() == 4, "检测器输出异常");
    let (sw, sh) = (shape[3] as usize, shape[2] as usize);
    ensure!(sw * sh == scores.len(), "检测尺寸异常");
    let mut foreground: Vec<_> = scores.iter().map(|&s| s > 0.2).collect();
    let mut boxes = Vec::new();
    for i in 0..scores.len() {
        if !foreground[i] {
            continue;
        }
        foreground[i] = false;
        let mut todo = vec![i];
        let (mut x, mut y, mut r, mut b) = (sw, sh, 0, 0);
        let (mut sum, mut count) = (0., 0);
        while let Some(j) = todo.pop() {
            let (a, c) = (j % sw, j / sw);
            x = x.min(a);
            y = y.min(c);
            r = r.max(a + 1);
            b = b.max(c + 1);
            sum += scores[j];
            count += 1;
            for yy in c.saturating_sub(1)..=(c + 1).min(sh - 1) {
                for xx in a.saturating_sub(1)..=(a + 1).min(sw - 1) {
                    let k = yy * sw + xx;
                    if std::mem::take(&mut foreground[k]) {
                        todo.push(k)
                    }
                }
            }
        }
        if r - x < 3 || b - y < 3 || sum < 0.45 * count as f32 {
            continue;
        }
        let pad = 7 * (r - x) * (b - y) / (10 * (r - x + b - y));
        let sx = |a: usize| (a.min(sw) as u64 * w as u64 / sw as u64) as u32;
        let sy = |a: usize| (a.min(sh) as u64 * h as u64 / sh as u64) as u32;
        let (l, t) = (sx(x.saturating_sub(pad)), sy(y.saturating_sub(pad)));
        boxes.push((t, l, sx(r + pad) - l, sy(b + pad) - t));
    }
    boxes.sort_unstable();
    for i in 1..boxes.len() {
        let mut j = i;
        while j > 0 && boxes[j].0.abs_diff(boxes[j - 1].0) < 10 && boxes[j].1 < boxes[j - 1].1 {
            boxes.swap(j - 1, j);
            j -= 1
        }
    }
    let (folder, model, dict) = match lang {
        "ko" => (
            "pp-ocrv5-korean-mobile",
            "korean_PP-OCRv5_mobile_rec.onnx",
            "ppocrv5_korean_dict.txt",
        ),
        "ru" => (
            "pp-ocrv5-cyrillic-mobile",
            "cyrillic_PP-OCRv5_mobile_rec.onnx",
            "ppocrv5_cyrillic_dict.txt",
        ),
        _ => (
            "pp-ocrv6-small",
            "PP-OCRv6_small_rec.onnx",
            "ppocrv6_dict.txt",
        ),
    };
    let folder = root.join(folder);
    let mut engine = load(&folder.join(model))?;
    let dict = std::fs::read_to_string(folder.join(dict))?;
    let mut chars = vec![""];
    chars.extend(dict.lines());
    chars.push(" ");
    println!(
        "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext"
    );
    for (i, (y, x, bw, bh)) in boxes.into_iter().take(3000).enumerate() {
        if bw == 0 || bh == 0 {
            continue;
        }
        let mut line = imageops::crop_imm(&img, x, y, bw, bh).to_image();
        if bh * 2 > bw * 3 {
            line = imageops::rotate270(&line)
        }
        let width = (48. * line.width() as f32 / line.height() as f32)
            .ceil()
            .clamp(1., 3200.) as u32;
        let resized = imageops::resize(&line, width, 48, FilterType::Triangle);
        let out = engine.run(ort::inputs![input(
            &resized,
            width.max(320) as usize,
            false
        )?])?;
        let (shape, scores) = out[0].try_extract_tensor::<f32>()?;
        ensure!(
            shape.last() == Some(&(chars.len() as i64)),
            "字典与模型不匹配"
        );
        let (mut last, mut sum, mut count, mut text) = (0, 0., 0, String::new());
        for row in scores.chunks_exact(chars.len()) {
            let idx = row
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .unwrap()
                .0;
            if idx != 0 && idx != last {
                text.push_str(chars[idx]);
                sum += row[idx];
                count += 1
            }
            last = idx;
        }
        if count > 0 && sum >= 0.45 * count as f32 {
            println!(
                "5\t1\t1\t1\t{i:05}\t1\t{x}\t{y}\t{bw}\t{bh}\t{}\t{}",
                100. * sum / count as f32,
                text.trim()
            )
        }
    }
    Ok(())
}

#[test]
fn inference_inputs() -> Result<()> {
    // Exercise both native modules in the same process as the packaged worker.
    let sample = tempfile::tempdir()?;
    let wave = sample.path().join("sample.wav");
    let filename = wave.to_str().unwrap();
    assert!(sherpa_onnx::write(filename, &[0.; 1600], 16000));
    assert_eq!(
        sherpa_onnx::Wave::read(filename).unwrap().sample_rate(),
        16000
    );
    let image = RgbImage::from_pixel(1, 1, image::Rgb([255, 0, 0]));
    let t = input(&image, 2, false)?;
    assert_eq!(
        t.try_extract_tensor::<f32>()?.1,
        &[-1., 0., -1., 0., 1., 0.]
    );
    Ok(())
}
