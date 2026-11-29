#!/usr/bin/env python3
"""Make listen-first/index.html: one page with everything a person should hear first.

Everything in SuperJam was built with the sound off, so a person's ears are the test that is still missing.
This gathers the songs and the listening tests made overnight into one page with players, answers that stay
hidden until asked for, and a button that copies the answers as text.

    python3 tools/listen_first.py          # writes listen-first/ (audio is converted to small .m4a files)
    open listen-first/index.html

Needs ffmpeg. Reads from ~/Library/Application Support/superjam (or $SJ_DATA). Changes nothing there.
"""
import html
import json
import os
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
DATA = Path(os.environ.get("SJ_DATA") or Path.home() / "Library/Application Support/superjam")
OUT = REPO / "listen-first"
AUDIO = OUT / "audio"


def convert(src: Path, name: str) -> str | None:
    """Convert one file to audio/<name>.m4a and return its path relative to the page."""
    if not src.is_file():
        print(f"  missing: {src}", file=sys.stderr)
        return None
    dst = AUDIO / f"{name}.m4a"
    if not dst.is_file() or dst.stat().st_mtime < src.stat().st_mtime:
        r = subprocess.run(
            ["ffmpeg", "-v", "error", "-y", "-i", str(src), "-vn", "-c:a", "aac", "-b:a", "192k", str(dst)],
            capture_output=True, text=True)
        if r.returncode != 0:
            print(f"  could not convert {src}: {r.stderr.strip()}", file=sys.stderr)
            return None
    return f"audio/{dst.name}"


def player(label: str, src: str | None, note: str = "") -> str:
    if not src:
        return f'<div class="clip"><span class="lab">{html.escape(label)}</span><span class="gone">file not found</span></div>'
    n = f'<span class="note">{html.escape(note)}</span>' if note else ""
    return (f'<div class="clip"><span class="lab">{html.escape(label)}</span>'
            f'<audio controls preload="none" src="{html.escape(src)}"></audio>{n}</div>')


def choice(key: str, options: list[tuple[str, str]]) -> str:
    out = [f'<span class="pick" data-key="{html.escape(key)}">']
    for value, text in options:
        out.append(f'<label><input type="radio" name="{html.escape(key)}" value="{html.escape(value)}">'
                   f'<span>{html.escape(text)}</span></label>')
    out.append("</span>")
    return "".join(out)


def note_box(key: str, hint: str) -> str:
    return f'<textarea data-key="{html.escape(key)}" rows="2" placeholder="{html.escape(hint)}"></textarea>'


def songs() -> str:
    s = DATA / "songs"
    rate = [("1", "1"), ("2", "2"), ("3", "3"), ("4", "4"), ("5", "5")]
    parts = ['<section id="songs"><h2>1. Four songs</h2>',
             '<p>Each was written by an agent that could not hear, using only the tools SuperJam gives an agent: '
             'real-drummer grooves on the sampled kit, a sampled bass, built-in guitar, keys and lead, and sound '
             'blocks it wrote itself. The first one is built around your own two riffs.</p>']

    def song(key, title, how, files, ask="How good is it? (1 a toy, 3 a decent demo, 5 I would show it to someone)"):
        parts.append(f'<div class="card"><h3>{html.escape(title)}</h3><p class="how">{html.escape(how)}</p>')
        for label, src, name, note in files:
            parts.append(player(label, convert(src, name), note))
        parts.append(f'<div class="q">{html.escape(ask)} {choice(key + ".rating", rate)}</div>')
        parts.append(note_box(key + ".note", "What sounds wrong, in your own words?"))
        parts.append("</div>")

    song("song.fromjam", "Two Bars of Sunday",
         "Built around riff-1 and riff-2 from your rocky-groove project (116 bpm, C major). The agent read your "
         "chords, added a drummer and a bass player, wrote a bridge, and made seven sound blocks.",
         [("The finished song", s / "fromjam/out2/song.wav", "fromjam-song", "2:27"),
          ("Only your playing", s / "fromjam/out/only-my-playing.wav", "fromjam-only-you",
           "where the agent put your takes"),
          ("The band without sound blocks", s / "fromjam/out/band-without-blocks.wav", "fromjam-no-blocks",
           "older render: the bass is thinner here")])
    song("song.funk", "Dorian Sauce (funk)",
         "Written from nothing by an agent. The measurements rate this the best balanced of the four.",
         [("The finished song", s / "funk/out2/song.wav", "funk-song", "2:35")])
    song("song.rise", "Rise (rock, the video's soundtrack)",
         "Grows layer by layer, as the video does: a riff, then drums, bass, the band, the finished mix.",
         [("1. The riff alone", s / "rise/out2/stage1-riff.wav", "rise-1", ""),
          ("2. Drums come in", s / "rise/out2/stage2-drums.wav", "rise-2", ""),
          ("3. Bass comes in", s / "rise/out2/stage3-bass.wav", "rise-3", ""),
          ("4. The whole band", s / "rise/out2/stage4-band.wav", "rise-4", "no sound blocks yet"),
          ("5. The finished song", s / "rise/out2/song.wav", "rise-song", "2:06, with the agent's sound blocks")])
    song("song.bossa", "Bossa",
         "The hardest style for the built-in instruments: there is no nylon guitar or brushes yet. Measured as the "
         "most boxy and dull of the four.",
         [("The finished song", s / "bossa/out2/song.wav", "bossa-song", "2:24")])
    parts.append("</section>")
    return "".join(parts)


