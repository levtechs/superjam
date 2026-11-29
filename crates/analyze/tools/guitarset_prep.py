"""Flattens GuitarSet .jams annotations into one small JSON per excerpt for the Rust evaluators.
usage: python3 -I guitarset_prep.py <annotation_dir> <out_dir>"""
import json, os, sys
src, out = sys.argv[1], sys.argv[2]
os.makedirs(out, exist_ok=True)
n = 0
for f in sorted(os.listdir(src)):
    if not f.endswith('.jams'):
        continue
    j = json.load(open(os.path.join(src, f)))
    r = {'name': f[:-5], 'notes': [], 'chords': [], 'beats': [], 'downbeats': []}
    chord_ann = 0
    for a in j['annotations']:
        ns = a['namespace']
        if ns == 'tempo':
            r['bpm'] = a['data'][0]['value']
        elif ns == 'key_mode':
            r['key'] = a['data'][0]['value']
        elif ns == 'beat_position':
            for d in a['data']:
                r['beats'].append(d['time'])
                if d['value']['position'] == 1:
                    r['downbeats'].append(d['time'])
        elif ns == 'chord':
            # first chord annotation = instructed (simple), second = performed (detailed)
            if chord_ann == 0:
                r['chords'] = [[d['time'], d['time'] + d['duration'], d['value']] for d in a['data']]
            chord_ann += 1
        elif ns == 'note_midi':
            for d in a['data']:
                r['notes'].append([d['time'], d['duration'], d['value']])
    r['notes'].sort()
    r['duration'] = j['file_metadata']['duration']
    json.dump(r, open(os.path.join(out, f[:-5] + '.json'), 'w'))
    n += 1
print(n, 'files')
