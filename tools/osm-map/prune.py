"""Drops the roads outside the largest network, as `harness map check` reports them, until one is left."""
import json, re, subprocess, sys
path = sys.argv[1]
for _ in range(6):
    out = subprocess.run(['cargo', 'run', '-q', '-p', 'harness', '--release', '--', 'map', 'check', path],
                         capture_output=True, text=True, encoding='utf-8').stdout
    m = re.search(r'roads: form \d+ separate networks: (.*); join them', out)
    if not m:
        print(out)
        break
    nets = [n.split(', ') for n in re.findall(r'\[([^\]]*)\]', m.group(1))]
    nets.sort(key=len, reverse=True)
    drop = {x for n in nets[1:] for x in n}
    doc = json.load(open(path, encoding='utf-8'))
    before = len(doc['roads'])
    gone = [r for r in doc['roads'] if r['id'] in drop or r.get('name') in drop]
    doc['roads'] = [r for r in doc['roads'] if not (r['id'] in drop or r.get('name') in drop)]
    print(f"dropped {before - len(doc['roads'])}:", ', '.join(f"{r['class']}{'/' + r['name'] if 'name' in r else ''}" for r in gone if r['class'] != 'path'))
    json.dump(doc, open(path, 'w', encoding='utf-8'), ensure_ascii=False, indent=1)
