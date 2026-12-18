---
name: superjam-setup
description: Sets up SuperJam on a Mac and walks the person through it. Installs the app if it is missing (from the latest GitHub release, or built from source), asks what they want to do with it (jamming on guitar, making beats, agent-written songs), downloads the drum kit, drummer grooves and bass and guitar samples that fit, one at a time, into the right folders, connects the agent it is running in to the MCP server and the superjam-foundations skill, then checks that everything is installed and that a test song renders. Use it when someone asks to install, set up, update, repair or check SuperJam, asks what SuperJam needs, or finds a sound missing (a synth bass instead of the sampled one, no real drummer).
---

# Setting up SuperJam

You walk the person through installing SuperJam and its sounds, then prove it works. Work through the steps in
order. Run the commands yourself, and stop to ask only at the questions below. Tell the person what each step
did in a line or two. Avoid jargon; if you need a term like MCP, explain it in one phrase.

SuperJam is a Mac app (Apple silicon) for making songs by playing guitar, with an agent doing the studio work.
Source and releases: https://github.com/levtechs/superjam.

## Where things live

| What | Where |
| --- | --- |
| The app | `/Applications/SuperJam.app` |
| `sj`, the command line and MCP server | `/Applications/SuperJam.app/Contents/MacOS/sj` (the launcher `~/.local/bin/sj` runs it) |
| Sounds, projects and settings | `~/Library/Application Support/superjam` (called DATA below; `SJ_DATA` moves it) |
| Skills shipped with the app | `/Applications/SuperJam.app/Contents/Resources/skills/<name>` |

In shell commands, quote DATA: `"$HOME/Library/Application Support/superjam"`.

## 1. Look at what is already there

Run these together, then report the result in a few lines:

```sh
sw_vers -productVersion; uname -m
ls -d /Applications/SuperJam.app && defaults read /Applications/SuperJam.app/Contents/Info CFBundleShortVersionString
/Applications/SuperJam.app/Contents/MacOS/sj check
command -v node && node --version
command -v git; command -v claude; command -v opencode
df -h "$HOME" | tail -1
```

- `uname -m` must be `arm64`. On an Intel Mac, stop: there is no release for it. Building from source is
  untested there.
- `sj check` prints one line per need: `ok` or `MISSING` with how to fix it. It exits 1 when something is
  missing; that is expected here.
- If the app is there, compare its version with the latest release (step 3). Offer an update only if a newer
  one exists.

## 2. Ask what they want

Ask in one round, with the question tool if you have one, and skip anything step 1 already answers. Don't ask
which agent app they use: you know which app you are running in (step 5 connects that one).

1. **Install** (only if the app is missing or out of date): *Download the release* (recommended: about
   55 MB, ready in a minute) or *Build from source* (needs Rust, Node and Python, takes several minutes and
   about 5 GB of build files, and is only worth it to change SuperJam itself).
2. **What do you want to do with SuperJam?** Several answers are allowed. Each answer decides which sounds from
   step 4 you recommend:
   - *Jam on guitar and turn it into songs* (what SuperJam is built for): a real drummer and bass play under
     what you play. Grooves, drum kit and bass.
   - *Make beats or electronic music*: the built-in kits and synths cover most of it. Grooves only, and the
     drum kit if they want an acoustic kit too.
   - *Have the agent write and arrange whole songs* with band instruments: grooves, drum kit, bass and the
     electric guitar.
   - *Acoustic, bossa or classical styles*: the nylon guitar, plus grooves and bass.
   - *Just try it out*: grooves only (3 MB). They can add the rest later by asking again.

Then show the sounds you recommend with their sizes and let them change the list. If the disk has under 5 GB
free, say so before the drum kit.
## 3. Install the app

Skip this step if the app is installed and current. Before replacing an existing `/Applications/SuperJam.app`,
confirm with the person. Their projects live in DATA, so an update does not touch them.

**From the release (recommended):**

```sh
T=$(mktemp -d)
URL=$(curl -fsSL https://api.github.com/repos/levtechs/superjam/releases/latest \
  | python3 -c 'import json,sys; print(next(a["browser_download_url"] for a in json.load(sys.stdin)["assets"] if a["name"].endswith(".dmg")))')
curl -fL --progress-bar -o "$T/SuperJam.dmg" "$URL"
curl -fsSL "$URL.sha256" | awk '{print $1}'; shasum -a 256 "$T/SuperJam.dmg"   # the two must match
MNT=$(hdiutil attach -nobrowse -readonly "$T/SuperJam.dmg" | awk -F'\t' '/\/Volumes\//{print $NF}')
osascript -e 'quit app "SuperJam"' 2>/dev/null
rm -rf /Applications/SuperJam.app && ditto "$MNT/SuperJam.app" /Applications/SuperJam.app
hdiutil detach "$MNT" -quiet; rm -rf "$T"
```

