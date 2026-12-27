"""Cut a Rust source into top-level items; `verus! { }` blocks at top level are opened."""
import re
def skip(t,i):
    """index after a comment/string/char at i, or None"""
    if t.startswith('//',i):
        j=t.find('\n',i); return len(t) if j<0 else j
    if t.startswith('/*',i): return t.index('*/',i)+2
    m=re.compile(r'(?:b|c)?r(#*)"').match(t,i)
    if m and (i==0 or not (t[i-1].isalnum() or t[i-1]=='_')): return t.index('"'+m[1],m.end())+1+len(m[1])
    if t[i]=='"':
        j=i+1
        while t[j]!='"': j+=2 if t[j]=='\\' else 1
        return j+1
    if t[i]=="'":
        m=re.compile(r"'(?:\\.[^']*|[^\\'])'").match(t,i)
        if m: return m.end()
    return None
def close(t,i):
    """index after the bracket that closes the one at i"""
    d=0
    while True:
        s=skip(t,i)
        if s: i=s; continue
        if t[i] in '([{': d+=1
        elif t[i] in ')]}':
            d-=1
            if d==0: return i+1
        i+=1
def items(t,inside=False):
    out=[];i=0;n=len(t)
    while i<n:
        start=i
        # leading blanks, comments, attributes
        while i<n:
            if t[i].isspace(): i+=1; continue
            if t.startswith('//',i): i=skip(t,i); continue
            m=re.compile(r'#!?\[').match(t,i)
            if m:
                e=close(t,m.end()-1)
                if t[i:i+2]=='#!' : i=e; out.append((t[start:i],inside,'inner','')); start=i; continue
                i=e; continue
            break
        if i>=n:
            if t[start:].strip(): out.append((t[start:],inside,'tail',''))
            break
        m=re.compile(r'(?:::vstd::prelude::)?verus!\s*\{').match(t,i)
        if m:
            e=close(t,m.end()-1)
            if t[start:i].strip(): out.append((t[start:i],inside,'lead',''))
            out+=items(t[m.end():e-1],True); i=e; continue
        head=i
        # to the end of item: ';' at depth 0 or '}' that closes a block of the item
        is_use=re.compile(r'(pub(\([a-z]+\))?\s+)?(broadcast\s+)?use\b').match(t,i)
        is_let=re.compile(r'(pub(\([a-z]+\))?\s+)?(const(?!\s+(unsafe\s+)?(extern[^{(]*)?fn)|static|type|exec\s+static)\b').match(t,i)
        mac=re.compile(r'(core::arch::)?\w+!\s*(\w+\s*)?[({\[]').match(t,i)
        if mac:
            i=close(t,mac.end()-1)
            if i<n and t[i]==';': i+=1
        else:
            clause=False
            while True:
                s=skip(t,i)
                if s: i=s; continue
                if t[i] in '([': i=close(t,i); continue
                if t[i]=='{':
                    e=close(t,i)
                    if is_use or is_let: i=e; continue
                    # a block in requires/ensures is followed by , or another word; the body ends the item
                    k=e
                    while k<n and t[k].isspace(): k+=1
                    before=t[head:i].rstrip()
                    if re.search(r'\bfn\b',t[head:i]) and (k<n and (t[k] in ',&|=<>+-.*)' and not t.startswith('//',k) or t.startswith('else',k)) or (k<n and t[k]=='{' )):
                        i=e; continue
                    i=e; break
                if t[i]==';': i+=1; break
                i+=1
        text=t[start:i]; h=t[head:i]
        m=re.search(r'\b(fn|struct|enum|trait|mod|const|static|type|union)\s+(\w+)',h) 
        if h.startswith(('impl','unsafe impl')): kind,name='impl',re.sub(r'\s+',' ',h.split('{')[0]).strip()
        elif is_use: kind,name='use',''
        elif mac: kind,name='macro',re.match(r'(?:core::arch::)?(\w+)!\s*(\w*)',h)[0]
        elif re.match(r'(unsafe\s+)?extern\s+"C"\s*\{',h): kind,name='extern',''
        elif m: kind,name=m[1],m[2]
        else: kind,name='?',h[:40]
        out.append((text,inside,kind,name))
    return out
if __name__=='__main__':
    import sys
    for x,v,k,n in items(open(sys.argv[1]).read()): print('V' if v else ' ',k,n, len(x), '' if k!='?' else repr(x[:80]))
