// The same egui dark tokens as the SuperBrick panel, so the two plugins look like siblings inside opencode,
// with SuperJam's orange accent and amber for drafts. Flat: no gradients, no shadows beyond hairlines.
export const styles = `
.sj {
  --panel:#1b1b1b; --dock:#121212; --extreme:#0a0a0a; --line:#303030; --line2:#3c3c3c;
  --w:#3c3c3c; --w-hover:#464646; --w-active:#373737;
  --text:#b4b4b4; --weak:#8c8c8c; --faint:#6a6a6a; --strong:#f0f0f0;
  --accent:#ff7a2f; --accent-hover:#ff8f4f; --accent-text:#1b1b1b; --draft:#ffb020; --draft-bg:#3a2c10;
  --link:#ff9a5c; --err:#ff6060; --ok:#3fae5a; --view:#202326;
  position:relative; display:flex; flex-direction:column; height:100%; min-height:0; overflow:hidden;
  background:var(--panel); color:var(--text);
  font:13px/1.4 "Ubuntu","Ubuntu Light",-apple-system,BlinkMacSystemFont,"Segoe UI",system-ui,sans-serif;
  letter-spacing:.005em; container-type:inline-size; user-select:none; -webkit-font-smoothing:antialiased;
}
.sj * { box-sizing:border-box; }
.sj :focus-visible { outline:1px solid var(--accent); outline-offset:1px; }
.sj .weak { color:var(--weak); } .sj .faint { color:var(--faint); } .sj .strong { color:var(--strong); }
.sj .small { font-size:11.5px; }
.sj .grow { flex:1; min-width:0; }

/* egui buttons */
.sj button { font:inherit; color:var(--text); background:var(--w); border:1px solid transparent; border-radius:2px;
  padding:1px 8px; min-height:22px; cursor:default; white-space:nowrap; display:inline-flex; align-items:center; gap:5px; }
.sj button:hover:not(:disabled) { background:var(--w-hover); color:var(--strong); border-color:#7d7d7d; }
.sj button:active:not(:disabled) { background:var(--w-active); }
.sj button:disabled { opacity:.42; }
.sj button.frameless { background:transparent; }
.sj button.frameless:hover:not(:disabled) { background:var(--w-hover); border-color:transparent; }
.sj button.primary { background:var(--accent); color:var(--accent-text); font-weight:500; }
.sj button.primary:hover:not(:disabled) { background:var(--accent-hover); color:var(--accent-text); border-color:transparent; }
.sj button.link { background:none; border:none; color:var(--link); padding:0; min-height:0; }
.sj button.link:hover { text-decoration:underline; background:none; }
.sj button svg { width:12px; height:12px; flex:none; }

.sj input[type=text] { font:inherit; color:var(--strong); background:var(--extreme); border:1px solid transparent;
  border-radius:2px; padding:2px 5px; min-width:0; min-height:22px; user-select:text; width:100%; }
.sj input[type=text]:hover { border-color:var(--line2); }
.sj input[type=text]:focus { outline:none; border-color:var(--accent); }
.sj input::placeholder { color:var(--faint); }
.sj input[type=range] { appearance:none; height:16px; background:transparent; min-width:60px; margin:0; }
.sj input[type=range]::-webkit-slider-runnable-track { height:4px; background:var(--w); border-radius:2px; }
.sj input[type=range]::-webkit-slider-thumb { appearance:none; width:13px; height:13px; margin-top:-4.5px; border-radius:50%;
  background:var(--draft); border:1px solid #ffd27a; }

.sj-seg { display:inline-flex; background:var(--extreme); border-radius:3px; padding:1px; gap:1px; }
.sj .sj-seg button { background:transparent; min-height:20px; padding:0 8px; }
.sj .sj-seg button[aria-pressed=true] { background:var(--draft-bg); color:var(--draft); }

/* Top bar */
.sj-bar { display:flex; align-items:center; gap:8px; padding:6px 10px; background:var(--extreme); border-bottom:1px solid var(--line); flex:none; min-height:36px; }
.sj-bar img { width:18px; height:18px; flex:none; }
.sj-bar .name { color:var(--strong); font-weight:500; }
.sj-bar .title { color:var(--weak); overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
.sj .play { min-width:76px; justify-content:center; }
.sj-time { font:11.5px "Hack","SF Mono",Menlo,ui-monospace,monospace; color:var(--weak); white-space:nowrap; }

.sj-scroll { flex:1; min-height:0; overflow-y:auto; overflow-x:hidden; }

/* Timeline */
.sj-timeline { position:relative; background:var(--view); border-bottom:1px solid var(--line); padding:8px 10px 10px; }
.sj-tl-grid { position:relative; display:grid; grid-template-columns:92px 1fr; row-gap:3px; }
.sj-tl-over { position:absolute; top:0; bottom:0; left:92px; right:0; pointer-events:none; }
.sj-tl-head { font-size:11px; color:var(--faint); align-self:center; }
.sj-track { position:relative; height:100%; min-height:18px; }
.sj-sections .sj-track { height:24px; }
.sj-section { position:absolute; top:0; bottom:0; border-radius:2px; padding:3px 6px; overflow:hidden; white-space:nowrap;
  font-size:12px; color:var(--strong); border-left:2px solid var(--panel); }
.sj-section .meta { color:#ffffffa0; font-size:10.5px; margin-left:6px; }
.sj-section.changed { box-shadow:inset 0 0 0 1.5px var(--draft); }
.sj-bars .sj-track { height:13px; }
.sj-barno { position:absolute; top:0; font:10px "Hack","SF Mono",Menlo,monospace; color:var(--faint); transform:translateX(2px); }
.sj-chords .sj-track { height:15px; }
.sj-chord { position:absolute; top:0; font-size:11px; color:var(--text); white-space:nowrap; transform:translateX(2px); }
.sj-lane-name { display:flex; flex-direction:column; justify-content:center; gap:1px; min-width:0; padding-right:6px; }
.sj-lane-name .n { display:flex; align-items:center; gap:5px; color:var(--text); }
.sj-lane-name .n i { width:8px; height:8px; border-radius:2px; flex:none; }
.sj-lane .sj-track { height:34px; background:#ffffff06; border-radius:2px; }
.sj-span { position:absolute; top:2px; bottom:2px; border-radius:2px; overflow:hidden; }
.sj-span .words { position:absolute; left:3px; max-width:calc(100% - 8px); top:2px; padding:0 3px; border-radius:2px; background:#141414b8; line-height:14px; font-size:11px; color:#ffffffc8; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; pointer-events:none; }
.sj-span svg { position:absolute; inset:0; width:100%; height:100%; }
.sj-changed { position:absolute; top:0; bottom:0; border:1.5px solid var(--draft); border-radius:3px; pointer-events:none; }
.sj-changed::after { content:"new"; position:absolute; right:2px; top:-1px; font-size:9.5px; line-height:12px; padding:0 3px;
  background:var(--draft); color:#1b1b1b; border-radius:0 1px 0 3px; font-weight:600; }
.sj-chips { display:flex; flex-wrap:wrap; gap:3px; }
.sj-chip { font-size:10.5px; line-height:14px; padding:0 4px; border-radius:2px; background:var(--w); color:var(--text); white-space:nowrap; max-width:100%; overflow:hidden; text-overflow:ellipsis; }
.sj-chip.draft { background:var(--draft-bg); color:var(--draft); }
.sj-playhead { position:absolute; top:0; bottom:0; width:2px; margin-left:-1px; background:var(--strong); pointer-events:none; opacity:.9; }
.sj-playhead.idle { opacity:.25; }
.sj-seek { position:absolute; inset:0; cursor:pointer; }
.sj-legend { display:flex; align-items:center; gap:12px; margin-top:7px; font-size:11.5px; color:var(--weak); flex-wrap:wrap; }
.sj-legend .swatch { display:inline-block; width:10px; height:10px; border-radius:2px; vertical-align:-1px; margin-right:2px; }
.sj-legend .swatch.draft { background:var(--draft); }
.sj-compare { color:var(--weak); font-size:12px; max-width:140px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
.sj-legend .mark { display:inline-block; width:12px; height:9px; border:1.5px solid var(--draft); border-radius:2px; vertical-align:-1px; margin-right:4px; }
.sj-hint { display:flex; align-items:center; gap:8px; margin-top:8px; padding:6px 8px; background:#ffffff08; border-radius:3px; color:var(--text); }
.sj-hint .grow { line-height:1.35; }

/* Sections below */
.sj-cols { display:grid; grid-template-columns:1fr; }
@container (min-width:720px) { .sj-cols { grid-template-columns:minmax(0,1.1fr) minmax(0,1fr); } .sj-cols > .sj-box + .sj-box { border-left:1px solid var(--line); } }
.sj-box { padding:10px; min-width:0; border-bottom:1px solid var(--line); }
.sj-box h3 { margin:0 0 8px; font-size:12px; font-weight:500; color:var(--weak); text-transform:none; display:flex; align-items:center; gap:6px; }
.sj-box h3 .count { font-size:11px; color:var(--accent-text); background:var(--draft); border-radius:7px; padding:0 6px; line-height:15px; }
.sj-none { color:var(--faint); font-size:12px; padding:2px 0 4px; }

.sj-draft { background:var(--draft-bg); border:1px solid #5a4416; border-radius:3px; padding:8px 9px; margin-bottom:6px; }
.sj-draft .head { display:flex; align-items:center; gap:6px; }
.sj-draft .who { width:8px; height:8px; border-radius:2px; flex:none; }
.sj-draft .nm { color:var(--strong); font-weight:500; }
.sj-draft .tag { font-size:10.5px; color:var(--draft); border:1px solid #6e5420; border-radius:2px; padding:0 4px; }
.sj-draft p { margin:4px 0 7px; color:var(--text); user-select:text; }
.sj-strength { display:grid; grid-template-columns:auto 1fr auto; align-items:center; gap:6px; font-size:11.5px; color:var(--weak); }
.sj-strength .v { grid-column:1 / -1; display:flex; justify-content:space-between; margin-top:-3px; font-size:10.5px; color:var(--faint); }
.sj-strength .lab { min-width:54px; }
.sj-strength .val { font:11.5px "Hack","SF Mono",Menlo,monospace; color:var(--draft); min-width:40px; text-align:right; }
.sj-draft .acts { display:flex; gap:6px; align-items:center; margin-top:8px; }

.sj-feed { list-style:none; margin:0; padding:0; }
.sj-feed li { display:flex; gap:8px; padding:3px 0; align-items:baseline; border-bottom:1px solid #ffffff08; }
.sj-feed li:last-child { border-bottom:none; }
.sj-feed .t { font:10.5px "Hack","SF Mono",Menlo,monospace; color:var(--faint); flex:none; width:66px; white-space:nowrap; }
.sj-feed .x { color:var(--text); user-select:text; }
.sj-feed .you .x { color:var(--weak); }
.sj-feed .bad .x { color:#e7a0a0; }
.sj-feed .first .x { color:var(--strong); }
.sj-pic { margin-top:10px; }
.sj-pic img { display:block; width:100%; max-height:220px; object-fit:contain; background:var(--extreme); border-radius:3px; cursor:zoom-in; }
.sj-pic .cap { margin-top:4px; font-size:11.5px; color:var(--weak); }

.sj-empty { display:flex; flex-direction:column; align-items:center; justify-content:center; gap:8px; text-align:center; padding:40px 24px; color:var(--weak); }
.sj-empty img { width:44px; height:44px; }
.sj-empty .title { color:var(--strong); font-size:15px; }
.sj-empty code { font:12px "Hack","SF Mono",Menlo,monospace; background:var(--extreme); padding:1px 5px; border-radius:2px; color:var(--text); user-select:text; }

.sj-settings { padding:10px; background:var(--dock); border-bottom:1px solid var(--line); display:grid; gap:6px; }
.sj-settings label { display:grid; gap:2px; font-size:11.5px; color:var(--weak); }
.sj-settings .row { display:flex; gap:6px; justify-content:flex-end; }

.sj-toast { position:absolute; left:10px; right:10px; bottom:10px; padding:6px 9px; border-radius:3px; font-size:12px; z-index:5;
  background:#2a2a2a; border:1px solid var(--line2); color:var(--strong); display:flex; gap:8px; align-items:center; }
.sj-toast.err { background:#3a1c1c; border-color:#6a2c2c; color:#ffd0d0; }
.sj-busy { display:inline-block; width:11px; height:11px; border-radius:50%; border:1.5px solid #ffffff30;
  border-top-color:var(--accent); animation:sj-spin .8s linear infinite; flex:none; }
@keyframes sj-spin { to { transform:rotate(360deg); } }
.sj-lightbox { position:absolute; inset:0; background:#000000d8; z-index:10; display:flex; flex-direction:column; align-items:center; justify-content:center; padding:16px; gap:8px; }
.sj-lightbox img { max-width:100%; max-height:calc(100% - 40px); object-fit:contain; }
`;
