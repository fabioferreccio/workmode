#!/usr/bin/env python3
"""Serve app/janela com a política de conteúdo do programa, finge ser o Tauri e executa o roteiro.js dentro da página."""
import functools, http.server, json, os, sys, threading
from pathlib import Path

import gi
gi.require_version("Gtk", "3.0"); gi.require_version("WebKit2", "4.1")
from gi.repository import GLib, Gtk, WebKit2

HERE = Path(__file__).resolve().parent
APP = HERE.parents[1] / "app"
POLICY = json.loads((APP / "tauri.conf.json").read_text(encoding="utf-8"))["app"]["security"]["csp"]
PHOTOS = os.environ.get("FOTOS")
LIMIT_MS = 60_000


class Server(http.server.SimpleHTTPRequestHandler):
    def end_headers(self):
        self.send_header("Content-Security-Policy", POLICY)
        super().end_headers()
    def log_message(self, *_): pass


def main():
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Server, directory=APP / "janela"))
    threading.Thread(target=server.serve_forever, daemon=True).start()

    content, result = WebKit2.UserContentManager(), {"code": 1}
    # Antes de qualquer arquivo da página, como o Tauri faz
    fake = (HERE / "fingir.js").read_text(encoding="utf-8")
    content.add_script(WebKit2.UserScript.new(fake, WebKit2.UserContentInjectedFrames.TOP_FRAME, WebKit2.UserScriptInjectionTime.START, None, None))
    for name in ("resultado", "foto"):
        content.register_script_message_handler(name)
    Gtk.Settings.get_default().set_property("gtk-application-prefer-dark-theme", os.environ.get("TEMA") != "claro")
    view = WebKit2.WebView.new_with_user_content_manager(content)
    view.get_settings().set_enable_write_console_messages_to_stdout(True)
    window = Gtk.Window(); window.set_decorated(False); window.set_default_size(820, 640); window.add(view); window.show_all()

    def finished(_, message):
        report = json.loads(message.get_js_value().to_string())
        for name, problem in report:
            print(f"FALHOU: {name}: {problem}" if problem else f"ok: {name}")
        failed = sum(bool(problem) for _, problem in report)
        print(f"tela: {'OK' if not failed else str(failed) + ' falha(s)'} ({len(report)} conferências)")
        result["code"] = 0 if report and not failed else 1
        Gtk.main_quit()

    def photo(_, message):
        name = message.get_js_value().to_string()
        def save(view, task):
            view.get_snapshot_finish(task).write_to_png(f"{PHOTOS}/{name}.png")
            view.evaluate_javascript("fotoPronta()", -1, None, None, None, None)
        view.get_snapshot(WebKit2.SnapshotRegion.VISIBLE, WebKit2.SnapshotOptions.NONE, None, save)

    def loaded(view, event):
        if event == WebKit2.LoadEvent.FINISHED:
            scenes = (HERE / "cenas.json").read_text(encoding="utf-8")
            script = (HERE / "roteiro.js").read_text(encoding="utf-8")
            view.evaluate_javascript(f"const cenas = {scenes}; const fotos = {json.dumps(bool(PHOTOS))};\n{script}", -1, None, None, None, None)

    content.connect("script-message-received::resultado", finished)
    content.connect("script-message-received::foto", photo)
    view.connect("load-changed", loaded)
    GLib.timeout_add(LIMIT_MS, lambda: (print("FALHOU: o roteiro não terminou"), Gtk.main_quit()))
    view.load_uri(f"http://127.0.0.1:{server.server_port}/index.html")
    Gtk.main()
    return result["code"]


if __name__ == "__main__":
    sys.exit(main())