def blind() -> str:
    d = DATA / "listen/blind"
    q, key = d / "questions.md", d / "answer-key.json"
    if not q.is_file() or not key.is_file():
        return ""
    rows = {}
    for line in q.read_text().splitlines():
        m = re.match(r"\|\s*(\d+)\s*\|\s*(.*?)\s*\|\s*(.*?)\s*\|", line)
        if m:
            rows[int(m.group(1))] = (m.group(2), m.group(3))
    answers = {a["n"]: a for a in json.loads(key.read_text())}
    parts = ['<section id="blocks"><h2>2. Do the sound blocks do what they say?</h2>',
             '<p>25 pairs. Each pair is the same 8 seconds of one instrument, once with a block an agent wrote at '
             'zero and once at full strength, in random order and at the same loudness. Pick the clip that has '
             'more of the named quality. In the published research method, people agreed with the intended '
             'direction about half the time; a listening model gave these 67%.</p>',
             '<div class="grid">']
    for n in sorted(rows):
        what, which = rows[n]
        a = answers.get(n, {})
        parts.append(f'<div class="pair" data-answer="{html.escape(a.get("answer", ""))}">'
                     f'<div class="ph"><b>{n:02d}</b> {html.escape(what)}: which is <b>{html.escape(which)}</b>?</div>')
        parts.append(player("A", convert(d / f"{n:02d}_A.wav", f"blind-{n:02d}-a")))
        parts.append(player("B", convert(d / f"{n:02d}_B.wav", f"blind-{n:02d}-b")))
        parts.append(choice(f"blind.{n:02d}", [("A", "A"), ("B", "B"), ("=", "no difference")]))
        parts.append(f'<span class="reveal" hidden>It was <b>{html.escape(a.get("answer", "?"))}</b> '
                     f'(asked for: "{html.escape(a.get("words", ""))}")</span></div>')
    parts.append('</div><p><button class="show" data-scope="blocks">Show the answers and my score</button> '
                 '<span class="score" id="score-blocks"></span></p></section>')
    return "".join(parts)


def drums() -> str:
    d = DATA / "testdata/human-drums"
    key = d / "answers/key.json"
    if not key.is_file():
        return ""
    words = {"original": "the real drummer", "humanized": "the same notes made human by code",
             "flat": "a step sequencer"}
    parts = ['<section id="drums"><h2>3. Does the drummer sound human?</h2>',
             '<p>Eight sets of three. Each set is the same four bars on the same sampled kit: as a real drummer '
             'played them, flattened to a step sequencer, and the flattened version made human again by code. In '
             'SuperJam the drummer plays the real takes; the code version is what you get when you tap or edit '
             'a beat yourself. Pick which one you think is the real drummer and which is the sequencer.</p>',
             '<div class="grid">']
    for t in json.loads(key.read_text()):
        name = t["trio"]
        real = next(k for k in "ABC" if t[k] == "original")
        flat = next(k for k in "ABC" if t[k] == "flat")
        parts.append(f'<div class="pair" data-real="{real}" data-flat="{flat}">'
                     f'<div class="ph"><b>{html.escape(name[-2:])}</b> {html.escape(t["style"])}, '
                     f'{t["bpm"]:.0f} bpm</div>')
        for k in "ABC":
            parts.append(player(k, convert(d / "listen" / name / f"{k}.wav", f"{name}-{k.lower()}")))
        abc = [("A", "A"), ("B", "B"), ("C", "C")]
        parts.append(f'<div class="q">Real drummer {choice("drums." + name + ".real", abc)}</div>')
        parts.append(f'<div class="q">Sequencer {choice("drums." + name + ".flat", abc)}</div>')
        said = ", ".join(f"{k} was {words[t[k]]}" for k in "ABC")
        parts.append(f'<span class="reveal" hidden>{html.escape(said)}.</span></div>')
    parts.append('</div><p><button class="show" data-scope="drums">Show the answers and my score</button> '
                 '<span class="score" id="score-drums"></span></p></section>')
    return "".join(parts)


