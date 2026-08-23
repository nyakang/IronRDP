from pathlib import Path
root = Path(__file__).resolve().parent
src = (root / "src/native_tls.rs").read_text(encoding="utf8")
assert "danger_accept_invalid_certs(true)" in src and "danger_accept_invalid_hostnames(true)" in src
assert ".use_sni(false)" in src
