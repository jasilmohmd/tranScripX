"""Generate a small waveform Windows icon without external build dependencies."""
from pathlib import Path
from struct import pack

path = Path(__file__).resolve().parents[1] / "desktop/icons/icon.ico"
path.parent.mkdir(exist_ok=True)
pixels = bytearray()
for y in reversed(range(64)):
    for x in range(64):
        dx, dy = max(0, abs(x-31.5)-17), max(0, abs(y-31.5)-17)
        ink = (0,0,0,0) if dx*dx+dy*dy > 14**2 else (54,53,23,255)
        for cx, height in zip([12,22,32,42,52], [6,14,21,10,5]):
            if (x-cx)**2+max(0,abs(y-31.5)-height)**2 <= 8:
                ink = (166,236,124,255)
        pixels.extend(ink)
dib = pack("<IiiHH6I", 40,64,128,1,32,0,len(pixels),0,0,0,0)+pixels+bytes(512)
path.write_bytes(pack("<HHHBBBBHHII",0,1,1,64,64,0,0,1,32,len(dib),22)+dib)
