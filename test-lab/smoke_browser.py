#!/usr/bin/env python3
"""Prueba el binario Linux contra dos orígenes HTTP locales. Requiere GTK en una sesión gráfica."""

import argparse
import hashlib
import json
import os
import plistlib
import signal
import ssl
import subprocess
import tempfile
import threading
import time
from contextlib import ExitStack, contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlsplit


def serve(stack, respond, tls=None):
    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            respond(self)

        def log_message(self, *_):
            pass

    server = stack.enter_context(ThreadingHTTPServer(("127.0.0.1", 0), Handler))
    if tls:
        server.socket = tls.wrap_socket(server.socket, server_side=True)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    stack.callback(server.shutdown)
    return f"{'https' if tls else 'http'}://127.0.0.1:{server.server_port}"


def reply(request, body=b"", *, status=200, content_type="text/plain", location=None, filename=None, cookie=None):
    request.send_response(status)
    request.send_header("Content-Type", content_type)
    request.send_header("Content-Length", str(len(body)))
    if location:
        request.send_header("Location", location)
    if filename:
        request.send_header("Content-Disposition", f'attachment; filename="{filename}"')
    if cookie:
        request.send_header("Set-Cookie", cookie)
    request.end_headers()
    request.wfile.write(body)


@contextmanager
def open_browser(browser, target, env):
    with tempfile.TemporaryFile(mode="w+") as log, subprocess.Popen(
        [browser, "--dev-mode", target],
        env=env, stdout=log, stderr=log, start_new_session=True,
    ) as client:
        try:
            yield log
        finally:
            try:
                os.killpg(client.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
            try:
                client.wait(timeout=5)
            except subprocess.TimeoutExpired:
                os.killpg(client.pid, signal.SIGKILL)


def run_smoke(browser):
    requests = {}
    reported = threading.Event()
    header_name = "X-SafeExamBrowser-ConfigKeyHash"

    def other(request):
        requests["/other-origin"] = request.headers.get(header_name)
        reply(request, b"GIF89a", content_type="image/gif")

    def exam(request):
        target = urlsplit(request.path)
        requests[target.path] = request.headers.get(header_name)
        match target.path:
            case "/link":
                reply(request, status=302, location="/settings")
            case "/settings":
                reply(request, plistlib.dumps(config), content_type="application/seb")
            case "/invalid":
                reply(request, b"datos invalidos")
            case "/login":
                reply(request, b"<p>Iniciar sesion</p>", content_type="text/html; charset=utf-8")
            case "/exam":
                reply(request, page.encode(), content_type="text/html; charset=utf-8")
            case "/redirect-resource":
                reply(request, status=302, location="/blocked")
            case "/cross-origin":
                reply(request, status=302, location=f"{other_origin}/image.gif")
            case "/file":
                reply(request, b"SEB-Linux test download", content_type="application/octet-stream",
                      filename="answers test.txt")
            case "/report":
                keys = parse_qs(target.query)
                requests["js"] = keys.get("key", [""])[0]
                requests["jsUpdated"] = keys.get("updated", [""])[0]
                reply(request)
                reported.set()
            case _:
                reply(request)

    with ExitStack() as stack:
        origin = serve(stack, exam)
        other_origin = serve(stack, other)
        env = os.environ.copy()
        env["HOME"] = stack.enter_context(tempfile.TemporaryDirectory(prefix="seb-lab-"))
        downloads = Path(env["HOME"]) / "downloads with spaces"
        config = {
            "startURL": f"{origin}/exam#fragment",
            "allowVirtualMachine": True,
            "clipboardPolicy": 0,
            "allowDownloads": True,
            "downloadDirectoryWin": str(downloads),
            "sendBrowserExamKey": True,
            "URLFilterEnable": True,
            "URLFilterEnableContentFilter": True,
            "URLFilterRules": [{"active": True, "action": 0, "expression": f"{origin}/blocked"}],
        }
        page = """<!doctype html><meta charset=utf-8><title>SEB local</title>
<script>
const configKey = window.SafeExamBrowser?.security?.configKey ?? 'missing';
addEventListener('load', async () => {
    await Promise.allSettled(['/ok', '/blocked', '/redirect-resource'].map(url => fetch(url)));
    history.replaceState(null, '', '/updated?question=2#focus');
    const security = window.SafeExamBrowser?.security;
    const updated = security ? await new Promise(resolve => security.updateKeys(() => resolve(security.configKey))) : 'missing';
    await fetch('/report?' + new URLSearchParams({ key: configKey, updated }));
    window.location.assign('/file');
});
</script>
<img src="/cross-origin">
"""
        link = "seb" + origin.removeprefix("http")
        for path, expected in [("/invalid", "error"), ("/login", "HTML")]:
            invalid = subprocess.run(
                [browser, "--dev-mode", "--check-security", link + path],
                env=env, text=True, capture_output=True, timeout=20,
            )
            assert invalid.returncode != 0 and expected.lower() in invalid.stderr.lower(), invalid.stderr

        with open_browser(browser, link + "/link", env) as log:
            if not reported.wait(timeout=20):
                log.seek(0)
                raise AssertionError(f"El examen no envió el resultado: {requests}\n{log.read()}")
            # Independent reference for this small fixture (ASCII keys, no escaping needed).
            ordered = {
                key: config[key] for key in sorted(config, key=str.lower)
            }
            ordered["URLFilterRules"] = [dict(sorted(config["URLFilterRules"][0].items()))]
            key = hashlib.sha256(json.dumps(ordered, separators=(",", ":")).encode()).hexdigest()

            def expected_hash(path):
                return hashlib.sha256(f"{origin}{path}{key}".encode()).hexdigest()

            assert requests["/exam"] == expected_hash("/exam"), requests
            assert requests["js"] == requests["/exam"], requests
            assert requests["jsUpdated"] == expected_hash("/updated?question=2"), requests
            assert requests["/ok"] == expected_hash("/ok"), requests
            assert requests["/redirect-resource"] == expected_hash("/redirect-resource"), requests
            assert "/blocked" not in requests, requests
            assert requests["/other-origin"] is None, requests
            assert requests["/settings"] is None, requests

            file = downloads / "answers test.txt"
            expected = b"SEB-Linux test download"
            deadline = time.monotonic() + 12
            while time.monotonic() < deadline:
                if file.is_file() and file.read_bytes() == expected:
                    break
                time.sleep(0.05)
            else:
                log.seek(0)
                found = list(downloads.iterdir()) if downloads.is_dir() else []
                raise AssertionError(f"Descarga inválida; archivos encontrados: {found}\n{log.read()}")
    print("OK: descarga .seb, Config Key HTTP y JavaScript, redirecciones, filtro de subrecursos y descarga en WebKit")


def check_reset(browser):
    cookies = []
    reset_report = []
    finished = threading.Event()

    def exam(request):
        target = urlsplit(request.path)
        if target.path == "/start":
            cookies.append(request.headers.get("Cookie"))
            if len(cookies) == 1:
                body = b"<script>localStorage.setItem('seb-test', 'present'); location.assign('/before');</script>"
                reply(request, body, content_type="text/html", cookie="seb-session=present; Path=/")
            else:
                body = b"<script>fetch('/report?' + new URLSearchParams({ storage: localStorage.getItem('seb-test') }));</script>"
                reply(request, body, content_type="text/html")
        elif target.path == "/before":
            cookies.append(request.headers.get("Cookie"))
            reply(request, b"<script>location.assign('/quit/');</script>", content_type="text/html")
        elif target.path == "/report":
            reset_report.append(parse_qs(target.query).get("storage"))
            reply(request)
            finished.set()
        elif target.path == "/quit/":
            reset_report.append("La URL de salida no debió llegar al servidor")
            reply(request)
            finished.set()
        else:
            reply(request, status=404)

    with ExitStack() as stack:
        origin = serve(stack, exam)
        home = stack.enter_context(tempfile.TemporaryDirectory(prefix="seb-reset-"))
        config = Path(home) / "reset.seb"
        config.write_bytes(plistlib.dumps({
            "startURL": origin + "/start",
            "quitURL": origin + "/quit",
            "quitURLRestart": True,
            "examSessionClearCookiesOnStart": True,
            "examSessionClearCookiesOnEnd": True,
            "clipboardPolicy": 0,
        }))
        with open_browser(browser, config, dict(os.environ, HOME=home)) as log:
            if not finished.wait(timeout=20):
                log.seek(0)
                raise AssertionError(f"No terminó el reinicio: {cookies}\n{log.read()}")
            assert cookies == [None, "seb-session=present", None], cookies
            assert reset_report == [["null"]], reset_report
    print("OK: quitURLRestart limpia cookies y almacenamiento antes de recargar el examen")


def check_https_download(browser):
    with ExitStack() as stack:
        temp = Path(stack.enter_context(tempfile.TemporaryDirectory(prefix="seb-tls-")))
        cert, key = temp / "cert.pem", temp / "key.pem"
        subprocess.run([
            "openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
            "-subj", "/CN=127.0.0.1", "-addext", "subjectAltName=IP:127.0.0.1",
            "-keyout", key, "-out", cert,
        ], check=True, capture_output=True, timeout=15)
        tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        tls.load_cert_chain(cert, key)

        def configuration(request):
            if request.path == "/downgrade":
                reply(request, status=302, location="http://127.0.0.1/settings")
            else:
                reply(request, plistlib.dumps({"startURL": origin + "/exam"}), content_type="application/seb")

        origin = serve(stack, configuration, tls)
        link = "sebs" + origin.removeprefix("https")
        env = os.environ.copy()
        env["HOME"] = str(temp)
        command = [browser, "--dev-mode", "--check-security"]
        without_ca = subprocess.run(command + [link + "/settings"], env=env,
                                    text=True, capture_output=True, timeout=20)
        assert without_ca.returncode != 0, without_ca.stdout

        env["SSL_CERT_FILE"] = str(cert)
        trusted = subprocess.run(command + [link + "/settings"], env=env,
                                 text=True, capture_output=True, timeout=20)
        assert trusted.returncode == 0, trusted.stderr
        downgrade = subprocess.run(command + [link + "/downgrade"], env=env,
                                   text=True, capture_output=True, timeout=20)
        assert downgrade.returncode != 0 and "HTTPS a HTTP" in downgrade.stderr, downgrade.stderr
    print("OK: sebs:// valida el certificado TLS y rechaza redirecciones a HTTP")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("browser", type=Path, help="ruta al binario seb-browser del workspace")
    parser.add_argument("--https", action="store_true", help="prueba sebs:// con un certificado local de OpenSSL")
    args = parser.parse_args()
    run_smoke(args.browser.resolve())
    check_reset(args.browser.resolve())
    if args.https:
        check_https_download(args.browser.resolve())
