"""Non-destructive screenshot effects and output encoding for GPUI."""

from PIL import Image, ImageDraw, ImageChops, ImageFilter
from pathlib import Path
from datetime import datetime
from backup_tools import atomic_file
import translate


def export(source, dest=None, *, clipboard=False):
    cfg = translate.prefs()
    settings = cfg.get("imageExport", {})
    effects = cfg.get("screenshotEffects", {})
    fmt = settings.get("format", "png")
    if fmt not in ("png", "jpg", "jpeg", "webp"):
        fmt = "png"
    if dest is None:
        folder = Path(
            settings.get("directory") or Path.home() / "Pictures"
        ).expanduser()
        dest = folder / datetime.now().strftime("Hanmeimei-%Y%m%d-%H%M%S-%f." + fmt)
    dest = Path(dest)
    if not dest.suffix:
        dest = dest.with_suffix("." + fmt)
    if dest.resolve() == source.resolve():
        raise ValueError("请选择另一个文件名")
    fmt = dest.suffix[1:].lower()
    if fmt not in ("png", "jpg", "jpeg", "webp"):
        raise ValueError("请选择 PNG、JPEG 或 WebP")
    with Image.open(source) as src:
        im = src.convert("RGBA")
    if effects.get("roundedCorners"):
        radius = min(128, max(0, int(effects.get("cornerRadius", 12))))
        mask = Image.new("L", im.size)
        ImageDraw.Draw(mask).rounded_rectangle(
            (0, 0, im.width - 1, im.height - 1), radius, fill=255
        )
        im.putalpha(ImageChops.multiply(im.getchannel("A"), mask))
    if effects.get("shadow"):
        pad = min(128, max(1, int(effects.get("shadowSize", 16))))
        background = Image.new("RGBA", (im.width + 4 * pad, im.height + 4 * pad))
        mask = Image.new("L", background.size)
        mask.paste(
            im.getchannel("A").point(lambda p: p // 2), (2 * pad, 2 * pad + pad // 3)
        )
        background.putalpha(mask.filter(ImageFilter.GaussianBlur(pad / 2)))
        background.alpha_composite(im, (2 * pad, 2 * pad))
        im = background
    if fmt in ("jpg", "jpeg"):
        rgb = Image.new("RGB", im.size, "white")
        rgb.paste(im, mask=im.getchannel("A"))
        im = rgb
        fmt = "jpeg"
    with atomic_file(dest) as fp:
        im.save(fp, format=fmt.upper(), quality=94)
    event = dict(status="图片已保存 · " + str(dest))
    if clipboard:
        event.update(copy_path=str(dest), status="图片已复制")
    if settings.get("closeAfter"):
        event.update(navigate="")
    return event