If the checksums differ, stop and tell the person. Don't install it.

Then make the `sj` and `superjam` commands, the same way the source installer does. Leave a file alone if it
is there and lacks the `# SuperJam launcher` line, because the person made it.

```sh
mkdir -p ~/.local/bin
for n in superjam sj; do f=~/.local/bin/$n
  if [ ! -e "$f" ] || grep -q '# SuperJam launcher' "$f"; then
    printf '#!/bin/sh\n# SuperJam launcher: runs the program inside the app (name and icon in the Dock).\nexec "/Applications/SuperJam.app/Contents/MacOS/%s" "$@"\n' "$n" > "$f"; chmod 755 "$f"
  else echo "left $f alone"; fi
done
case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) echo 'not on PATH';; esac
```

If `~/.local/bin` is not on the PATH, offer to add `export PATH="$HOME/.local/bin:$PATH"` to `~/.zshrc`, or
keep using the full path to `sj`.

A copy downloaded with `curl` opens without macOS's "unidentified developer" warning. If the person downloads
the DMG in a browser instead, the first launch is blocked: they click **Done**, then **System Settings →
Privacy & Security → Open Anyway**.

**From source:**

```sh
git clone https://github.com/levtechs/superjam.git ~/superjam   # ask where they want it
cd ~/superjam && python3 tools/install.py                         # add --plugin for the opencode panel
```

