use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let strokes = match path {
            "icons/window-minimize.svg" => "M3 12h18",
            "icons/window-maximize.svg" => "M4 4h16v16H4z",
            "icons/window-restore.svg" => "M4 8h12v12H4z M8 8V4h12v12h-4",
            "icons/window-close.svg" | "close" => "M5 5l14 14 M19 5L5 19",
            "download" => "M12 3v12 M7 10l5 5 5-5 M4 15v5h16v-5",
            "folder" => {
                "M2 7V5a1 1 0 0 1 1-1h6l2 3h10a1 1 0 0 1 1 1v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2z M2 10h20"
            }
            "check" => "M4 12l5 5L20 6",
            "next" => "M9 5l7 7-7 7",
            "search" => "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0 M15 15l6 6",
            "model" => {
                "M5 5h14v14H5z M9 9h6v6H9z M9 2v3 M15 2v3 M9 19v3 M15 19v3 M2 9h3 M2 15h3 M19 9h3 M19 15h3"
            }
            "cursor" => "M6 3h4l2 2 2-2h4 M12 5v14 M6 21h4l2-2 2 2h4",
            "keys" => "M2 5h20v14H2z M6 9h1m4 0h1m4 0h1 M7 15h10",
            "network" => "M10 3h4v4h-4z M3 17h5v4H3z M16 17h5v4h-5z M12 7v5H5v5 M12 12h7v5",
            "sync" => "M4 10a8 8 0 0 1 15-2l2 2V4 M21 10h-6 M20 14a8 8 0 0 1-15 2l-2-2v6 M3 14h6",
            "info" => "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0 M12 11v6 M12 7v1",
            "paste" => "M8 5H5v16h14V5h-3 M8 3h8v4H8z",
            "menu" => "M4 12h1m6 0h1m6 0h1",
            "history" => "M3 12a9 9 0 1 0 3-7L3 8 M3 3v5h5 M12 7v5l4 2",
            "back" => "M15 5L8 12l7 7",
            "book" => "M2 5q5-3 10 0 5-3 10 0v15q-5-3-10 0-5-3-10 0z M12 5v15",
            "gear" => {
                "M9 3h6l1 3 3 1 2 4-2 2 1 4-4 2-1 3H9l-1-3-4-2 1-4-2-2 2-4 3-1z M15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0"
            }
            "pin" => "M8 3h8l-1 7 4 4H5l4-4z M12 14v8",
            "edit" => "M3 21l1-5L17 3l4 4-13 13z M14 6l4 4",
            "collapse" => "M5 4v16 M17 6l-6 6 6 6",
            "list" => "M8 6h13 M8 12h13 M8 18h13 M3 6h1 M3 12h1 M3 18h1",
            "open" => "M12 4H4v16h16v-8 M14 3h7v7 M21 3l-10 10",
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
