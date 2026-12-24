"""Place GPUI windows using logical compositor coordinates, including scaled outputs."""

import os, sys, json


def placement(mode, cfg):
    saved = cfg.get("translation_last_xy", [])
    if mode == "remember-last" and len(saved) == 2:
        point = "({x:" + str(int(saved[0])) + ",y:" + str(int(saved[1])) + "})"
    else:
        point = "workspace.cursorPos"
    if mode == "cursor":
        x, y = (
            "p.x+(" + str(int(cfg.get("selection_dx", 12))) + ")",
            "p.y+(" + str(int(cfg.get("selection_dy", 12))) + ")",
        )
    elif mode == "remember-last" and len(saved) == 2:
        x, y = "p.x", "p.y"
    else:
        x, y = "area.x+(area.width-g.width)/2", "area.y+(area.height-g.height)/2"
    program = (
        (
            """
        const p=POINT;
        const out=workspace.screens.find(s=>{const r=s.geometry;return p.x>=r.x && p.y>=r.y &&
            p.x<r.x+r.width && p.y<r.y+r.height;})||workspace.activeScreen;
        const area=workspace.clientArea(KWin.MaximizeArea,out,workspace.currentDesktop);
        const g=w.frameGeometry;
        const left=Math.round(Math.max(area.x,Math.min(X,area.x+area.width-g.width)));
        const top=Math.round(Math.max(area.y,Math.min(Y,area.y+area.height-g.height)));
        w.frameGeometry={x:left,y:top,width:g.width,height:g.height};
        return 'placed';
    """
        )
        .replace("POINT", point)
        .replace("Math.min(X,", "Math.min(" + x + ",")
        .replace("Math.min(Y,", "Math.min(" + y + ",")
    )

    return program


def request(process, mode, *, popup=False, remember=False):
    if (
        not process
        or sys.platform != "linux"
        or "KDE" not in os.getenv("XDG_CURRENT_DESKTOP", "")
        or not os.getenv("WAYLAND_DISPLAY")
    ):
        return
    from gi.repository import GLib
    from active_target import query_workspace
    from desktop_preferences import save
    import translate

    def apply(attempt):
        if process.poll() is not None:
            return False
        try:
            operation = (
                "const g=w.frameGeometry;return JSON.stringify([g.x,g.y]);"
                if remember
                else placement(mode, translate.prefs())
            )
            query = (
                "(()=>{const w=workspace.windowList().find(w=>Number(w.pid)==="
                + str(int(process.pid))
                + ("" if popup else ' && w.caption==="韩梅梅"')
                + ");if(!w)return 'absent';"
                + operation
                + "})()"
            )
            result = query_workspace(query)
            if result == "absent" and attempt < 6 and not remember:
                GLib.timeout_add(120, apply, attempt + 1)
            elif remember and result != "absent":
                xy = json.loads(result)
                if isinstance(xy, list) and len(xy) == 2:
                    save(translation_last_xy=[int(x) for x in xy])
        except (GLib.Error, ValueError, TypeError, KeyError, OSError):
            pass
        return False

    GLib.timeout_add(1 if remember else 100, apply, 0)