This needs Rust (https://rustup.rs), Node 20 or newer with npm, and Python 3. The installer builds the app,
puts it in `/Applications`, writes the launchers, links the skills and runs `sj check`. Run it in the
background and tell the person it takes a few minutes. Other flags are in the repo's `docs/SETUP.md`.

## 4. Download the sounds

Download only the sounds they agreed to, one at a time, with the command given for that sound. Don't combine
them into one script or loop, even when they want all of them: run one, check that its folder is right, tell
the person, then start the next. Skip any sound that `sj check` or `ls` already shows as present. Each sound has
to end up at exactly the path shown, because SuperJam looks only there.

Before the first one, set the folder:

```sh
D="$HOME/Library/Application Support/superjam"
```

**Drum grooves:** the Groove MIDI Dataset from Google Magenta, CC BY 4.0, a 3 MB download. Ends up at
`$D/grooves/groove/` with `info.csv`. Without it, the drummer has no real grooves to play.

```sh
mkdir -p "$D/grooves" && curl -fL -o "$TMPDIR/groove.zip" https://storage.googleapis.com/magentadata/datasets/groove/groove-v1.0.0-midionly.zip && unzip -q "$TMPDIR/groove.zip" -d "$D/grooves" && rm "$TMPDIR/groove.zip"
```

**Drum kit:** Naked Drums from Wilkinson Audio, CC BY 4.0, 1.2 GB. Ends up at
`$D/kits/naked-drums/Wilkinson Audio/Naked Drums/`. Without it, only the built-in `club` and `house` kits play.
Run it in the background and tell the person it takes a few minutes.

```sh
git clone --depth 1 https://github.com/sfzinstruments/WilkinsonAudio.NakedDrums "$D/kits/naked-drums"
```

**Bass:** Growlybass from Karoryfer, CC0, 340 MB. Ends up at `$D/instruments/growlybass/` with
`growlybass_dirty.sfz`. Without it, the bass is a synth.

```sh
git clone --depth 1 https://github.com/sfzinstruments/karoryfer.growlybass "$D/instruments/growlybass"
```

**Electric guitar:** FreePats FSBS clean, CC0, 125 MB. Ends up at
`$D/instruments/freepats-electric-guitar-FSBS-clean/`. Without it, the `guitar` sound is a synth.

```sh
git clone --depth 1 https://github.com/freepats/electric-guitar-FSBS-clean "$D/instruments/freepats-electric-guitar-FSBS-clean"
```

**Nylon guitar:** FreePats Spanish Classical, CC0, 6 MB. Ends up at
`$D/instruments/freepats-spanish-classical-guitar/`. Without it, the `nylon-guitar` sound is a synth.

```sh
git clone --depth 1 https://github.com/freepats/spanish-classical-guitar "$D/instruments/freepats-spanish-classical-guitar"
```

`--depth 1` skips the repository's history, so only the files download. If a folder already exists but is
incomplete (a broken earlier download), say so and ask before deleting it. If `git` is missing, macOS offers to
install the Command Line Tools the first time it is run. The person accepts that, and then you run the step
again.

Mention the credits: songs made with the drum kit or the grooves should credit Wilkinson Audio or Google
Magenta (CC BY 4.0).
## 5. Connect the agent

Connect the app you are running in. "MCP" is how agent apps plug in outside tools. SuperJam's server is
`sj mcp`. If the person also wants a different agent app connected, use its entry below too.

- **Claude Code:** `claude mcp add --scope user superjam -- /Applications/SuperJam.app/Contents/MacOS/sj mcp`
  (check first with `claude mcp list`, to avoid adding it twice).
- **opencode:** add this to `~/.config/opencode/opencode.json` (or `.jsonc`), keeping what is already there.
  Read the file first and edit it; don't overwrite it.
  ```json
  { "mcp": { "superjam": { "type": "local", "command": ["/Applications/SuperJam.app/Contents/MacOS/sj", "mcp"] } } }
  ```
  If they built from source with `--plugin`, the opencode-superjam plugin already adds this server. Don't add a
  second one.
- **Another client:** give them the command `/Applications/SuperJam.app/Contents/MacOS/sj mcp`. The app's
  **Agents** panel has the same command with a Copy button.

Then link the skills that ship with the app, so the agent knows how to use SuperJam. Claude Code and opencode
both read `~/.claude/skills`. Leave a real folder alone if one is already there.

```sh
mkdir -p ~/.claude/skills
for s in /Applications/SuperJam.app/Contents/Resources/skills/*/; do n=$(basename "$s"); l=~/.claude/skills/$n
  if [ -L "$l" ] || [ ! -e "$l" ]; then ln -sfn "${s%/}" "$l"; else echo "left $l alone"; fi
done
```

Tell them the agent app needs a restart (or a new session) to pick up the server and skills. Every tool call
takes an `as` name for the agent. With `sj mcp --as NAME` they can set one default name for all calls.

## 6. Check that it works

```sh
SJ=/Applications/SuperJam.app/Contents/MacOS/sj
$SJ check
D="$HOME/Library/Application Support/superjam"
ls "$D/instruments/freepats-electric-guitar-FSBS-clean/"*.sfz "$D/instruments/freepats-spanish-classical-guitar/"*.sfz 2>&1
```

`sj check` must end with "Everything SuperJam needs is here." Sounds they chose not to download show as
MISSING; explain that this is fine. `sj check` doesn't list the guitars, so the `ls` above checks them.

Then render a two-bar test song in a scratch project, so the person's own projects stay untouched. Leave out the
tracks for sounds they skipped: the drums if there's no Naked Drums kit, and the guitar line if there are no
guitar samples.

```sh
T=$(mktemp -d); mkdir "$T/Setup check.sj"
cat > "$T/check.py" <<'EOF'
import superjam as sj
song = sj.open(whole_song=True)
song.set(title="Setup check", key="A minor")
song.section("a", bars=2, tempo=100, chords="Am | F")
song.order = ["a"]
song.track("Drums", sound="kit:naked-drums", role="drums").pattern("a", "x...x...x...x...", "kick")
bass = song.track("Bass", sound="bass", role="bass")
gtr = song.track("Guitar", sound="guitar")
for pos, name in song.chords_of("a"):
    bass.note(pos, sj.chord(name, octave=1)[0], len="1/2")
    gtr.note(pos, sj.chord(name, octave=3)[0], len="1/2")
print(song.submit(note="setup check"))
print(song.render())
EOF
SJ_SESSION="$T/Setup check.sj" SJ_AS=setup $SJ run "$T/check.py"
```

It works when the output has `Rendered 'Setup check'` and gives each track a loudness in LUFS (a number like
`Bass -31`, not `-` or "silent"). Read the PNG it names to look at the picture. You can't hear the result, so
don't claim it sounds right. Then `rm -rf "$T"`. The render itself is in `~/Library/Caches/SuperJam` and can
stay.

If SuperJam's tools were already connected in this session, also call a tool through MCP (`get_state` with
`as: "setup"`). That proves the server answers there too.

Last, ask the person to open SuperJam from Applications or with `superjam`. The first time they press
**Listen**, macOS asks to use the microphone; they need to allow it. Then they choose their audio interface in
the window.

## 7. Report

End with a short summary:
- what was installed and where (app version, which sounds, the MCP setup)
- what was skipped and what that means (for example, "the bass is a synth until you add Growlybass"), and that
  asking again adds any of it later
- what is left for the person: restart the agent app, open the app, allow the microphone
- that from now on they can ask their agent to make music, and that the superjam-foundations skill covers
  how

## When something fails

- `sj check` says Node is missing: only needed for writing new effects. Install it from https://nodejs.org,
  or with `brew install node` if Homebrew is there.
- `sj check` says the Faust compiler or libraries are missing in an installed app: the app copy is
  incomplete. Install it again from the release.
- A download stops partway: delete the partial folder (ask first) and run that line again.
- The test render prints an error: show the person the error line, run `$SJ check` again, and check the
  path in the table of step 4.
- If the same fix fails twice, stop. Tell the person what you tried and point them to
  https://github.com/levtechs/superjam/issues.