"""Screenshots a page with WebKitGTK (the same engine family as Tauri on Linux).
Usage: shot.py URL OUT.png WIDTH HEIGHT [JS] [DELAY_MS]"""
import sys
import gi

gi.require_version("Gtk", "3.0")
gi.require_version("WebKit2", "4.1")
from gi.repository import GLib, Gtk, WebKit2  # noqa: E402

url, out, w, h = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
js = sys.argv[5] if len(sys.argv) > 5 else ""
delay = int(sys.argv[6]) if len(sys.argv) > 6 else 900

win = Gtk.OffscreenWindow()
win.set_default_size(w, h)
view = WebKit2.WebView()
view.set_size_request(w, h)
win.add(view)
win.show_all()


def done(view_, res):
    surface = view_.get_snapshot_finish(res)
    surface.write_to_png(out)
    Gtk.main_quit()


def snap():
    view.get_snapshot(WebKit2.SnapshotRegion.VISIBLE, WebKit2.SnapshotOptions.NONE, None, done)
    return False


def after_js():
    GLib.timeout_add(500, snap)
    return False


def on_load(view_, event):
    if event == WebKit2.LoadEvent.FINISHED:
        def start():
            if js:
                view.run_javascript(js, None, None)
                GLib.timeout_add(10, after_js)
            else:
                snap()
            return False
        GLib.timeout_add(delay, start)


view.connect("load-changed", on_load)
view.load_uri(url)
GLib.timeout_add(20000, lambda: (print("timeout"), Gtk.main_quit()))
Gtk.main()
