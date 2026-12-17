import re,os,tomllib,glob
def table(txt,start):
    return txt
missing=[]
for f in sorted(glob.glob('iec/**/*.toml',recursive=True)):
    n='nfpa'+f[3:]
    if not os.path.exists(n): missing.append((f,n))
def gfx(lines): return "graphics = [\n"+"".join("  "+l+",\n" for l in lines)+"]\n"
custom={}
chg=open('nfpa/contacts/changeover.toml').read()
chg_g=re.search(r'graphics = \[\n(.*?)\n\]\n',chg,re.S).group(1).rstrip(",")
custom['contacts/vibration_co']=("graphics = [\n"+chg_g+',\n  { kind = "polyline", points = [[7, 4], [9, 6], [7, 8], [9, 10], [7, 12]] },\n]\n',"Vibration switch changeover contact, bars with a zigzag vibration mark.")
t1=open('nfpa/transformers/transformer_1ph.toml').read()
t1_g=re.search(r'graphics = \[\n(.*?)\n\]\n',t1,re.S).group(1).rstrip(",")
custom['transformers/transformer_isolation']=("graphics = [\n"+t1_g+',\n  { kind = "line", from = [-3, 19], to = [11, 19], stroke = "dashed" },\n  { kind = "polyline", points = [[11, 19], [16, 19], [16, 32]] },\n]\n',None)
au=[]
for x in (0,8,16):
    au.append(f'{{ kind = "line", from = [{x}, 0], to = [{x}, 6] }}')
    au.append(f'{{ kind = "line", from = [{x}, 34], to = [{x}, 40] }}')
    for i in range(14):
        au.append(f'{{ kind = "arc", center = [{x}, {7+2*i}], r = 1, start = -90, end = 90 }}')
au.append('{ kind = "line", from = [1.5, 20], to = [4.5, 20] }')
au.append('{ kind = "line", from = [9.5, 20], to = [12.5, 20] }')
au.append('{ kind = "line", from = [17.5, 20], to = [20.5, 20] }')
custom['transformers/autotransformer_3ph']=(gfx(au),None)
bat=['{ kind = "line", from = [0, 0], to = [0, 5] }','{ kind = "line", from = [-4, 5], to = [4, 5] }','{ kind = "line", from = [-2, 7], to = [2, 7] }','{ kind = "line", from = [0, 7], to = [0, 10], stroke = "dashed" }','{ kind = "line", from = [-4, 10], to = [4, 10] }','{ kind = "line", from = [-2, 12], to = [2, 12] }','{ kind = "line", from = [0, 12], to = [0, 15], stroke = "dashed" }','{ kind = "line", from = [-4, 15], to = [4, 15] }','{ kind = "line", from = [-2, 17], to = [2, 17] }','{ kind = "line", from = [0, 17], to = [0, 24] }']
custom['sources/battery_bank']=(gfx(bat),"Battery bank of series cells (long plate positive).")
for f,n in missing:
    t=open(f).read()
    key=f[4:-5]
    t=t.replace('id = "iec/','id = "nfpa/',1).replace('standard = "IEC 60617"','standard = "NFPA 79 / ANSI Y32.2"',1)
    t=re.sub(r'^keywords = \[(.*)\]$',lambda m:'keywords = ['+m.group(1)+', "nfpa", "ansi"]',t,count=1,flags=re.M)
    if key in custom:
        g,desc=custom[key]
        t=re.sub(r'graphics = \[\n.*?\n\]\n',lambda m:g,t,count=1,flags=re.S)
        if desc: t=re.sub(r'^description = ".*"$',lambda m:'description = "'+desc+'"',t,count=1,flags=re.M)
    os.makedirs(os.path.dirname(n),exist_ok=True)
    open(n,'w').write(t)
print(len(missing))
