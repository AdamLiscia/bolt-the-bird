"""usage: rowmerge.py [--repo DIR] [--base REV] [-o FILE] REV [REV ...]
Merges assets/CMD_oracle_ext.json of several revisions, always the same way: BASE's rows first, unchanged and in BASE's order,
then the rows only the REVs have, in the order given. Without -o it only checks.
Fails (exit 1) if a new row has the same name, power/toughness and colours as another row (for a token: the same words in its key,
in any order; --allow NAME lets one through), or if a REV lacks or changed one of BASE's rows."""
import argparse,json,subprocess,sys
F='assets/CMD_oracle_ext.json'
ap=argparse.ArgumentParser(); ap.add_argument('revs',nargs='+'); ap.add_argument('--repo',default='.'); ap.add_argument('--base',default='a3fa55aa606b460fc1d5dfadba0cf0f0e6e9c89b')
ap.add_argument('--allow',action='append',default=[]); ap.add_argument('-o')
a=ap.parse_args()
def raw(r): return subprocess.run(['git','-C',a.repo,'show',f'{r}:{F}'],capture_output=True,check=True).stdout.decode('utf-8')
can=lambda x: json.dumps(x,sort_keys=True,ensure_ascii=False)
def nm(x): return x.get('name') or 'token '+str(x.get('token'))
def short(x):
    if 'token' in x: return ('token',)+tuple(sorted(str(x['token']).split('_')))   # the key spells name, P/T, colours and abilities
    return ('card',x.get('name'),x.get('power'),x.get('toughness'),''.join(sorted(x.get('colors') or [])))
base=json.loads(raw(a.base)); out=list(base); seen={can(x) for x in base}; bad=[]; new=[]
for r in a.revs:
    rows=json.loads(raw(r)); have={can(x) for x in rows}
    gone=[x for x in base if can(x) not in have]
    if gone: bad.append(f'{r[:12]} lacks or changed {len(gone)} rows of the base, e.g. {gone[0].get("name")}')
    for x in rows:
        if can(x) not in seen: seen.add(can(x)); out.append(x); new.append((r,x))
s={}
for x in base: s.setdefault(short(x),[]).append(('the base',x))
for r,x in new:
    if short(x) in s and nm(x) not in a.allow: bad.append(f'double: {nm(x)} from {r[:16]} is {nm(s[short(x)][0][1])} from {s[short(x)][0][0][:16]}')
    s.setdefault(short(x),[]).append((r,x))
print(f'{len(base)} base rows + {len(new)} new = {len(out)}'); [print('FAIL',b) for b in bad]
if bad: sys.exit(1)
if a.o:
    t=json.dumps(out,indent=1); assert json.dumps(base,indent=1)==raw(a.base),'the base file is not in the usual format'
    open(a.o,'w',encoding='utf-8',newline='\n').write(t); print('written',a.o)
