use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let strokes = match path {
            "mic" => {
                "M9 5a3 3 0 0 1 6 0v7a3 3 0 0 1-6 0z M5 10v2a7 7 0 0 0 14 0v-2 M12 19v3 M9 22h6"
            }
            "stop" => "M5 5h14v14H5z M8 8h8v8H8z M11 11h2v2h-2z",
            "speak" => "M3 9h4l5-4v14l-5-4H3z M16 8q4 4 0 8 M19 5q6 7 0 14",
            "copy" => "M9 9h12v12H9z M5 15H3V3h12v2",
            "clear" => "M4 6h16 M9 6V3h6v3 M6 6l1 15h10l1-15 M10 10v7 M14 10v7",
            "join" => "M3 5h18 M3 11h14a4 4 0 0 1 0 8h-6l3-3 M11 19l3 3 M3 19h4",
            "save" => "M6 3h12v18l-6-5-6 5z",
            "sendword" => "M3 10L21 3l-7 18-3-8z M11 13L21 3",
            "text" => "M4 5V3h16v2 M12 3v18 M8 21h8",
            "shot" => "M3 9V4h5 M16 4h5v5 M21 15v5h-5 M8 20H3v-5 M8 12h8",
            "image" => "M3 4h18v16H3z M3 17l6-6 5 5 3-3 4 4 M16 8h1v1h-1z",
            _ => return Ok(None),
        };
        Ok(Some(Cow::Owned(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><path d="{strokes}" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>"#).into_bytes())))
    }

    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(vec![])
    }
}
