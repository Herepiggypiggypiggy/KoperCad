import re,subprocess,sys,collections
def lex(t):
    i=0;n=len(t);S=[];C=[]
    while i<n:
        c=t[i]
        if t.startswith('//',i):
            j=t.find('\n',i); j=n if j<0 else j
            line=t[i:j]
            if not line.startswith('///') and not line.startswith('//!'): C.append(line.strip())
            i=j
        elif t.startswith('/*',i):
            j=t.find('*/',i)+2; C.append(t[i:j]); i=j
        elif c=='r' and re.match(r'r#*"',t[i:i+4]):
            m=re.match(r'r(#*)"',t[i:]); h=m.group(1); end='"'+h
            j=t.find(end,i+len(m.group(0)))+len(end); S.append(t[i:j]); i=j
        elif c=='"':
            j=i+1
            while t[j]!='"':
                j+=2 if t[j]=='\\' else 1
            S.append(t[i:j+1]); i=j+1
        elif c=="'":
            m=re.match(r"'(\\.[^']*|[^'\\])'",t[i:])
            if m: i+=len(m.group(0))
            else: i+=1
        else: i+=1
    return collections.Counter(S),collections.Counter(C)
path=sys.argv[1]
new=open(path).read()
old=subprocess.check_output(['git','show','origin/main:'+path]).decode()
(os_,oc),(ns,nc)=lex(old),lex(new)
print("strings gone",dict(os_-ns),"new",dict(ns-os_))
print("comments gone",dict(oc-nc),"new",dict(nc-oc))
