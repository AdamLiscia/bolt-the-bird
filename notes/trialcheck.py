#!/usr/bin/env python3
"""trialcheck.py [REPO] [MERGE]: what a clean git merge can still get wrong. Read only.
Compares a merge commit (default HEAD) with both parents and their base. Uncommitted: trialcheck.py REPO WORK OURS THEIRS.
`--lost`: only check 9 (works with several merge bases too).
Each line starts with a level: BAD (wrong for certain), LOOK (read it), NOTE (for the record).
 1 leftovers     conflict markers
 2 defined twice fields, enum variants, fns, consts, mods; a fn called but defined nowhere
 3 both changed  the same function changed by both sides, with the distance between the changes; a base line one side
                 removed or replaced that is still there, or that the other side copied elsewhere
 4 called twice  the same statement twice in a function where each parent had it once at most
 8 reached from both sides: each side added a way to call the same older helper in one function (an effect twice?);
   both replaced: both sides stopped using a helper, each for its own new one (which must win everywhere)
 9 lines lost    a line that a parent added (or both had) is in the function, or in the file outside functions, less often than
                 both sides' changes together give: BAD fewer than in one parent, LOOK fewer than the sum (both may have added
                 the same line, or a resolution dropped a shared one, such as `continue;` or the head of a match arm);
                 a file only one side changed that isn't as that side has it
 5 replaced      a helper one side stopped using somewhere, while the other side has new calls to it
 6 match arms    the same pattern twice in one function, more often than in either parent; an arm after `_ =>`
 7 numbers       own trigger numbers (1 << 20 and up): two constants with one value, open ranges
 8 tokens        keys twice in GROWN_TOKENS, keys without a definition, base order changed
 9 cards         a card in two script files or two lists; script modules not in the lists
"""
import collections, os, re, subprocess, sys
only_lost = '--lost' in sys.argv
a = [x for x in sys.argv[1:] if x != '--lost']
repo = a[0] if a else '.'
rev = a[1] if len(a) > 1 else 'HEAD'
def git(*x):
    r = subprocess.run(['git', '-C', repo, *x], capture_output=True, text=True, errors='replace')
    return r.stdout
if rev == 'WORK':
    ours, theirs = a[2], a[3]
else:
    p = git('rev-list', '--parents', '-n1', rev).split()
    if len(p) != 3: sys.exit(f'{rev} is not a merge of two commits')
    ours, theirs = p[1:]
base = git('merge-base', ours, theirs).split()[0]
n = collections.Counter()
def say(level, kind, text):
    n[level] += 1; print(f'{level:4} {kind}: {text}')
def show(r, f):
    if r == 'WORK':
        q = os.path.join(repo, f)
        return open(q, encoding='utf-8', errors='replace').read() if os.path.exists(q) else ''
    return git('show', f'{r}:{f}')
def names(r):
    return set(git('diff', '--name-only', base, r).split('\n')) - {''}
fo, ft = names(ours), names(theirs)
both = sorted(fo & ft)
rust = sorted(f for f in fo | ft if f.endswith('.rs'))
print(f'# {rev}: ours {ours[:8]} theirs {theirs[:8]} base {base[:8]}; {len(both)} files changed by both')

def fns(t):
    """name -> list of (first line, body lines); by indentation, which cargo fmt guarantees."""
    out = collections.defaultdict(list); L = t.split('\n'); i = 0; owner = ''
    while i < len(L):
        m = re.match(r'^(?:impl|mod|pub mod)\b.*?(\w+)[^\w]*\{$', L[i])
        if m: owner = m[1]
        m = re.match(r'^(\s*)(?:pub(?:\([^)]*\))? )?(?:const )?(?:unsafe )?fn (\w+)', L[i])
        if m:
            j = i
            while j < len(L) and not (L[j].startswith(m[1] + '}') and len(L[j].rstrip()) == len(m[1]) + 1):
                if L[j].rstrip().endswith((';', '}')) and j == i: break
                j += 1
            out[f'{owner}::{m[2]}' if m[1] else m[2]].append((i + 1, L[i:j + 1])); i = j
        i += 1
    return out
