// SuperJam is an egui app with egui's dark look. These tokens copy it (panel 27, extreme 10, widgets 60/70,
// text 140/255, selection #005c80) and SuperJam's own colours (app/src/widgets.rs), so the panel reads as a
// piece of SuperJam inside OpenCode. Inline CSS keeps the GUI artifact one file.
export const styles = `
.sj {
  --panel:#1b1b1b; --dock:#141414; --extreme:#0a0a0a; --line:#3c3c3c; --line-soft:#2a2a2a;
  --w:#3c3c3c; --w-hover:#464646; --w-active:#373737;
  --text:#8c8c8c; --strong:#ffffff; --body:#c8c8c8; --faint:#5f5f5f;
  --sel:#005c80; --sel-text:#c0deff;
  --brand:#ff7a2f; --draft:#f0c43c; --bad:#eb5757; --good:#68c884;
  --names:96px;
  position:relative; display:flex; flex-direction:column; height:100%; min-height:0; overflow:hidden;
  background:var(--panel); color:var(--text); outline:none;
  font:13px/1.35 "Ubuntu","Ubuntu Light",-apple-system,BlinkMacSystemFont,"Segoe UI",system-ui,sans-serif;
  container-type:inline-size; user-select:none; -webkit-font-smoothing:antialiased;
}
.sj * { box-sizing:border-box; }
.sj :focus-visible { outline:1px solid var(--sel-text); outline-offset:1px; }
.sj .mono { font-family:"Hack","SF Mono",Menlo,ui-monospace,monospace; font-size:12.5px; }
.sj .strong { color:var(--strong); }
.sj .grow { flex:1; min-width:0; }
.sj .sep { width:1px; align-self:stretch; background:var(--line); margin:3px 6px; flex:none; }

/* egui buttons */
.sj button { font:inherit; color:var(--body); background:var(--w); border:1px solid transparent; border-radius:2px;
  padding:1px 6px; min-height:20px; cursor:default; white-space:nowrap; display:inline-flex; align-items:center; gap:4px; }
.sj button:hover:not(:disabled) { background:var(--w-hover); color:var(--strong); border-color:#7d7d7d; }
.sj button:active:not(:disabled) { background:var(--w-active); }
.sj button:disabled { opacity:.4; }
.sj button.bare { background:transparent; padding:2px 5px; }
.sj button.bare:hover:not(:disabled) { background:var(--w-hover); border-color:transparent; }
.sj button.on { background:var(--sel); color:var(--sel-text); }
.sj button svg { display:block; fill:currentColor; }

/* the top bar, as in the window */
.sj .top { flex:none; display:flex; align-items:center; gap:4px; height:34px; padding:0 8px;
  border-bottom:1px solid var(--extreme); }
.sj .logo { height:22px; width:auto; display:block; flex:none; margin-right:6px; }
.sj .project { color:var(--text); overflow:hidden; text-overflow:ellipsis; white-space:nowrap; min-width:0; }
.sj .clock { display:flex; align-items:baseline; gap:10px; color:var(--strong); margin:0 4px; white-space:nowrap; }
.sj .clock .bar { color:var(--body); }
.sj .busy { width:12px; height:12px; border-radius:50%; border:2px solid var(--line); border-top-color:var(--brand);
  animation:sj-spin .8s linear infinite; }
@keyframes sj-spin { to { transform:rotate(360deg); } }

/* the song */
.sj .song { flex:1; min-height:0; display:flex; flex-direction:column; padding:6px 8px 0; overflow:hidden; }
.sj .head { flex:none; display:flex; align-items:baseline; gap:8px; padding:2px 0 6px; white-space:nowrap; overflow:hidden; }
.sj .head .title { color:var(--strong); overflow:hidden; text-overflow:ellipsis; }
.sj .scroll { flex:1; min-height:0; overflow-y:auto; overflow-x:hidden; }
.sj .scroll::-webkit-scrollbar { width:8px; }
.sj .scroll::-webkit-scrollbar-thumb { background:#3c3c3c; border-radius:4px; }
.sj .timeline { position:relative; }
.sj .strip { position:relative; height:38px; background:var(--dock); border-bottom:1px solid var(--extreme); }
.sj .strip .bars-label { position:absolute; left:10px; bottom:3px; font-size:10.5px; color:var(--faint); }
.sj .part { position:absolute; top:0; bottom:0; border-left:1px solid var(--line); overflow:hidden; }
.sj .part .name { position:absolute; top:3px; left:6px; right:4px; white-space:nowrap; overflow:hidden; text-overflow:clip; color:var(--body); }
.sj .part .name i { font-style:normal; font-size:10.5px; color:var(--text); margin-left:6px; }
.sj .ruler { position:absolute; left:var(--names); right:0; top:0; bottom:0; pointer-events:none; }
.sj .tick { position:absolute; font-size:10.5px; line-height:12px; white-space:nowrap; padding-left:2px; }
.sj .tick.chord { top:23px; color:var(--text); }
.sj .timeline.chords .strip { height:52px; }
.sj .tick.num { top:23px; }
.sj .timeline.chords .tick.num { top:37px; }
.sj .tick.num { color:var(--text); border-left:1px solid #4a4a4a; }
.sj .rows { position:relative; display:flex; }
.sj .names { flex:none; width:var(--names); }
.sj .row-name { height:26px; display:flex; align-items:center; gap:6px; padding-right:6px; overflow:hidden; }
.sj .row-name .swatch { width:4px; height:18px; border-radius:1px; flex:none; }
.sj .row-name span { white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.sj .row-name.quiet { opacity:.45; }
.sj .row-name.quiet span { text-decoration:line-through; text-decoration-color:rgba(255,255,255,.25); }
.sj canvas.lanes { display:block; flex:1; min-width:0; }
.sj .hit { position:absolute; left:var(--names); right:0; top:0; bottom:0; cursor:text; }
.sj .playhead { position:absolute; top:0; bottom:0; width:1px; background:var(--strong); pointer-events:none; }
.sj .playhead::before { content:""; position:absolute; top:22px; left:-4px; border:4px solid transparent; border-top:5px solid var(--strong); }
.sj .timeline.chords .playhead::before { top:36px; }

/* nothing yet, as the window says it */
.sj .nothing { flex:1; display:flex; flex-direction:column; align-items:center; justify-content:center; gap:8px;
  padding:24px; text-align:center; }
.sj .nothing .icon { width:56px; height:56px; opacity:.9; }
.sj .nothing h2 { margin:4px 0 0; font-weight:400; font-size:17px; color:var(--body); }
.sj .nothing p { margin:0; max-width:340px; color:var(--text); }

/* the status line */
.sj .status { flex:none; min-height:26px; display:flex; align-items:center; padding:4px 10px; color:var(--text);
  border-top:1px solid var(--extreme); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.sj .status span { overflow:hidden; text-overflow:ellipsis; }
.sj .status.bad { color:var(--bad); }

@container (max-width: 520px) {
  .sj .project, .sj .head .more { display:none; }
  .sj { --names:78px; }
}
@container (max-width: 380px) {
  .sj .clock .bar, .sj .open-label { display:none; }
}
`;
