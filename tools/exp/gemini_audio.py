"""Ask a Gemini model about audio clips, through the same local endpoint the imagegen skill uses.

The credential is read from ~/.config/opencode/opencode.jsonc (provider "google-antigravity") at call time and is
never printed, logged or written. Error text is scrubbed of it before it is raised.
"""
import base64
import json
import os
import re
import time
import urllib.error
import urllib.request

DEFAULT_MODEL = "gemini-3.8-flash-high"


def _config():
    raw = open(os.path.expanduser("~/.config/opencode/opencode.jsonc"), encoding="utf8").read()
    raw = re.sub(r"^\s*//.*$", "", raw, flags=re.M)
    raw = re.sub(r",(\s*[}\]])", r"\1", raw)
    p = json.loads(raw)["provider"]["google-antigravity"]["options"]
    return p["baseURL"], dict(p.get("headers") or {}), p["apiKey"]


def _endpoint(base):
    base = base.rstrip("/")
    if base.endswith("/chat/completions"):
        return base
    if re.search(r"/(v1|openai)$", base):
        return base + "/chat/completions"
    return base + "/v1/chat/completions"


def _scrub(text, secrets):
    for s in secrets:
        if s:
            text = text.replace(s, "[redacted]")
    return text[:500]


def ask(prompt, wav_paths, model=DEFAULT_MODEL, temperature=1.0, timeout=180, retries=3):
    """Send text then each WAV (in order, each preceded by a label line) and return the reply text."""
    base, headers, key = _config()
    content = [{"type": "text", "text": prompt}]
    for label, path in wav_paths:
        content.append({"type": "text", "text": label})
        data = base64.b64encode(open(path, "rb").read()).decode()
        content.append({"type": "input_audio", "input_audio": {"data": data, "format": "wav"}})
    body = json.dumps({"model": model, "messages": [{"role": "user", "content": content}],
                       "temperature": temperature}).encode()
    h = {**headers, "Authorization": f"Bearer {key}", "Content-Type": "application/json"}
    secrets = [key, *headers.values()]
    last = None
    for attempt in range(retries):
        req = urllib.request.Request(_endpoint(base), data=body, headers=h, method="POST")
        try:
            with urllib.request.urlopen(req, timeout=timeout) as r:
                out = json.loads(r.read())
            msg = out["choices"][0]["message"]["content"]
            if isinstance(msg, list):
                msg = "".join(part.get("text", "") for part in msg if isinstance(part, dict))
            return msg or ""
        except urllib.error.HTTPError as e:
            last = RuntimeError(f"HTTP {e.code}: {_scrub(e.read().decode(errors='replace'), secrets)}")
        except Exception as e:  # network, timeout, bad JSON
            last = RuntimeError(_scrub(f"{type(e).__name__}: {e}", secrets))
        time.sleep(2 + 4 * attempt)
    raise last