txt = {}
def T(r, f):
    if (r, f) not in txt: txt[r, f] = show(r, f)
    return txt[r, f]
F = {}
def fn(r, f):
    if (r, f) not in F: F[r, f] = fns(T(r, f))
    return F[r, f]

# 9
bases = git('merge-base', '--all', ours, theirs).split()
norm = lambda x: collections.Counter(' '.join(re.sub(r'\s//.*', '', l).split()) for l in x)
def outside(r, f):
    L = T(r, f).split('\n'); drop = set()
    for v in fn(r, f).values():
        for at, b in v: drop.update(range(at - 1, at - 1 + len(b)))
    return [l for i, l in enumerate(L) if i not in drop]
def most(xs):
    c = collections.Counter()
    for x in xs: c |= x
    return c
def short(cb, co, ch, cm):
    out = {}
    for s in set(co) | set(ch):
        if not s or s.startswith('//'): continue
        want = max(0, co[s] + ch[s] - cb[s])
        low = min(want, max(co[s], ch[s])) if co[s] >= cb[s] and ch[s] >= cb[s] else want
        if cm[s] < want: out[s] = cm[s], want, cm[s] < low
    return out
def lost(f):
    whole = short(most(norm(T(b, f).split('\n')) for b in bases), *(norm(T(r, f).split('\n')) for r in (ours, theirs, rev)))
    if not whole: return
    O, H, M = (fn(r, f) for r in (ours, theirs, rev)); told = set()
    body = lambda z, k: norm(l for _, v in z.get(k, []) for l in v)
    parts = [(f'{f}:{M[k][0][0] if k in M else "gone"} {k}', short(most(body(fn(b, f), k) for b in bases), body(O, k), body(H, k), body(M, k))) for k in sorted(set(O) | set(H))]
    parts.append((f'{f} outside functions', short(most(norm(outside(b, f)) for b in bases), *(norm(outside(r, f)) for r in (ours, theirs, rev)))))
    parts = [(w, {s: v for s, v in d.items() if s in whole}) for w, d in parts]
    for w, d in parts: told |= set(d)
    parts.append((f'{f} (whole file)', {s: v for s, v in whole.items() if s not in told}))
    for w, d in parts:
        for lv, kind, bad in (('BAD', 'lines lost', True), ('LOOK', 'lines fewer', False)):
            x = sorted(f'`{s[:110]}` {v[0]} of {v[1]}' for s, v in d.items() if v[2] == bad)
            if x: say(lv, kind, f'{w}: ' + '; '.join(x[:12]) + (f' and {len(x) - 12} more' if len(x) > 12 else ''))
for f in sorted(fo ^ ft):
    x = ours if f in fo else theirs
    if len(bases) == 1 and f.endswith('.rs') and T(rev, f) != T(x, f): say('LOOK', 'one side only', f'{f}: only {"ours" if f in fo else "theirs"} changed it, but the merge has something else')
for f in both if len(bases) == 1 else rust:
    if f.endswith('.rs'): lost(f)
for f in rust:
    d = [T(r, f).count('{') - T(r, f).count('}') for r in (ours, theirs, rev)]
    if d[2] not in d[:2] and T(rev, f): say('BAD', 'braces', f'{f}: {d[2]:+} open, in the parents {d[0]:+} and {d[1]:+}')
if only_lost: sys.exit()

# 1
for f in both:
    for i, l in enumerate(T(rev, f).split('\n'), 1):
        if re.match(r'^(<<<<<<< |>>>>>>> |\|\|\|\|\|\|\| |=======$)', l): say('BAD', 'marker', f'{f}:{i}')