def bass() -> str:
    d = DATA / "testdata/bass-from-guitar/listen"
    if not d.is_dir():
        return ""
    sets = [("owner-jam4-line", "Your take from jam-4 (a low line)"),
            ("owner-jam7-lead", "Your take from jam-7 (a high lead, a hard case)"),
            ("walking-120-with-drums", "A simulated walking line, with drums"),
            ("sixteenths-110", "Simulated fast sixteenths (the hardest case for the live way)")]
    ways = [("1-dry-guitar", "The guitar as played", ""),
            ("2-way1-live", "Live", "while you play, no delay to speak of"),
            ("3-way2-shifted", "Shifted", "after you keep a take: your own feel, an octave down"),
            ("4-way3-replayed", "Replayed", "after you keep: your notes on a sampled bass"),
            ("5-sampled-bass", "A sampled bass playing the true notes", "the reference")]
    parts = ['<section id="bass"><h2>4. A bass made from your guitar</h2>',
             '<p>You have no bass, so SuperJam makes one from the guitar in three ways. "Bass, from my guitar" in '
             'the Jam tab uses Replayed for single-note lines and Shifted otherwise; the live block is called '
             'Bass Octave. Measured, Replayed is closest to a real bass and Live is furthest.</p>']
    for name, title in sets:
        parts.append(f'<div class="card"><h3>{html.escape(title)}</h3>')
        for suffix, label, note in ways:
            if name.startswith("owner") and suffix.startswith("5"):
                continue
            parts.append(player(label, convert(d / f"{name}-{suffix}.wav", f"bass-{name}-{suffix[0]}"), note))
        parts.append(f'<div class="q">Which would you use? {choice("bass." + name, [("live", "Live"), ("shifted", "Shifted"), ("replayed", "Replayed"), ("none", "None is good enough")])}</div>')
        parts.append("</div>")
    parts.append(note_box("bass.note", "What gives the fake away?"))
    parts.append("</section>")
    return "".join(parts)


def tone() -> str:
    d = DATA / "testdata/tone-match/listen"
    if not d.is_dir():
        return ""
    sets = [("owner-crunch", "Crunch"), ("owner-brown", "Hot-rodded Marshall style"),
            ("owner-clean-chimey", "Clean and chimey"), ("owner-scooped", "Scooped high gain")]
    files = [("2-dry-heldout", "Your dry guitar", ""),
             ("3-truth-heldout", "The target", "your riff through a hidden amp chain"),
             ("4-match", "The match", "the block SuperJam built from a recording of that tone"),
             ("6-eq-only", "Equaliser only", "what commercial tone match does"),
             ("5-amp-crunch", "The ready-made amp block", "no matching at all")]
    parts = ['<section id="tone"><h2>5. A guitar tone copied from a recording</h2>',
             '<p>You asked to be able to copy a player\'s tone. SuperJam listens to a recording of a guitar and '
             'builds an amp block to match. It was given a different riff from the one you hear, so this is how '
             'well the match carries over to new playing. By the numbers it gets the family of a sound, not a '
             'clone, and it cannot yet pull a guitar out of a full band mix. Compare the target with the match.</p>']
    for name, title in sets:
        parts.append(f'<div class="card"><h3>{html.escape(title)} (your rocky-groove take)</h3>')
        for stem, label, note in files:
            parts.append(player(label, convert(d / name / f"{stem}.wav", f"tone-{name}-{stem[0]}"), note))
        parts.append(f'<div class="q">Is the match close to the target? {choice("tone." + name, [("yes", "Yes"), ("roughly", "Roughly"), ("no", "No")])}</div>')
        parts.append("</div>")
    parts.append(note_box("tone.note", "What is different between target and match?"))
    parts.append("</section>")
    return "".join(parts)


