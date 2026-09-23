from pathlib import Path
root = Path(__file__).resolve().parent
src = (root / "crates/ironrdp-tls/src/native_tls.rs").read_text(encoding="utf8")
assert "danger_accept_invalid_certs(true)" in src and "danger_accept_invalid_hostnames(true)" in src
client = (root / "crates/ironrdp-client/src/rdp.rs").read_text(encoding="utf8")
assert "verify_server_certificate" in client and "server_certificate_verifier" in client