# 2
def items(t):
    """(kind, owner, name) of fields, variants and top-level items"""
    out = collections.Counter(); own = None
    for l in t.split('\n'):
        m = re.match(r'^(?:pub(?:\([^)]*\))? )?(struct|enum) (\w+)[^;]*\{$', l)
        if m: own = m[2], m[1]; continue
        if l.startswith('}'): own = None
        if own:
            m = re.match(r'^    (?:pub(?:\([^)]*\))? )?(\w+)' + (r':' if own[1] == 'struct' else r'\s*[,({=]'), l)
            if m: out[own[1], own[0], m[1]] += 1
        m = re.match(r'^(?:pub(?:\([^)]*\))? )?(mod|const|static|struct|enum|trait|type) (\w+)', l)
        if m: out[m[1], '', m[2]] += 1
        m = re.match(r'^pub use (.*);$', l)
        if m: out['use', '', m[1]] += 1
    return out
for f in both:
    if not f.endswith('.rs'): continue
    im, io, it = items(T(rev, f)), items(T(ours, f)), items(T(theirs, f))
    for k, c in im.items():
        if c > 1 and c > max(io[k], it[k]): say('BAD', 'defined twice', f'{f}: {" ".join(x for x in k if x)} x{c}')
    for k in (set(io) | set(it)) - set(im):
        ib = items(T(base, f))
        if k not in ib: say('BAD', 'lost', f'{f}: {" ".join(x for x in k if x)} is in one parent and not in the merge')
core = [x for x in git('ls-tree', '-r', '--name-only', theirs if rev == 'WORK' else rev, 'engine/bolt-core/src').split('\n') if x.endswith('.rs')]
core = sorted(set(core) | set(x for x in rust if x.startswith('engine/bolt-core/src')))
defs = collections.defaultdict(list); calls = collections.defaultdict(list)
for f in core:
    for i, l in enumerate(T(rev, f).split('\n'), 1):
        m = re.match(r'^    (?:pub(?:\([^)]*\))? )?(?:const )?fn (\w+)\(\s*(?:&?(?:mut )?self|$)', l)
        if m: defs[m[1]].append(f'{f}:{i}')
        for c in re.findall(r'\bself\.(\w+)\(', l): calls[c].append(f'{f}:{i}')
allfn = set(re.findall(r'\bfn (\w+)', '\n'.join(T(rev, f) for f in core)))
allfields = set(re.findall(r'\b(\w+):', '\n'.join(T(rev, f) for f in core)))
for c, at in calls.items():
    if c not in allfn and re.match(r'(w\d|lp|grp|mp|g\d|t\d|grow)', c) and c not in allfields: say('BAD', 'no such fn', f'{c} called at {", ".join(at[:3])}')
for f in both:
    if f.endswith('.rs'):
        for k, v in fn(rev, f).items():
            c = len(v)
            if c > 1 and c > max(len(fn(ours, f).get(k, [])), len(fn(theirs, f).get(k, []))): say('BAD', 'defined twice', f'{f}: fn {k}')

# 3, 4, 6
import difflib
def hunks(b, x):
    return [(i1, i2, x[j1:j2]) for tag, i1, i2, j1, j2 in difflib.SequenceMatcher(None, b, x, autojunk=False).get_opcodes() if tag != 'equal']
def fast(b, x):
    """hunks as difflib, from git's own diff when the function is long"""
    if len(b) * len(x) < 4_000_000: return hunks(b, x)
    import tempfile
    with tempfile.NamedTemporaryFile('w', delete=False) as p, tempfile.NamedTemporaryFile('w', delete=False) as q:
        p.write('\n'.join(b) + '\n'); q.write('\n'.join(x) + '\n')
    d = subprocess.run(['diff', p.name, q.name], capture_output=True, text=True).stdout; os.unlink(p.name); os.unlink(q.name)
    out = []; cur = None
    for l in d.split('\n'):
        m = re.match(r'^(\d+)(?:,(\d+))?([acd])(\d+)', l)
        if m:
            s, e = int(m[1]), int(m[2] or m[1])
            cur = (s, s, []) if m[3] == 'a' else (s - 1, e, []); out.append(cur)
        elif l.startswith('> '): cur[2].append(l[2:])
        elif l == '>': cur[2].append('')
    return out
