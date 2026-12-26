# xclick.py DISPLAYNO x,y [x,y ...] : moves the pointer of a test screen and clicks (XTEST); "wN" waits N seconds. For ci/move.mjs.
import socket,struct,sys,time
s=socket.socket(socket.AF_UNIX); s.connect("/tmp/.X11-unix/X"+sys.argv[1])
s.sendall(struct.pack("<BxHHHHxx",0x6c,11,0,0,0)); h=s.recv(8); n=struct.unpack("<H",h[6:8])[0]*4; b=b""
while len(b)<n: b+=s.recv(n-len(b))
name=b"XTEST"; s.sendall(struct.pack("<BxHHxx",98,2+2,5)+name+b"\0"*3); r=s.recv(32); op=r[9]
def fake(t,d,x=0,y=0): s.sendall(struct.pack("<BBHBBxxII8xhh7xB",op,2,9,t,d,0,0,x,y,0))
for a in sys.argv[2:]:
    if a[0]=="w": time.sleep(float(a[1:])); continue
    x,y=map(int,a.split(",")); fake(6,0,x-3,y); time.sleep(.1); fake(6,0,x,y); time.sleep(.2); fake(4,1); time.sleep(.08); fake(5,1); time.sleep(.3)
s.sendall(struct.pack("<BxH",43,1)); s.recv(32)
