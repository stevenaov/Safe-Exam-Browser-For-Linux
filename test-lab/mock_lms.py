#!/usr/bin/env python3
"""
Servidor LMS de pruebas local para validar SEB-Linux de forma segura.
Simula una página de examen con enlaces permitidos y bloqueados,
y muestra el User-Agent y las cabeceras recibidas por el navegador.
"""

from http.server import BaseHTTPRequestHandler, HTTPServer
import html
import sys


PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8765


class MockLmsHandler(BaseHTTPRequestHandler):
    def do_GET(self):
        ua = html.escape(self.headers.get("User-Agent", "(desconocido)"))
        path = self.path.split("?")[0]

        if path == "/exam":
            body = f"""<!doctype html>
<html lang="es">
<head>
  <meta charset="utf-8" />
  <title>Examen de Prueba — SEB-Linux Lab</title>
  <style>
    body {{ font-family: system-ui, -apple-system, sans-serif; background: #0f172a; color: #e2e8f0; margin: 0; padding: 32px; }}
    .card {{ max-width: 780px; margin: 0 auto; background: #1e293b; border: 1px solid #334155; border-radius: 12px; padding: 28px; }}
    h1 {{ margin-top: 0; color: #38bdf8; font-size: 1.5rem; }}
    .meta {{ background: #0f172a; padding: 12px 16px; border-radius: 8px; font-family: monospace; font-size: 0.9rem; margin: 16px 0; }}
    .q {{ margin: 20px 0; padding: 16px; background: #0f172a; border-radius: 8px; }}
    label {{ display: block; margin: 8px 0; cursor: pointer; }}
    a.btn {{ display: inline-block; margin-right: 10px; margin-top: 8px; padding: 10px 14px; border-radius: 8px; text-decoration: none; font-weight: 600; }}
    .ok {{ background: #0ea5e9; color: #082f49; }}
    .warn {{ background: #f59e0b; color: #451a03; }}
  </style>
</head>
<body>
  <div class="card">
    <h1>Examen de Demostración (Laboratorio Local)</h1>
    <p>Esta página sirve para probar el modo kiosco, los bloqueos de atajos y el filtro de URLs de <strong>SEB-Linux</strong>.</p>
    <div class="meta">User-Agent detectado: {ua}</div>

    <div class="q">
      <strong>Pregunta 1:</strong> ¿Qué compositor Wayland utiliza SEB-Linux para aislar la sesión de examen?
      <label><input type="radio" name="q1" /> cage (wlroots)</label>
      <label><input type="radio" name="q1" /> Xorg sin gestor de ventanas</label>
      <label><input type="radio" name="q1" /> Ninguno</label>
    </div>

    <div class="q">
      <strong>Pruebas de seguridad (intenta cada una):</strong>
      <ul>
        <li>Haz clic derecho: debería estar bloqueado.</li>
        <li>Pulsa <code>F12</code> o <code>Ctrl+Shift+I</code>: DevTools bloqueado.</li>
        <li>Intenta abrir un sitio externo: debería bloquearse por el filtro de URL.</li>
      </ul>
      <a class="btn ok" href="/">Volver al inicio del laboratorio</a>
      <a class="btn ok" href="/exam" target="_blank">Abrir ventana secundaria (multi-ventana)</a>
      <a class="btn warn" href="https://example.com">Probar URL externa (debe bloquearse)</a>
    </div>
  </div>
</body>
</html>"""
        else:
            body = f"""<!doctype html>
<html lang="es">
<head>
  <meta charset="utf-8" />
  <title>SEB-Linux — Laboratorio Local</title>
  <style>
    body {{ font-family: system-ui, -apple-system, sans-serif; background: #0f172a; color: #e2e8f0; margin: 0; padding: 40px; }}
    .card {{ max-width: 720px; margin: 0 auto; background: #1e293b; border: 1px solid #334155; border-radius: 12px; padding: 32px; }}
    h1 {{ margin-top: 0; color: #38bdf8; }}
    .badge {{ display: inline-block; background: #064e3b; color: #6ee7b7; padding: 4px 10px; border-radius: 999px; font-size: 0.85rem; margin-bottom: 16px; }}
    .meta {{ background: #0f172a; padding: 12px 16px; border-radius: 8px; font-family: monospace; font-size: 0.9rem; margin: 16px 0; }}
    a.btn {{ display: inline-block; padding: 12px 18px; border-radius: 8px; background: #38bdf8; color: #082f49; font-weight: 700; text-decoration: none; }}
  </style>
</head>
<body>
  <div class="card">
    <div class="badge">Servidor local activo en 127.0.0.1:{PORT}</div>
    <h1>SEB-Linux — Entorno de Pruebas</h1>
    <p>Conectado correctamente desde el navegador kiosco Linux.</p>
    <div class="meta">User-Agent: {ua}</div>
    <a class="btn" href="/exam">Iniciar Examen de Demostración</a>
  </div>
</body>
</html>"""

        encoded = body.encode("utf-8")
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(encoded)))
        self.end_headers()
        self.wfile.write(encoded)

    def log_message(self, format, *args):
        print(f"[mock-lms] {self.address_string()} - {format % args}", flush=True)


if __name__ == "__main__":
    server = HTTPServer(("127.0.0.1", PORT), MockLmsHandler)
    print(f"Servidor de pruebas SEB-Linux escuchando en http://127.0.0.1:{PORT}", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print("\nServidor detenido.")