trivial = re.compile(r'^\s*([)\]}>;,]*|else \{|\} else \{|return;|continue;|break;|_ => \{\}|//.*|None|false|true|return (true|false);)?\s*$')
for f in both:
    if not f.endswith('.rs'): continue
    B, O, H, M = (fn(r, f) for r in (base, ours, theirs, rev))
    for k in M:
        if len(M[k]) > 1 or k not in B or k not in O or k not in H or len(B[k]) > 1: continue
        b, o, t, m = B[k][0][1], O[k][0][1], H[k][0][1], M[k][0][1]; at = f'{f}:{M[k][0][0]} {k}'
        co, ch, cm, cb = (collections.Counter(x.strip() for x in y) for y in (o, t, m, b))
        if b != o and b != t:
            ho, ht = fast(b, o), fast(b, t); d = None
            for x in ho:
                for y in ht:
                    g = max(0, max(x[0], y[0]) - min(x[1], y[1]))
                    if d is None or g < d[0]: d = (g, x, y)
            near = d[0] <= 12 or len(b) <= 60
            say('LOOK' if near else 'NOTE', 'both changed', f'{at} ({len(b)} lines; closest changes {d[0]} lines apart)')
            if near:
                for who, h in (('ours', d[1]), ('theirs', d[2])):
                    say('NOTE', '  ' + who, f'-{h[1] - h[0]} ' + ' / '.join(x.strip() for x in h[2][:6])[:300])
            for who, hh, own_, other in (('ours', ho, co, ch), ('theirs', ht, ch, co)):
                for i1, i2, new in hh:
                    for l in b[i1:i2]:
                        s = l.strip()
                        if trivial.match(l) or len(s) < 12: continue
                        w = sum(x.strip() == s for x in new)
                        if w == 0 and cm[s] > own_[s] and other[s] <= cb[s]: say('LOOK', 'removed, still there', f'{at}: {who} removed `{s[:140]}`')
                        elif other[s] > cb[s]: say('LOOK', 'removed, copied by the other side', f'{at}: {who} changed `{s[:140]}`')
        for s, c in cm.items():
            if c > 1 and c > max(co[s], ch[s]) and not trivial.match(s) and re.search(r'self\.|retain|return |=>', s):
                arm = '=>' in s
                if arm and re.match(r'^[a-z_0-9]+ =>', s): continue
                say('LOOK', 'arm twice' if arm else 'called twice', f'{at}: x{c} `{s[:140]}`')
        L = m
        if b != m:
            for i, l in enumerate(L):
                q = re.match(r'^(\s*)_ => ', l)
                if q:
                    for z in L[i + 1:]:
                        if re.match(rf'^{q[1]}\}}', z) and l.rstrip().endswith('{'): continue
                        ind = len(z) - len(z.lstrip())
                        if z.strip() and ind < len(q[1]): break
                        if ind == len(q[1]) and '=>' in z and z.strip() not in cb: say('LOOK', 'after `_ =>`', f'{at}: `{z.strip()[:120]}`')

# 5
def callcount(t): return collections.Counter(re.findall(r'\b(?:self\.|Game::)(\w+)\(', t))
tot = {}
for r in (base, ours, theirs):
    c = collections.Counter()
    for f in core: c += callcount(T(r, f) if (r, f) in txt or f in fo | ft else T(base, f))
    tot[r] = c
for who, x, y in (('ours', ours, theirs), ('theirs', theirs, ours)):
    for f in (fo if x == ours else ft):
        if not f.endswith('.rs') or not f.startswith('engine/bolt-core'): continue
        cb, cx = callcount(T(base, f)), callcount(T(x, f))
        for h in cb:
            if tot[base][h] <= 60 and cx[h] < cb[h] and tot[y][h] > tot[base][h]:
                new = [f'{g}' for g in (ft if x == ours else fo) if g.endswith('.rs') and callcount(T(y, g))[h] > callcount(T(base, g))[h]]
                say('LOOK', 'replaced', f'{h}: {who} uses it {cb[h] - cx[h]} times less in {f}; the other side has new calls in {", ".join(new)}')

