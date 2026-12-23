"""SOLO-01: the PowerShell line for a Windows PC, run for real against a small server on this computer (windows.yml).

Run: python tools/test_install_ps1.py. It needs Windows, PowerShell and rustc. A small program stands in for the runner and
the user's folders are temporary, so a runner that is installed here is not touched and no logon task is made.
"""

import hashlib
import http.server
import os
import pathlib
import subprocess
import tempfile
import threading

HERE = pathlib.Path(__file__).resolve().parent.parent
STAND_IN = r"""
use std::io::Write;
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(std::env::var("KK_LOG").unwrap()).unwrap();
    writeln!(f, "{}", args.join(" ")).unwrap();
    if std::env::var("KK_REFUSE").is_ok_and(|w| w == args[0]) { eprintln!("refused"); std::process::exit(1); }
}
"""
files: dict[str, bytes] = {}


class Site(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        body = files.get(self.path)
        self.send_response(200 if body is not None else 404)
        self.send_header(
            "Content-Type",
            (
                "application/octet-stream"
                if self.path.endswith(".exe")
                else "text/plain; charset=utf-8"
            ),
        )
        self.end_headers()
        self.wfile.write(body or b"Not found")

    def log_message(self, *a):
        pass


def main() -> None:
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        t = pathlib.Path(tmp)
        (t / "stand.rs").write_text(STAND_IN)
        subprocess.run(
            ["rustc", "-o", str(t / "stand.exe"), str(t / "stand.rs")], check=True
        )
        program = (t / "stand.exe").read_bytes()
        site = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Site)
        threading.Thread(target=site.serve_forever, daemon=True).start()
        here = f"http://127.0.0.1:{site.server_port}"
        files["/install.ps1"] = (
            (HERE / "server/assets/install.ps1")
            .read_text(encoding="utf-8")
            .replace("{{SERVER}}", here)
            .encode()
        )
        exe, sha = (
            "/download/kompanion-runner.exe",
            "/download/kompanion-runner.exe.sha256",
        )
        good = f"{hashlib.sha256(program).hexdigest()}  kompanion-runner.exe\n".encode()

        def line(
            tag: str, code: str = "DEMO-C0DE", **env: str
        ) -> tuple[int, str, list[str], pathlib.Path]:
            """What the app shows, typed in a new PowerShell with its normal rules for scripts."""
            home = t / tag
            home.mkdir(exist_ok=True)
            log = home / "log.txt"
            log.unlink(missing_ok=True)
            places = {
                "LOCALAPPDATA": str(home),
                "APPDATA": str(home),
                "KK_LOG": str(log),
                **env,
            }
            r = subprocess.run(
                [
                    "powershell",
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    f"& ([scriptblock]::Create((irm {here}/install.ps1))) {code}",
                ],
                env={**os.environ, **places},
                capture_output=True,
                text=True,
                timeout=120,
            )
            did = log.read_text().splitlines() if log.exists() else []
            return (
                r.returncode,
                " ".join((r.stdout + r.stderr).split()),
                did,
                home / "kompanion-runner",
            )

        files[exe], files[sha] = program, good
        code, said, did, folder = line("good")
        assert code == 0, said
        assert did == [f"pair {here} DEMO-C0DE", "install-service"], did
        assert (folder / "kompanion-runner.exe").read_bytes() == program
        assert "Done." in said, said
        print("ok: installs, pairs and starts")

        code, said, did, folder = line("good")
        assert code == 0 and did[-1] == "install-service", said
        assert (folder / "kompanion-runner.exe").read_bytes() == program
        print("ok: a second time replaces the program")

        code, said, did, folder = line("refused", KK_REFUSE="pair")
        assert code != 0 and did == [f"pair {here} DEMO-C0DE"], (code, did, said)
        assert "Pairing did not work" in said and "Done." not in said, said
        assert not list(folder.glob("*.exe")), "nothing stays behind"
        print("ok: a code that is refused installs nothing")

        files[sha] = f"{'0' * 64}  kompanion-runner.exe\n".encode()
        code, said, did, folder = line("damaged")
        assert code != 0 and did == [] and not list(folder.glob("*.exe")), (
            code,
            did,
            said,
        )
        assert "damaged" in said, said
        print("ok: a damaged download never runs")

        del files[exe], files[sha]
        code, said, did, folder = line("none")
        assert code != 0 and did == [] and "no program for Windows" in said, (
            code,
            did,
            said,
        )
        print("ok: a server without the Windows program says so")

        code, said, did, _ = line("nocode", code="")
        assert code != 0 and did == [] and "PAIRING-CODE" in said, (code, did, said)
        print("ok: without a code it says how")


if __name__ == "__main__":
    main()
