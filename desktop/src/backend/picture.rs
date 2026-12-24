use super::*;
use cosmic_text::{Attrs, Buffer, Color, FontSystem, Metrics, Shaping, SwashCache};
use image::{Rgba, RgbaImage, imageops};
type Point = (f32, f32);
fn line(img: &mut RgbaImage, a: Point, b: Point, ink: Rgba<u8>, width: i32) {
    let n = ((b.0 - a.0).abs().max((b.1 - a.1).abs()).ceil() as usize).clamp(1, 100000);
    for i in 0..=n {
        let f = i as f32 / n as f32;
        let x = (a.0 + (b.0 - a.0) * f).round() as i32;
        let y = (a.1 + (b.1 - a.1) * f).round() as i32;
        for u in -width / 2..=(width - 1) / 2 {
            for v in -width / 2..=(width - 1) / 2 {
                if let Some(p) = img.get_pixel_mut_checked((x + u) as u32, (y + v) as u32) {
                    *p = ink
                }
            }
        }
    }
}
fn text(
    img: &mut RgbaImage,
    fonts: &mut FontSystem,
    t: &str,
    bounds: [u32; 4],
    ink: Rgba<u8>,
    size: f32,
) {
    let [x, y, w, h] = bounds;
    let mut buf = Buffer::new(fonts, Metrics::new(size, size * 1.2));
    let mut buf = buf.borrow_with(fonts);
    buf.set_size(Some(w as f32), Some(h as f32));
    buf.set_text(t, &Attrs::new(), Shaping::Advanced);
    buf.shape_until_scroll(true);
    buf.draw(
        &mut SwashCache::new(),
        Color::rgb(ink[0], ink[1], ink[2]),
        |u, v, ww, hh, col| {
            for i in u..u + ww as i32 {
                for j in v..v + hh as i32 {
                    if i >= 0
                        && j >= 0
                        && (i as u32) < w
                        && (j as u32) < h
                        && let Some(p) = img.get_pixel_mut_checked(x + i as u32, y + j as u32)
                    {
                        let alpha = col.a() as u32;
                        for c in 0..3 {
                            p[c] =
                                ((p[c] as u32 * (255 - alpha) + ink[c] as u32 * alpha) / 255) as u8;
                        }
                    }
                }
            }
        },
    );
}
pub fn paint(
    img: &mut RgbaImage,
    mode: &str,
    a: Point,
    b: Point,
    r: &Value,
    cfg: &Value,
) -> Result<()> {
    let style = &cfg["native_forms"]["effects"];
    let width = s(style, "strokeWidth")
        .parse::<i32>()
        .unwrap_or(3)
        .clamp(1, 32);
    let color = u32::from_str_radix(s(style, "annotationColor").trim_start_matches('#'), 16)
        .unwrap_or(0xed3d37);
    let ink = Rgba([(color >> 16) as u8, (color >> 8) as u8, color as u8, 255]);
    let (x, y) = a;
    let (u, v) = b;
    let mut draw = |a, b| line(img, a, b, ink, width);
    match mode {
        "box" => {
            draw(a, (x, v));
            draw((x, v), b);
            draw(b, (u, y));
            draw((u, y), a)
        }
        "line" => draw(a, b),
        "arrow" => {
            draw(a, b);
            let theta = (y - v).atan2(x - u);
            for angle in [theta - 0.45, theta + 0.45] {
                draw(b, (u + 14. * angle.cos(), v + 14. * angle.sin()))
            }
        }
        "circle" => {
            let point = |i: usize| {
                let theta = i as f32 * std::f32::consts::TAU / 720.;
                (
                    (x + u + (u - x) * theta.cos()) / 2.,
                    (y + v + (v - y) * theta.sin()) / 2.,
                )
            };
            for i in 0..720 {
                draw(point(i), point(i + 1))
            }
        }
        "pen" => {
            let pts: Vec<Point> = serde_json::from_value(r["stroke"].clone())?;
            for pair in pts.windows(2) {
                draw(pair[0], pair[1])
            }
        }
        "number" | "text" => {
            let label = match s(r, "label") {
                "" if mode == "number" => "1",
                "" => bail!("请输入标注文字"),
                v => v,
            };
            let size = s(style, "fontSize")
                .parse::<f32>()
                .unwrap_or(24.)
                .clamp(8., 128.);
            text(
                img,
                &mut FontSystem::new(),
                label,
                [x as u32, y as u32, img.width(), img.height()],
                ink,
                size,
            )
        }
        _ => bail!("请选择标注工具"),
    }
    Ok(())
}
impl Host {
    pub fn overlay(&mut self, p: &Path, out: &Path) -> Result<()> {
        let mut img = image::open(p)?.to_rgba8();
        let mut fonts = FontSystem::new();
        let tsv = if self.cfg["ocr_engine"]
            .as_str()
            .unwrap_or_else(|| Self::ocr_default())
            == "paddle"
        {
            self.paddle_tsv(p)?
        } else {
            super::media::run(self.tesseract_cmd(p).arg("tsv"))?
        };
        let mut lines = std::collections::BTreeMap::new();
        for row in tsv.lines().skip(1) {
            let f: Vec<_> = row.splitn(12, '\t').collect();
            if f.len() != 12 || f[0] != "5" || f[11].trim().is_empty() {
                continue;
            }
            let (x, y, w, h) = (
                f[6].parse::<u32>()?,
                f[7].parse::<u32>()?,
                f[8].parse::<u32>()?,
                f[9].parse::<u32>()?,
            );
            let item =
                lines
                    .entry((f[2], f[3], f[4]))
                    .or_insert((x, y, x + w, y + h, String::new()));
            item.0 = item.0.min(x);
            item.1 = item.1.min(y);
            item.2 = item.2.max(x + w);
            item.3 = item.3.max(y + h);
            if !item.4.is_empty() {
                item.4.push(' ')
            }
            item.4.push_str(f[11]);
        }
        ensure!(!lines.is_empty(), "没有识别到文字");
        for (_, (x, y, right, bottom, t)) in lines {
            check()?;
            let trans = self.translate(&json!({"text":t,"kind":"image-translation"}))?;
            let value = s(&trans, "result");
            let (w, h) = (right - x, bottom - y);
            let bg = *img.get_pixel(x, y);
            for i in x..right {
                for j in y..bottom {
                    img.put_pixel(i, j, bg)
                }
            }
            let size = (h as f32 / 1.2)
                .min(
                    w as f32
                        / value
                            .chars()
                            .map(|c| if c.is_ascii() { 0.55 } else { 1. })
                            .sum::<f32>(),
                )
                .max(5.);
            let l = if bg[0] as u16 + bg[1] as u16 + bg[2] as u16 > 382 {
                15
            } else {
                250
            };
            text(
                &mut img,
                &mut fonts,
                value,
                [x, y, w, h + 2],
                Rgba([l, l, l, 255]),
                size,
            );
        }
        img.save(out)?;
        Ok(())
    }
}
fn overlap(a: &RgbaImage, b: &RgbaImage) -> Option<(f32, i32)> {
    let h = a.height() as usize;
    if h < 24 {
        return None;
    }
    let small = |img: &RgbaImage| {
        imageops::grayscale(&imageops::resize(
            img,
            48,
            h as u32,
            imageops::FilterType::Triangle,
        ))
        .into_raw()
    };
    let (a, b) = (small(a), small(b));
    let dist = |offset: usize, n: usize| {
        a[offset * 48..][..n * 48]
            .iter()
            .zip(&b)
            .map(|(a, b)| a.abs_diff(*b) as u64)
            .sum::<u64>() as f32
            / (n * 48) as f32
    };
    let min = (h / 5).max(16);
    let mut hits = (1..=h - min)
        .map(|i| (dist(i, min.min(24)), i))
        .filter(|x| x.0 <= 12.)
        .collect::<Vec<_>>();
    hits.sort_by(|a, b| a.0.total_cmp(&b.0));
    hits.truncate(24);
    for (err, i) in &mut hits {
        *err = dist(*i, h - *i)
    }
    hits.sort_by(|a, b| a.0.total_cmp(&b.0));
    let &(e, n) = hits.first()?;
    if e > 8. || hits.get(1).is_some_and(|v| v.0 - e < 0.25) {
        return None;
    }
    Some((e, n as i32))
}
pub fn offset(a: &RgbaImage, b: &RgbaImage) -> Option<(i32, i32)> {
    if a.dimensions() != b.dimensions() || a == b {
        return None;
    }
    let mut hits = vec![];
    for (old, new, sign) in [(a, b, 1), (b, a, -1)] {
        if let Some((e, n)) = overlap(old, new) {
            hits.push((e, n * sign, 0))
        }
        if let Some((e, n)) = overlap(&imageops::rotate90(old), &imageops::rotate90(new)) {
            hits.push((e, 0, n * sign))
        }
    }
    hits.sort_by(|a, b| a.0.total_cmp(&b.0));
    let &(e, dy, dx) = hits.first()?;
    if hits.get(1).is_some_and(|v| v.0 - e < 0.25) {
        return None;
    }
    Some((dx, dy))
}
pub fn screen(path: &Path) -> Result<RgbaImage> {
    if cfg!(target_os = "macos") {
        media::run(Command::new("screencapture").arg("-x").arg(path))?;
    } else if cfg!(windows) {
        media::run(Command::new("powershell").env("HMM_SHOT",path).args(["-NoProfile","-Command","Add-Type -AssemblyName System.Windows.Forms; $r=[Windows.Forms.SystemInformation]::VirtualScreen; $b=New-Object Drawing.Bitmap $r.Width,$r.Height; $g=[Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($r.X,$r.Y,0,0,$r.Size); $b.Save($env:HMM_SHOT,[Drawing.Imaging.ImageFormat]::Png); $g.Dispose();$b.Dispose()"]))?;
    } else {
        media::run(
            Command::new("spectacle")
                .args(["-b", "-n", "-f", "-o"])
                .arg(path),
        )?;
    }
    Ok(image::open(path)?.to_rgba8())
}
pub fn scroll(p: &Path, rect: [u32; 4], dims: (u32, u32)) -> Result<RgbaImage> {
    let [l, t, w, h] = rect;
    ensure!(w.min(h) >= 32, "滚动区域过小");
    let start = std::time::Instant::now();
    let mut last = start;
    let mut image = RgbaImage::new(0, 0);
    let mut prev = None;
    let (mut x, mut y) = (0, 0);
    let mut changed = false;
    loop {
        check()?;
        std::thread::sleep(Duration::from_millis(350));
        let frame = screen(p)?;
        ensure!(frame.dimensions() == dims, "屏幕尺寸已改变");
        let cur = imageops::crop_imm(&frame, l, t, w, h).to_image();
        if let Some(old) = prev.as_ref() {
            if let Some((dx, dy)) = offset(old, &cur) {
                let nx = x + dx;
                let ny = y + dy;
                let left = nx.min(0);
                let top = ny.min(0);
                let width = (image.width() as i32).max(nx + w as i32) - left;
                let height = (image.height() as i32).max(ny + h as i32) - top;
                ensure!(
                    width as i64 * height as i64 <= 100000000,
                    "长截图超过像素上限"
                );
                x = nx - left;
                y = ny - top;
                if image.dimensions() != (width as u32, height as u32) {
                    let mut out = RgbaImage::new(width as u32, height as u32);
                    imageops::replace(&mut out, &cur, x.into(), y.into());
                    imageops::replace(&mut out, &image, (-left).into(), (-top).into());
                    image = out;
                    changed = true;
                    last = std::time::Instant::now();
                }
                prev = Some(cur)
            }
        } else {
            image = cur.clone();
            prev = Some(cur)
        }
        if start.elapsed().as_secs() >= 45
            || last.elapsed().as_secs_f32() > if changed { 2.5 } else { 7. }
        {
            break;
        }
    }
    ensure!(changed, "没有检测到可拼接的滚动");
    Ok(image)
}
#[test]
fn scrolling() {
    let im = RgbaImage::from_fn(120, 160, |x, y| {
        Rgba([((x * 67 + y * y * 31 + x * y) % 255) as u8, 0, 255, 255])
    });
    let a = imageops::crop_imm(&im, 0, 0, 120, 100).to_image();
    let b = imageops::crop_imm(&im, 0, 37, 120, 100).to_image();
    assert_eq!(offset(&a, &b), Some((0, 37)));
    assert_eq!(offset(&b, &a), Some((0, -37)));
    assert_eq!(offset(&a, &a), None)
}
