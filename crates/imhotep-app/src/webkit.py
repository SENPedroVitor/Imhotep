"""WebKitGTK X11 child. Only the owning editor supplies commands via stdin."""
import json
import os
import sys
from urllib.parse import urlsplit

import gi
gi.require_version("Gtk", "3.0")
gi.require_version("GdkX11", "3.0")
gi.require_version("WebKit2", "4.1")
from gi.repository import Gtk, Gdk, GdkX11, GLib, WebKit2

def permitted(uri):
    try:
        url = urlsplit(uri)
        return url.scheme in ("http", "https") and bool(url.hostname) and url.username is None
    except ValueError:
        return False

def decide(view, decision, kind):
    if kind == WebKit2.PolicyDecisionType.NEW_WINDOW_ACTION:
        decision.ignore()
        return True
    if kind == WebKit2.PolicyDecisionType.NAVIGATION_ACTION:
        uri = decision.get_navigation_action().get_request().get_uri()
        if uri != "about:blank" and not permitted(uri):
            decision.ignore()
            return True
    return False

def deny(view, request):
    request.deny()
    return True

def address_changed(view, _):
    uri = view.get_uri()
    if uri and len(uri) <= 4096 and permitted(uri):
        print(json.dumps(uri), flush=True)

def create(parent):
    window = Gtk.Window(type=Gtk.WindowType.POPUP)
    window.set_title("Imhotep WebKit")
    context = WebKit2.WebContext.new_ephemeral()
    context.connect("download-started", lambda _, download: download.cancel())
    view = WebKit2.WebView.new_with_context(context)
    view.connect("decide-policy", decide)
    view.connect("notify::uri", address_changed)
    view.connect("permission-request", deny)
    view.connect("run-file-chooser", lambda _, dialog: (dialog.cancel(), True)[1])
    view.connect("web-process-terminated", lambda *_: Gtk.main_quit())
    window.add(view)
    window.realize()
    outer = GdkX11.X11Window.foreign_new_for_display(Gdk.Display.get_default(), parent)
    if not outer:
        raise RuntimeError("Janela do editor ausente")
    window.get_window().reparent(outer, 0, 0)
    window.connect("destroy", lambda *_: Gtk.main_quit())
    return window, view, outer

def handle(line):
    msg = json.loads(line)
    x,y,w,h = msg["rect"]
    window.resize(w,h)
    window.get_window().move_resize(x,y,w,h)
    if not window.get_visible():
        window.show_all()
        window.get_window().move_resize(x,y,w,h)
    action = msg["action"]
    if action == "go" and permitted(msg["url"]):
        view.load_uri(msg["url"])
    elif action == "back":
        view.go_back()
    elif action == "next":
        view.go_forward()
    elif action == "reload":
        view.reload()

def poll(*_):
    global pending
    data = os.read(0,65536)
    if not data:
        Gtk.main_quit()
        return False
    pending += data
    while b"\n" in pending:
        line, pending = pending.split(b"\n",1)
        handle(line)
    return True

pending = b""
window,view,outer = create(int(sys.argv[1]))
GLib.io_add_watch(0,GLib.IO_IN | GLib.IO_HUP,poll)
Gtk.main()
