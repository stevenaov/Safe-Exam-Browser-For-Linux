#!/usr/bin/env python3
"""
Servidor LMS de pruebas local para validar SEB-Linux de forma segura.
Simula una página de examen con enlaces permitidos y bloqueados,
y muestra el User-Agent y las cabeceras recibidas por el navegador.
"""

from http.server import BaseHTTPRequestHandler, HTTPServer
import hashlib
import html
import plistlib
import sys


PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8765
ORIGIN = f"http://127.0.0.1:{PORT}"


def demo_config():
    return plistlib.dumps({
        "startURL": f"{ORIGIN}/exam",
        "sendBrowserExamKey": True,
        "URLFilterEnable": True,
        "URLFilterEnableContentFilter": True,
        "URLFilterRules": [
            {"active": True, "action": 1, "expression": f"{ORIGIN}/*"},
            {"active": True, "action": 0, "expression": f"{ORIGIN}/blocked-resource"},
        ],
        "allowVirtualMachine": True,
        "clipboardPolicy": 0,
        "allowQuit": True,
        "hashedQuitPassword": hashlib.sha256(b"salir123").hexdigest(),
        "quitURL": f"{ORIGIN}/restart-exam",
        "quitURLRestart": True,
        "showSideMenu": True,
        "showTaskBar": True,
        "showReloadButton": True,
        "allowReload": True,
        "enableBrowserWindowToolbar": True,
        "allowNavigation": True,
        "allowDownloads": True,
        "allowApplicationLog": True,
        "enableRightMouse": False,
        "allowDeveloperConsole": False,
    })


class MockLmsHandler(BaseHTTPRequestHandler):
    def do_GET(self):
        ua = html.escape(self.headers.get("User-Agent", "(desconocido)"))
        path = self.path.split("?")[0]

        if path == "/session":
            self.send_response(302)
            self.send_header("Location", "/demo.seb")
            self.end_headers()
            return
        if path == "/demo.seb":
            self.respond(demo_config(), "application/seb")
            return
        if path in {"/allowed-resource", "/blocked-resource"}:
            self.respond(b"Recurso del laboratorio", "text/plain; charset=utf-8")
            return

        if path == "/exam":
            header = html.escape(self.headers.get("X-SafeExamBrowser-ConfigKeyHash", "sin cabecera"))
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
    <div class="meta">
      <div>Config Key por HTTP: <code id="http-key">{header}</code></div>
      <div id="api-status">Comprobando Config Key por JavaScript…</div>
      <div id="filter-status">Comprobando filtro de subrecursos…</div>
    </div>

    <div class="q">
      <strong>Pregunta 1:</strong> ¿Qué compositor prefiere SEB-Linux para abrir el examen junto con otras aplicaciones?
      <label><input type="radio" name="q1" /> labwc</label>
      <label><input type="radio" name="q1" /> Cage</label>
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
      <a class="btn ok" href="/restart-exam">Reiniciar examen de prueba</a>
      <a class="btn warn" href="https://example.com">Probar URL externa (debe bloquearse)</a>
    </div>
  </div>
  <script>
    const httpKey = document.querySelector('#http-key').textContent;
    const jsKey = window.SafeExamBrowser?.security?.configKey;
    document.querySelector('#api-status').textContent = jsKey && jsKey === httpKey
      ? 'La API JavaScript y la cabecera HTTP devolvieron el mismo hash.'
      : 'La página no recibió un hash coincidente de la API JavaScript.';
    Promise.allSettled([fetch('/allowed-resource'), fetch('/blocked-resource')]).then(([allowed, blocked]) => {{
      const filtered = allowed.status === 'fulfilled' && allowed.value.ok && blocked.status === 'rejected';
      document.querySelector('#filter-status').textContent = filtered
        ? 'Filtro de subrecursos activo: el recurso permitido cargó y el bloqueado se canceló.'
        : 'El filtro de subrecursos no está activo con la configuración actual.';
    }});
  </script>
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
    <a class="btn" href="seb://127.0.0.1:{PORT}/session">Abrir configuración en SEB-Linux</a>
  </div>
</body>
</html>"""

        self.respond(body.encode("utf-8"), "text/html; charset=utf-8")

    def respond(self, encoded, content_type):
        self.send_response(200)
        self.send_header("Content-Type", content_type)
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
