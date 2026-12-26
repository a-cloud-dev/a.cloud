import hashlib,sys
D=sys.argv[1]
def rc4(k,d):
    s=list(range(256));j=0
    for i in range(256): j=(j+s[i]+k[i%len(k)])%256;s[i],s[j]=s[j],s[i]
    i=j=0;o=bytearray()
    for b in d: i=(i+1)%256;j=(j+s[i])%256;s[i],s[j]=s[j],s[i];o.append(b^s[(s[i]+s[j])%256])
    return bytes(o)
PAD=bytes.fromhex('28BF4E5E4E758A4164004E56FFFA01082E2E00B6D0683E802F0CA9FE6453697A')
def pdf(name,content,fonts,extra=(),user=None):
    c=content if isinstance(content,bytes) else content.encode('latin-1')
    fid=5; f=' '.join(f'/F{i+1} {fid+i} 0 R' for i in range(len(fonts)))
    objs=[b'<< /Type /Catalog /Pages 2 0 R >>',b'<< /Type /Pages /Kids [3 0 R] /Count 1 >>',f'<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << {f} >> >> /Contents 4 0 R >>'.encode(),('S',c)]+[x.encode() for x in fonts]+list(extra)
    ident=b'0123456789abcdef'; key=None; tail=b''
    if user is not None:
        u=(user.encode()+PAD)[:32]; ok=hashlib.md5((b'owner'+PAD)[:32]).digest()[:5]; O=rc4(ok,u); P=-4
        key=hashlib.md5(u+O+(P&0xffffffff).to_bytes(4,'little')+ident).digest()[:5]; U=rc4(key,PAD)
        objs.append(b'<< /Filter /Standard /V 1 /R 2 /O <'+O.hex().encode()+b'> /U <'+U.hex().encode()+b'> /P -4 >>'); tail=b' /Encrypt %d 0 R /ID [<%s> <%s>]'%(len(objs),ident.hex().encode(),ident.hex().encode())
    o=b'%PDF-1.4\n';off=[]
    for n,x in enumerate(objs,1):
        off.append(len(o))
        if isinstance(x,tuple):
            s=x[1]
            if key: s=rc4(hashlib.md5(key+n.to_bytes(3,'little')+b'\0\0').digest()[:10],s)
            x=b'<< /Length %d >>\nstream\n'%len(s)+s+b'\nendstream'
        o+=b'%d 0 obj\n'%n+x+b'\nendobj\n'
    x=len(o);o+=b'xref\n0 %d\n0000000000 65535 f \n'%(len(objs)+1)+b''.join(b'%010d 00000 n \n'%i for i in off)+b'trailer\n<< /Size %d /Root 1 0 R%s >>\nstartxref\n%d\n%%%%EOF\n'%(len(objs)+1,tail,x)
    open(f'{D}/{name}.pdf','wb').write(o)
H='<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>'
L=['The harbour opens early','and closes after dusk','when ships return home']; R=['Invoices are sent monthly','payable within thirty','days without discount']
T=lambda x,y,s:f'BT /F1 11 Tf {x} {y} Td ({s}) Tj ET\n'
pdf('columns-by-column',''.join(T(72,700-14*i,s) for i,s in enumerate(L))+''.join(T(320,700-14*i,s) for i,s in enumerate(R)),[H])
pdf('columns-by-line',''.join(T(72,700-14*i,a)+T(320,700-14*i,b) for i,(a,b) in enumerate(zip(L,R))),[H])
dif=lambda n:f'<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman /Encoding << /Type /Encoding /BaseEncoding /WinAnsiEncoding /Differences [1 {n}] >> >>'
pdf('ligatures',T(72,700,'O\003ce \001nd \002ow e\004ort ba\005e'),[dif('/fi /fl /ffi /ff /ffl')])
pdf('hyphens',T(72,700,'Donau-')+T(72,686,'dampfschiff')+T(72,672,'co\255operation well-known 2024\2262025'),[H])
g=['Alpha','beta','gamma','omega','alphatonos','phi']
pdf('greek-names',T(72,700,'\001\002\003 \004\005\006'),[dif(' '.join('/'+x for x in g))])
pdf('greek-symbol',T(72,700,'abgd WS'),['<< /Type /Font /Subtype /Type1 /BaseFont /Symbol >>'])
bad=b'/CIDInit /ProcSet findresource begin 12 dict begin begincmap 1 begincodespacerange <00> <ZZ endcodespace 3 beginbfchar <41> <00'
pdf('broken-tounicode',T(72,700,'Quarterly figures 4711'),[H.replace(' >>',' /ToUnicode 6 0 R >>')],[('S',bad)])
wrong=b'begincmap 1 begincodespacerange <00> <FF> endcodespacerange 1 beginbfrange <20> <7E> <0000> endbfrange endcmap'
pdf('tounicode-to-controls',T(72,700,'Quarterly figures 4711'),[H.replace(' >>',' /ToUnicode 6 0 R >>')],[('S',wrong)])
pdf('encrypted-open',T(72,700,'Confidential salary list'),[H],user='')
pdf('encrypted-password',T(72,700,'Confidential salary list'),[H],user='secret')
pdf('spaces-by-gaps','BT /F1 11 Tf 72 700 Td [(No)-300(space)-300(cha)20(racters)-280(here)] TJ ET\n',[H])
pdf('letter-by-letter',''.join(T(72+6.2*i,700,c) for i,c in enumerate('nnnnnn oooooo') if c!=' '),[H])
pdf('rotated','BT /F1 11 Tf 0 1 -1 0 300 200 Tm (Turned text) Tj ET\n'+T(72,700,'Upright text'),[H])
pdf('invisible-ocr','BT 3 Tr /F1 11 Tf 72 700 Td (Recognised words) Tj ET\n',[H])
pdf('drawn-twice',T(72,700,'Bold')+T(72.3,700,'Bold')+T(72,680,'Next'),[H])
pdf('superscript','BT /F1 11 Tf 72 700 Td (Area 25 m) Tj /F1 7 Tf 4 Ts (2) Tj 0 Ts /F1 11 Tf ( total) Tj ET\n',[H])
pdf('umlauts',T(72,700,'M\374ller Stra\337e \200 100 \204quoted\223'),[H])
