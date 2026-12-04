# Small projects: songs hold music, the library holds sound

Proposed 2026-12-04, not built yet. It extends part 3 of `next-pass.md` (the shared library, being built now).

## The problem

A project is meant to hold notes, sequences, effect code and settings. Today it also holds copies of every sound it
plays, and the agent's work folder next to it holds more copies:

| Folder | Size | What it is |
|---|---|---|
| milesAI / Blue Hour Ferry.sj | 305 MB | `sounds/`: 913 FLAC copies of the samples it plays (247 MB); the song itself is under 1 MB |
| milesAI / samples, piano-lite, downloads | 825 MB | the agent's prepared copies of library downloads (trimmed piano, upright bass, trumpet, archtop, brushes) |
| happy! | 2 GB | `audio/` takes (517 MB), `work/` (1.2 GB), project 160 MB |
| happy3 | 1 GB | project `sounds/` 108 MB, `work/` 857 MB |
| happy4 | 1 GB | project `sounds/` 320 MB, `work/` 613 MB |

The cause: every outside file a song uses (an audio clip, the files a kit or sampler is built from) is copied into
the project's `sounds/` so the project keeps playing if the work folder goes. Nothing is shared, so the same
upright-bass note can exist four times on disk.

## The design

1. **One store for every sound file.** `library/store/<hash>.flac`, named by content, so a file is kept once
   however many songs use it. Library entries (`lib:violins-long@1`) name their files by hash, and so does
   everything else a song plays: audio clips, the files behind a project's own kit or sampler, `create_sound`
   one-shots. A song refers to a loose file as `store:<hash>`.
2. **Bringing a file in puts it in the store, not the project.** `set_clip`, `add_kit`, `add_sampler`,
   `apply_song_change` and the package convert an outside file to FLAC once, check it, and add it to the store.
   APFS clones are used where possible, so moving files in uses no extra disk. The project's `sounds/` folder is
   no longer written.
3. **A project's own kits and samplers stay small.** Its `library.json` keeps the definitions (rows, zones, roots),
   pointing at store hashes. They aren't in the catalog until `save_sound` names them, so the catalog holds only
   sounds someone meant to reuse.
4. **Prepared instruments become library entries.** An agent that trims or re-pitches a download builds a sampler or
   kit from it and calls `save_sound`. The next agent finds it with `search_sounds` instead of preparing it again.
   The skill says: download into `library/downloads/<name>/`, prepare in a scratch folder, `save_sound`, then delete
   the scratch copies. The work folder keeps scripts and notes, not audio.
5. **Exports stay in the project's `exports/`**: they are what the person made.
6. **Recorded takes stay in the project (recommended).** The person's own playing is unique and only belongs to
   that song. Keeping it in the project means clearing the library can never lose a performance. The alternative
   is to put takes in the store too, so no project holds any audio at all.
7. **Nothing in the store is deleted on its own.** Songs can be moved or kept on other disks, so a file no known
   song uses is not proof that no song uses it. `sj library unused` lists such files with their sizes, and the
   person removes them.
8. **Sharing a song** (`File > Gather sounds`, `gather_sounds`) copies only the store files and entries that song
   uses into the project. That is the one time sound is copied into a project.

## Moving the existing projects

One command per project, `sj library adopt PROJECT`, run on happy!, happy3, happy4 and Blue Hour Ferry one at a time:

1. Every file in `sounds/` (and happy!'s `audio/` takes, which an agent made, not the person) goes into the store.
   It is cloned, not copied, and checked against its hash.
2. `library.json` and the clips are repointed from `sounds/...` and absolute paths to `store:<hash>`. This is one
   new song version, so it can be undone.
3. A copy of the project is rendered before and after. Loudness per section and peak must match.
4. Only then is `sounds/` removed.
5. The jazz agent's instruments (Iowa upright bass and trumpet, the trimmed Salamander piano, archtop, brushes) and
   the happy kits become catalog entries with `save_sound`, made from the files already in the store.
6. The agents' audio copies in the work folders (`milesAI/samples`, `piano-lite`, `downloads`; `happy*/work` stems
   and renders) are deleted **after you OK the list**. Scripts, notes and exports stay.

Expected: Blue Hour Ferry.sj goes from 305 MB to about 1 MB, plus its 56 MB export. The four folders go from about
5 GB to about 300 MB of exports, mp3s and scripts. The library gains only the files no other song already has,
about 0.9 GB.

## Order

1. Part 3 as briefed: store, `lib:` names, search, `save_sound`, gather. The library worker is on it until 15:00.
2. `store:` names for loose files and the import change (2–3). Its tests: no file appears in `sounds/`, the same
   file brought in twice is stored once, and a gathered project plays with the library moved away.
3. `sj library adopt` and `sj library unused`, tested on copies.
4. Migrate the four projects, one render at a time, comparing as above.
5. Skill, README and guide: where downloads and prepared sounds go, and what stays in a work folder.