# 8
def bodies(r, files):
    out = collections.defaultdict(str)
    for f in files:
        if f.endswith('.rs') and f.startswith('engine/bolt-core'):
            for k, v in fn(r, f).items():
                for x in v: out[k.split('::')[-1]] += '\n'.join(re.sub(r'//.*', '', l) for l in x[1]) + '\n'
    return out
bb = set(re.findall(r'\bfn (\w+)', '\n'.join(T(base, f) for f in core)))
newfn = {}
for r, fs in ((ours, fo), (theirs, ft)): newfn[r] = {k: callcount(v) for k, v in bodies(r, fs).items() if k not in bb}
def reach(r, cnt, depth=3):
    """base function -> how the added calls get to it"""
    out = {}
    def go(h, via, d):
        if h in newfn[r]:
            if d and h not in via:
                for z in newfn[r][h]: go(z, via + (h,), d - 1)
        else: out.setdefault(h, via)
    for h in cnt: go(h, (), depth)
    return out
for f in both:
    if not f.endswith('.rs') or not f.startswith('engine/bolt-core'): continue
    B, O, H, M = (fn(r, f) for r in (base, ours, theirs, rev))
    for k in M:
        if not all(len(z.get(k, [])) == 1 for z in (B, O, H)) or len(B[k][0][1]) > 700: continue
        c = [callcount('\n'.join(z[k][0][1])) for z in (B, O, H)]
        if c[1] == c[0] or c[2] == c[0]: continue
        ro, rt = reach(ours, c[1] - c[0]), reach(theirs, c[2] - c[0])
        for h in sorted(set(ro) & set(rt)):
            if tot[base][h] <= 40 and (ro[h] or rt[h]):
                w = lambda v: ' > '.join(v + (h,)) if v else h
                say('LOOK', 'reached from both sides', f'{f}:{M[k][0][0]} {k}: ours adds {w(ro[h])}; theirs adds {w(rt[h])}')
less2 = []
for x, fs in ((ours, fo), (theirs, ft)):
    c = collections.Counter()
    for f in fs:
        if f.endswith('.rs') and f.startswith('engine/bolt-core'): c += callcount(T(base, f)) - callcount(T(x, f))
    less2.append(c)
for h in tot[base]:
    if tot[base][h] > 60 or not (tot[ours][h] or tot[theirs][h]): continue
    less = [c[h] for c in less2]
    if not all(less): continue
    wrap = [[n_ for n_, b in newfn[x].items() if b[h]] for x in (ours, theirs)]
    if all(wrap):
        for who, w in zip(('ours', 'theirs'), wrap):
            for n_ in w: say('LOOK', 'both replaced', f'{h}: {who} by {n_}, still called at {", ".join(calls.get(n_, [])[:6]) or "no place"}')

# 7
consts = collections.defaultdict(list)
def val(e):
    e = re.sub(r'(usize|u32|u64|_)\b', '', e)
    if not re.fullmatch(r'[\d\s()+<\-*]+', e): return None
    try: return eval(e)
    except Exception: return None
for f in core:
    for i, l in enumerate(T(rev, f).split('\n'), 1):
        m = re.match(r'^\s*(?:pub(?:\([^)]*\))? )?const (\w+): usize = (.*);', l)
        if m and (v := val(m[2])) is not None and v >= 1 << 20: consts[v].append(f'{m[1]} {f}:{i}')
for v, w in sorted(consts.items()):
    if len(w) > 1: say('LOOK', 'number twice', f'{v:#x}: {"; ".join(w)}')
big = {x.split()[0] for w in consts.values() for x in w}
for f in core:
    for i, l in enumerate(T(rev, f).split('\n'), 1):
        m = re.search(r'\b\w+ >= (?:\w+::)*(\w+)\b', l)
        if m and m[1] in big and not re.search(r'&&.*<|contains', l): say('LOOK', 'open range', f'{f}:{i} `{l.strip()[:120]}`')