CSS = """
:root { --bg:#161616; --card:#1f1f1f; --line:#333; --text:#e8e4df; --dim:#9a948c; --brand:#ff7a2f; --good:#6fcf7f; }
* { box-sizing: border-box; }
body { margin:0; background:var(--bg); color:var(--text); font:16px/1.5 -apple-system, "Helvetica Neue", sans-serif; }
main { max-width: 1060px; margin: 0 auto; padding: 28px 24px 120px; }
h1 { font-size: 30px; margin: 0 0 6px; font-weight: 600; } h1 span { color: var(--brand); }
h2 { font-size: 22px; margin: 44px 0 8px; font-weight: 600; }
h3 { font-size: 17px; margin: 0 0 4px; font-weight: 600; }
p { color: var(--dim); max-width: 78ch; margin: 6px 0 14px; } p.lead { color: var(--text); }
nav { position: sticky; top: 0; background: var(--bg); padding: 10px 0; border-bottom: 1px solid var(--line); z-index: 2; display:flex; gap:18px; flex-wrap:wrap; align-items:center; }
nav a { color: var(--dim); text-decoration: none; } nav a:hover { color: var(--brand); }
.card, .pair { background: var(--card); border: 1px solid var(--line); border-radius: 8px; padding: 14px 16px; margin: 0 0 14px; }
.grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(330px, 1fr)); gap: 12px; } .grid .pair { margin: 0; }
.how { margin: 0 0 10px; }
.clip { display: flex; align-items: center; gap: 10px; margin: 6px 0; flex-wrap: wrap; }
.clip .lab { min-width: 26px; font-weight: 600; } .card .clip .lab { min-width: 250px; font-weight: 500; }
.clip audio { height: 34px; width: 300px; max-width: 100%; }
.note { color: var(--dim); font-size: 13px; } .gone { color: #c66; font-size: 13px; }
.ph { margin-bottom: 6px; } .ph b:first-child { color: var(--brand); margin-right: 6px; }
.q { margin: 10px 0 4px; color: var(--dim); }
.pick { display: inline-flex; gap: 6px; flex-wrap: wrap; vertical-align: middle; margin: 4px 0; }
.pick label { cursor: pointer; } .pick input { position: absolute; opacity: 0; }
.pick span { display: inline-block; padding: 3px 11px; border: 1px solid var(--line); border-radius: 14px; color: var(--text); font-size: 14px; }
.pick input:checked + span { background: var(--brand); border-color: var(--brand); color: #1a1008; font-weight: 600; }
.pick input:focus-visible + span { outline: 2px solid var(--text); }
textarea { width: 100%; background: #121212; color: var(--text); border: 1px solid var(--line); border-radius: 6px; padding: 8px 10px; font: inherit; margin-top: 8px; resize: vertical; }
button { background: var(--brand); color: #1a1008; border: 0; border-radius: 6px; padding: 9px 16px; font: inherit; font-weight: 600; cursor: pointer; }
button.quiet { background: #2a2a2a; color: var(--text); font-weight: 500; }
.reveal { display: block; margin-top: 8px; color: var(--dim); font-size: 14px; } .reveal[hidden] { display: none; }
.right { border-color: var(--good); } .wrong { border-color: #a55; }
.score { color: var(--text); margin-left: 10px; }
#copied { color: var(--good); margin-left: 10px; }
footer { margin-top: 50px; border-top: 1px solid var(--line); padding-top: 18px; }
"""

