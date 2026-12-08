"""Serves the project folder for design work. Python takes .js types from Windows, which may be wrong."""
import functools
import http.server
import pathlib

handler = http.server.SimpleHTTPRequestHandler
handler.extensions_map = {**handler.extensions_map, '.js': 'text/javascript', '.woff2': 'font/woff2'}
handler.end_headers = lambda self, old=handler.end_headers: (self.send_header('Cache-Control', 'no-store'), old(self))
http.server.ThreadingHTTPServer.request_queue_size = 64  # The page asks for many small files at once.
http.server.ThreadingHTTPServer(('127.0.0.1', 4179), functools.partial(handler, directory=pathlib.Path(__file__).parent.parent)).serve_forever()
