# UI fixes round 2: Blocks, Mixer and Agents panels (shell worker)

Same rules as docs/briefs/ui-fixes-common.md (own files only, no commits, no cargo clean or fmt, test on your own
copy of happy3, drive-check with pictures, report what you did and did not verify). Hard stop 21:30 EST.

The person's rule for every element: it exists only if it is needed. It goes if a natural key (Delete, arrows,
Space), a mouse drag, a double-click or a right-click does the same, or if the option belongs somewhere else.
Fewer popups: panels, not windows.

1. **Split ui.rs.** Move `blocks_panel`, the mixer (`mixer_panel`, `mixer_body`, `mixer_row`) and `agents_panel`
   into app/src/ui/blocks.rs, app/src/ui/mixer.rs and app/src/ui/agents.rs (the project keeps each panel in its own
   file). Behaviour unchanged by this step.
2. **Mixer that fits.** In the happy3 picture the Tracks list is cramped: "Ducks u" is cut off and the strip runs off
   the panel. Make one list of everything that sounds (band lanes that play, free tracks, buses, master), each a
   row of the same width: name, M, S, level fader with its dB, pan, sends (folded into one "Sends" menu when there is
   no room), duck, effects on/off. Nothing cut off at 500 px wide or at 1400. Empty band lanes stay hidden.
3. **Blocks panel bloat.** Each block card shows a long description, Keep/Discard, and several sliders. Keep what
   the person needs to hear and change; the description can be one line (full text on hover). Check the whole
   panel against the rule above and say what you removed or moved.
4. **Agents panel.** The pinned draft card is good. Check the activity list below it: one line per thing, newest
   first, readable at 500 px.

Report with `oc.sh --tell`: files, what changed, pictures (paths), what is not verified.
