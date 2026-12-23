#!/usr/bin/env python3
"""enumfix.py FILE [--write]: Lane...(...Effect) entries that git's merge put into another enum than Effect
in bolt-core/src/effect.rs. With --write: moves each one, with its own comment lines, to the end of `enum Effect`."""
import re,sys
p=sys.argv[1]; L=open(p,encoding='utf-8').read().split('\n')
def enums():
    e=None; r={}
    for i,l in enumerate(L):
        m=re.match(r'pub enum (\w+)',l)
        if m: e=m[1]; r[e]=[i,None]
        elif l.startswith('}') and e: r[e][1]=i; e=None
    return r
E=enums(); bad=[]
for n,(a,b) in E.items():
    if n=='Effect': continue
    for i in range(a+1,b):
        if re.match(r'    Lane\w*\(.*Effect\)',L[i]):
            s=i
            while re.match(r'    (///|#\[|//)',L[s-1]): s-=1
            bad.append((n,s,i))
ea,eb=E['Effect']; have={m[1] for l in L[ea:eb] if (m:=re.match(r'    (\w+)',l))}
for n,s,i in bad: print(f"{n}: {L[i].strip()} ({i-s} comment lines)"+(" DOUBLE: also in Effect" if re.match(r'    (\w+)',L[i])[1] in have else ""))
if '--write' in sys.argv and bad:
    mv=[]; drop=set()
    for n,s,i in bad:
        if re.match(r'    (\w+)',L[i])[1] not in have: mv+=L[s:i+1]
        drop|=set(range(s,i+1))
    out=[]
    for i,l in enumerate(L):
        if i==eb: out+=mv
        if i not in drop: out.append(l)
    open(p,'w',encoding='utf-8',newline='\n').write('\n'.join(out)); print('moved',len(bad))
sys.exit(1 if bad else 0)
