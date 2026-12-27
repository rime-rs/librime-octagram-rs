import sys,mmap,struct,random,functools,collections
model,out=sys.argv[1:3]; rng=random.Random(58103)
f=open(model,'rb'); mm=mmap.mmap(f.fileno(),0,access=mmap.ACCESS_READ)
_,sections,text=struct.unpack_from('<32sQQ',mm)
pos=48+40*sections+((text+3)&~3)
ranges=[]
for i in range(sections):
 size=struct.unpack_from('<Q',mm,48+40*i)[0];ranges.append((pos,size//4));pos+=size
def offset(u): return (u>>10)<<((u&512)>>6)
@functools.lru_cache(maxsize=80000)
def children(base):
 return [(b,base^b, a[base^b]) for b in range(1,256) if base^b<count and a[base^b]&0x800000ff==b]
def decode(key):
 s=[]; i=0
 try:
  while i<len(key):
   b=key[i];i+=1
   if b<0x80:u=b
   elif b>=0xe0:
    n=b&15
    if n==0:u=0
    elif n==1: u=(key[i]-0x40)<<8;i+=1
    elif n<=4:
     u=0
     for _ in range(n):
      z=key[i];i+=1
      if z<0x80:return None
      u=(u<<7)|(z&127)
    else:return None
   else:
    u=((b-0x40)<<8)|key[i];i+=1
   if 0xd800<=u<=0xdfff:return None
   s.append(chr(u))
  return ''.join(s)
 except (IndexError,ValueError):return None
sample=set()
for pos,count in ranges:
 a=memoryview(mm)[pos:pos+4*count].cast('I')
 children.cache_clear()
 local=set(); attempts=0
 while len(local)<3000 and attempts<30000:
  attempts+=1; base=offset(a[0]); key=bytearray()
  for _ in range(32):
   kids=children(base)
   if not kids:break
   b,node,u=rng.choice(kids);key.append(b);base=node^offset(u)
   if u&256 and (not children(base) or rng.random()<0.55):
    text=decode(key)
    if text and 2<=len(text)<=8 and all(c.isprintable() and c!='$' for c in text):local.add(text);break
 print(pos,count,len(local),attempts,flush=True);sample.update(local)
q=[]
for s in sorted(sample):
 i=rng.randint(1,len(s)-1);q.append((s[:i],s[i:],rng.randrange(2)));q.append(('这是'+s[:i],s[i:]+'啊',rng.randrange(2)))
 for _ in range(1):q.append((s[:i],rng.choice(['🤣','不存在的拼写','你','abc','𠀀','中华人民共和国']),rng.randrange(2)))
phrases=['中华人民共和国','今天天气很不错','你好世界','输入法候选词语','小狼毫输入法','万象拼音输入方案','我们一起去吃饭','我喜欢使用开源软件','人工智能技术发展','现代计算机科学','中国人民大学','这是一条测试语句','我想看看性能提升','亲爱的朋友们','工作和学习','电脑系统运行正常','日语日本語中国語','한국어你好','混合English和中文','今天🌈真好','\x00abc中国','香港繁體中文']
for p in phrases:
 for i in range(len(p)+1):
  for rear in (0,1):q.append((p[:i],p[i:],rear))
for _ in range(2000):
 s=rng.choice(phrases);t=rng.choice(phrases);i=rng.randrange(len(s)+1);j=rng.randrange(len(t)+1);q.append((s[:i],t[j:],rng.randrange(2)))
rng.shuffle(q)
with open(out,'w') as o:
 for c,w,r in q:o.write(c.encode().hex()+'\t'+w.encode().hex()+'\t'+str(r)+'\n')
print('model units:',count,'offset:',pos,'model keys sampled:',len(sample),'attempts:',attempts,'queries:',len(q),'cache:',children.cache_info())