# 8
S = 'engine/bolt-cards/src/scripts.rs'
def tok(t):
    i = t.find('const GROWN_TOKENS'); j = t.find('];', i)
    return re.findall(r'^\s*"([^"]+)"', t[i:j], re.M) if i >= 0 else []
tm, tb, to, tt = (tok(T(r, S)) for r in (rev, base, ours, theirs))
for k, c in collections.Counter(tm).items():
    if c > 1: say('BAD', 'token twice', k)
if tm[:len(tb)] != tb: say('LOOK', 'token order', 'the base keys are no longer first and in order')
for who, x in (('ours', to), ('theirs', tt)):
    for k in set(x) - set(tm): say('BAD', 'token lost', f'{k} ({who})')
    pos = [tm.index(k) for k in x if k in tm]
    if pos != sorted(pos): say('LOOK', 'token order', f'differs from {who}')
body = T(rev, S)
i = body.find('fn grown_token_def')
gd = body[i:body.find('\n}\n', i)]
arms = collections.Counter(re.findall(r'^        "([^"]+)"(?: \|.*)? =>', gd, re.M))
for k in tm:
    if gd and f'"{k}"' not in gd: say('LOOK', 'token without a definition', k)
for k, c in arms.items():
    if c > 1: say('BAD', 'token defined twice', k)
if tm: print(f'# tokens: {len(tm)}; the limit is in the lookup by key')

# 9
sc = [S] + [x for x in git('ls-tree', '-r', '--name-only', theirs if rev == 'WORK' else rev, 'engine/bolt-cards/src/scripts').split('\n') if x.endswith('.rs')]
sc = sorted(set(sc) | {x for x in rust if x.startswith('engine/bolt-cards/src/scripts')})
card = collections.defaultdict(set); lists = collections.defaultdict(list); lib = T(rev, 'engine/bolt-cards/src/lib.rs')
own = {}
for f in sc:
    t = T(rev, f)
    for l in t.split('\n'):
        m = re.match(r'^        ("[^"]+"(?:\s*\|\s*"[^"]+")*)\s*=>\s*(s\(|Some|\{|lane)', l)
        if m and not l.lstrip().startswith('//'):
            for c in re.findall(r'"([^"]+)"', m[1]):
                if c not in tm: card[c].add(f)
    for m in re.finditer(r'const (\w*SCRIPTED\w*): &\[&str\] = &\[(.*?)\];', t, re.S):
        own[m[1]] = f
        for c in re.findall(r'^\s*"((?:[^"\\]|\\.)+)"|(?<=\[)"((?:[^"\\]|\\.)+)"|, "((?:[^"\\]|\\.)+)"', re.sub(r'//.*', '', '[' + m[2]), re.M): lists[next(x for x in c if x)].append(m[1])
for c, w in lists.items():
    if len(w) > 1: say('BAD', 'card in two lists', f'{c}: {", ".join(w)}')
for c, w in card.items():
    if len(w) > 1 and (len(lists.get(c, [])) != 1 or True): say('LOOK', 'card in two script files', f'{c}: {", ".join(os.path.basename(x) for x in sorted(w))}')
for k, f in own.items():
    if f != S and f in fo | ft:
        if body.count(k) < 2: say('BAD', 'list not wired', f'{k} is missing in scripts.rs (`pub use` and the table)')
        if k not in lib: say('LOOK', 'list not in the test list', f'{k} is missing in bolt-cards/src/lib.rs')
        mod = os.path.basename(f)[:-3]
        c = len(re.findall(rf'\b{mod}::script\(', body))
        if c != 1: say('BAD', 'script module', f'{mod}::script is called {c} times in scripts.rs')
print('# ' + ', '.join(f'{k} {n[k]}' for k in ('BAD', 'LOOK', 'NOTE')))
sys.exit(1 if n['BAD'] else 0)
