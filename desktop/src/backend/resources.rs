use super::*;
pub fn folder(key: &str) -> Result<PathBuf> {
    Ok(match key {
        "hy" => model::path().parent().context("未找到模型目录")?.to_owned(),
        "ocr" => Host::paddle_dir(),
        "voice" => dirs::home_dir()
            .context("找不到用户目录")?
            .join(".local/share/manggo-replica/offline"),
        "config" => config(),
        "dictionary" => data().join("dictionaries"),
        _ => bail!("未知目录"),
    })
}
pub const GUIDES: [(&str, &str, &str); 5] = [
    (
        "ffmpeg",
        "FFmpeg · 录音与播放",
        "https://ffmpeg.org/download.html",
    ),
    (
        "whisper-cli",
        "Whisper · 离线语音识别",
        "https://github.com/ggml-org/whisper.cpp",
    ),
    (
        "tesseract",
        "Tesseract · 图片识别",
        "https://tesseract-ocr.github.io/tessdoc/Installation.html",
    ),
    ("gh", "GitHub CLI · 生词同步", "https://cli.github.com/"),
    (
        "rclone",
        "rclone · 网盘同步",
        "https://rclone.org/downloads/",
    ),
];
fn found(name: &str) -> bool {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    if name == "whisper-cli"
        && dirs::home_dir().is_some_and(|p| {
            p.join(".local/lib/manggo-replica/deps/usr/bin/whisper-cli")
                .is_file()
        })
    {
        return true;
    }
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .any(|p| p.join(&file).is_file())
}
pub fn tools() -> Value {
    let mut buttons = vec![];
    for (exe, label, _) in GUIDES {
        let ok = found(exe) && (exe != "ffmpeg" || found("ffplay"));
        buttons.push(json!({"key":format!("guide:{exe}"),"title":format!("{}  ·  {label}  ·  安装指南",if ok{"已找到"}else{"未找到"})}));
    }
    buttons.push(json!({"key":"folder:config","title":"打开配置目录"}));
    buttons.push(json!({"key":"open:external","title":"重新检测"}));
    json!({"panel":"external","buttons":buttons,"fields":[],"note":"仅在使用对应功能时需要。点击查看官方安装说明，安装后将工具加入 PATH 并重启韩梅梅。GitHub 使用 gh auth login，网盘使用 rclone config。Linux 截图需 Spectacle 或 gnome-screenshot。"})
}