JS = """
const KEY = 'superjam-listen-first';
let saved = {};
try { saved = JSON.parse(localStorage.getItem(KEY) || '{}'); } catch (e) {}
function store() { try { localStorage.setItem(KEY, JSON.stringify(saved)); } catch (e) {} }
document.querySelectorAll('input[type=radio]').forEach(r => {
  if (saved[r.name] === r.value) r.checked = true;
  r.addEventListener('change', () => { saved[r.name] = r.value; store(); });
});
document.querySelectorAll('textarea').forEach(t => {
  t.value = saved[t.dataset.key] || '';
  t.addEventListener('input', () => { saved[t.dataset.key] = t.value; store(); });
});
// Only one clip plays at a time.
document.addEventListener('play', e => {
  document.querySelectorAll('audio').forEach(a => { if (a !== e.target) a.pause(); });
}, true);
function scoreBlocks(mark) {
  let right = 0, done = 0, same = 0;
  document.querySelectorAll('#blocks .pair').forEach(p => {
    const n = p.querySelector('input').name, mine = saved[n];
    if (!mine) return;
    done++;
    if (mine === '=') same++;
    const ok = mine === p.dataset.answer;
    if (ok) right++;
    if (mark) { p.classList.toggle('right', ok); p.classList.toggle('wrong', !ok); }
  });
  return { right, done, same };
}
function scoreDrums(mark) {
  let real = 0, flat = 0, done = 0;
  document.querySelectorAll('#drums .pair').forEach(p => {
    const names = [...p.querySelectorAll('.pick')].map(x => x.dataset.key);
    const r = saved[names[0]], f = saved[names[1]];
    if (!r && !f) return;
    done++;
    if (r === p.dataset.real) real++;
    if (f === p.dataset.flat) flat++;
    if (mark) { const ok = r === p.dataset.real; p.classList.toggle('right', ok); p.classList.toggle('wrong', !ok); }
  });
  return { real, flat, done };
}
document.querySelectorAll('button.show').forEach(b => b.addEventListener('click', () => {
  const scope = b.dataset.scope;
  document.querySelectorAll('#' + scope + ' .reveal').forEach(x => x.hidden = false);
  const out = document.getElementById('score-' + scope);
  if (scope === 'blocks') {
    const s = scoreBlocks(true);
    out.textContent = s.done ? `${s.right} of ${s.done} in the intended direction (${s.same} heard as the same).` : 'No answers yet.';
  } else {
    const s = scoreDrums(true);
    out.textContent = s.done ? `Real drummer found in ${s.real} of ${s.done}; sequencer found in ${s.flat} of ${s.done}. By chance each would be about 1 in 3.` : 'No answers yet.';
  }
}));
function report() {
  const lines = ['SuperJam listening answers'];
  const b = scoreBlocks(false), d = scoreDrums(false);
  lines.push(`Sound blocks: ${b.right} of ${b.done} answered in the intended direction, ${b.same} heard as the same.`);
  lines.push(`Drums: real drummer found in ${d.real} of ${d.done}, sequencer found in ${d.flat} of ${d.done}.`);
  Object.keys(saved).sort().forEach(k => { if (saved[k] !== '') lines.push(`${k}: ${String(saved[k]).replace(/\\n/g, ' / ')}`); });
  return lines.join('\\n');
}
document.getElementById('copy').addEventListener('click', async () => {
  const text = report();
  const done = document.getElementById('copied');
  try { await navigator.clipboard.writeText(text); done.textContent = 'Copied. Paste it into the chat.'; }
  catch (e) { const t = document.getElementById('answers'); t.hidden = false; t.value = text; t.select(); done.textContent = 'Select all and copy.'; }
});
document.getElementById('clear').addEventListener('click', () => {
  if (!confirm('Clear every answer on this page?')) return;
  saved = {}; store(); location.reload();
});
"""


def main() -> int:
    if subprocess.run(["which", "ffmpeg"], capture_output=True).returncode != 0:
        print("ffmpeg is needed (brew install ffmpeg).", file=sys.stderr)
        return 1
    AUDIO.mkdir(parents=True, exist_ok=True)
    body = [
        "<h1>Super<span>Jam</span>: listen first</h1>",
        '<p class="lead">Everything in SuperJam was built and tested overnight with the sound off. Measurements '
        "say it works; nobody has heard any of it. Your ears are the test that is still missing.</p>",
        "<p>About 25 minutes for all of it, or 5 for the songs alone. Headphones help. Your answers stay in this "
        "browser; the button at the bottom copies them as text, to paste into the chat.</p>",
        '<nav><a href="#songs">1. Songs</a><a href="#blocks">2. Sound blocks</a><a href="#drums">3. Drums</a>'
        '<a href="#bass">4. Bass from guitar</a><a href="#tone">5. Tone match</a><a href="#done">Copy my answers</a></nav>',
        songs(), blind(), drums(), bass(), tone(),
        '<footer id="done"><h2>Done</h2><p>This copies your picks and notes as plain text.</p>'
        '<button id="copy">Copy my answers</button> <button id="clear" class="quiet">Clear the page</button>'
        '<span id="copied"></span><textarea id="answers" rows="10" hidden></textarea></footer>',
    ]
    page = ("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">"
            "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">"
            "<title>SuperJam: listen first</title><style>" + CSS + "</style></head><body><main>"
            + "".join(body) + "</main><script>" + JS + "</script></body></html>")
    (OUT / "index.html").write_text(page)
    files = list(AUDIO.glob("*.m4a"))
    size = sum(f.stat().st_size for f in files) / 1e6
    print(f"wrote {OUT / 'index.html'} with {len(files)} clips ({size:.0f} MB)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
