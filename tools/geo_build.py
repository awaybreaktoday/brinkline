#!/usr/bin/env python3
"""Builds map assets from Natural Earth and NASA imagery (both public domain).

  geo_build.py <natural-earth-dir> <imagery-dir> [core|mesh|tex|all]

Outputs
  crates/core/data/geo.bin       sea depth, ownership grids for the simulation
  client/public/geo/land.bin     country fills, disputed hatching, borders, coasts
  client/public/geo/places.bin   city lights
  client/public/geo/*.webp       surface textures
"""
import json, struct, sys
from pathlib import Path
import numpy as np, shapefile, shapely, yaml
import mapbox_earcut as earcut
from PIL import Image, ImageDraw
from scipy import ndimage
from shapely.geometry import shape, box, Polygon
Image.MAX_IMAGE_PIXELS = None
ROOT = Path(__file__).resolve().parent.parent
NE, IMG = Path(sys.argv[1]), Path(sys.argv[2])
what = sys.argv[3] if len(sys.argv) > 3 else 'all'
GEO = ROOT/'client/public/geo'; GEO.mkdir(parents=True, exist_ok=True)
CORE = ROOT/'crates/core/data'; CORE.mkdir(parents=True, exist_ok=True)

nations = [n['id'] for n in yaml.safe_load(open(ROOT/'worldpack/2026-12/nations.yaml'))['nations']]
IDX = {i: k for k, i in enumerate(nations)}
FIX = {'PSX':'PSE','KOS':'XKX','SDS':'SSD'}
SOV = {'AU1':'AUS','CH1':'CHN','CU1':'CUB','DN1':'DNK','FI1':'FIN','FR1':'FRA','IS1':'ISR','KA1':'KAZ','NL1':'NLD','NZ1':'NZL','GB1':'GBR','US1':'USA'}
NOBODY = 255
# Drawn hatched and unowned. One neutral map for everyone.
DISPUTED = {'Jammu and Kashmir','Aksai Chin','Golan Heights','Somaliland','W. Sahara','Abkhazia','South Ossetia','West of Essequibo River',
 'Shaksam Valley','Gilgit-Baltistan','Transnistria',"Luhansk People's Republic","Donetsk People's Republic",'Abyei','Demchok','N. Cyprus',
 'Siachen Glacier','Bir Tawil','Halayib Triangle','East Jerusalem','Azad Kashmir','Crimea','Kuril Is.','Spratly Is.','Paracel Is.',
 'Falkland Is.','Ilemi Triangle','Arunachal Pradesh','Pinnacle Is.','Shebaa Farms','Samdu Valleys','Tirpani Valleys','Bara Hotii Valleys',
 'Bhutan (Chumbi salient)','Bhutan (northwest valleys)','Scarborough Reef','S. Georgia','Mayotte','Abu Musa I.','Dokdo'}

def rd(name):
    r = shapefile.Reader(str(NE/name/f'{name.split("/")[-1]}.shp'), encoding='utf-8')
    return [(rec, shape(s.__geo_interface__)) for rec, s in zip(r.records(), r.shapes()) if s.shapeType]

def owner(rec):
    a = FIX.get(rec['ADM0_A3'], rec['ADM0_A3'])
    if a in IDX: return IDX[a]
    s = SOV.get(rec['SOV_A3'], rec['SOV_A3'])
    return IDX.get(s, NOBODY)

def raster(geoms, w, h, vals=None):
    im = Image.new('L', (w, h), 0); d = ImageDraw.Draw(im)
    def ring(c, v):
        p = [((x+180)*w/360-.5, (90-y)*h/180-.5) for x, y in np.asarray(c)[:, :2]]
        if len(p) > 2: d.polygon(p, fill=v)
    for k, g in enumerate(geoms):
        v = 255 if vals is None else vals[k]
        for p in getattr(g, 'geoms', [g]):
            ring(p.exterior.coords, v)
            for i in p.interiors: ring(i.coords, 0)
    return np.asarray(im)

def depth_raster(w, h):
    """0 land .. 12 deepest, from the stacked bathymetry polygons"""
    out = np.zeros((h, w), np.uint8)
    names = sorted(p.stem for p in (NE/'ne_10m_bathymetry_all').glob('*.shp'))[::-1]   # L_0 first, A_10000 last
    for lvl, n in enumerate(names):
        r = shapefile.Reader(str(NE/'ne_10m_bathymetry_all'/f'{n}.shp'))
        m = raster([shape(s.__geo_interface__) for s in r.shapes()], w, h) > 0
        out[m] = lvl + 1
    return out

# straits and canals that a 25 km grid would close: polylines of (lat, lon)
CARVE = [
 [(31.6,32.4),(30.5,32.4),(29.4,32.6),(27.8,33.8)],                    # Suez
 [(9.8,-79.9),(9.1,-79.6),(8.2,-79.4)],                                # Panama
 [(41.6,29.2),(41.0,29.0),(40.7,28.0),(40.4,26.9),(40.0,26.1),(39.8,25.6)],   # Bosporus, Dardanelles
 [(58.2,10.6),(57.4,11.4),(56.4,11.9),(55.7,11.0),(54.8,10.9),(54.4,11.6),(54.6,12.6),(55.0,14.0)],  # Great Belt
 [(56.4,11.9),(56.0,12.7),(55.4,12.8),(54.9,13.0)],                    # Oresund
 [(36.0,-7.0),(35.95,-5.6),(36.0,-4.6)],                               # Gibraltar
 [(26.6,55.2),(26.6,56.5),(25.4,57.2)],                                # Hormuz
 [(13.6,42.8),(12.6,43.4),(12.0,44.2)],                                # Bab el-Mandeb
 [(5.4,98.0),(3.0,100.6),(1.5,102.9),(1.15,103.9),(1.4,104.8)],        # Malacca, Singapore
 [(-5.4,106.4),(-6.0,105.7),(-6.8,104.8)],                             # Sunda
 [(-8.0,115.8),(-9.4,115.6)],                                          # Lombok
 [(38.4,15.9),(38.0,15.6),(37.4,15.5)],                                # Messina
 [(51.6,2.2),(51.0,1.4),(50.4,0.2)],                                   # Dover
 [(45.8,36.6),(45.2,36.5),(44.8,36.4)],                                # Kerch
 [(34.6,129.6),(33.8,129.0)],[(41.8,139.6),(41.4,140.5),(41.6,141.6)], # Korea strait, Tsugaru
 [(66.4,-170.0),(65.6,-168.8),(64.6,-168.6)],                          # Bering
 [(-52.4,-68.4),(-52.6,-70.4),(-53.6,-71.0),(-53.8,-72.2),(-52.7,-74.8)],  # Magellan
 [(-10.6,142.0),(-10.6,142.6),(-9.9,144.0)],                           # Torres
 [(42.6,18.2),(41.6,18.6),(40.4,18.9),(39.6,19.0)],                    # Otranto
 [(56.6,-5.6),(56.07,-4.9),(55.5,-5.0),(55.1,-5.4)],                   # Clyde
 [(64.2,-21.9),(64.3,-22.8)],[(60.4,5.2),(60.4,4.4)],                  # Reykjavik, Bergen approaches
 [(29.9,121.8),(29.9,122.6)],[(38.7,125.3),(38.6,124.6)],
 [(48.6,-123.6),(48.3,-123.4),(48.4,-124.8)],[(47.7,-122.8),(48.2,-122.8),(48.3,-123.4)],  # Juan de Fuca
 [(36.95,-76.3),(36.9,-75.6)],[(45.5,30.0),(45.2,30.2),(45.3,29.0)],
 [(3.9,8.4),(4.0,9.6)],[(-5.9,12.3),(-5.9,13.3)],[(13.4,-17.0),(13.5,-16.5)],
 [(-34.7,-57.6),(-35.2,-56.0),(-35.6,-54.4)],                          # River Plate
 [(53.6,8.2),(54.2,7.6)],[(54.35,10.2),(54.7,10.8)],[(29.4,48.2),(29.0,49.0)],[(29.9,48.5),(29.5,48.8)],
 [(9.0,38.6)] ,[(22.6,91.6),(21.6,91.4)],[(16.7,96.2),(15.8,96.2)],[(10.4,-0.0)],
]

def rle(a):
    a = a.ravel(); ch = np.flatnonzero(np.diff(a)) + 1
    s = np.concatenate([[0], ch]); e = np.concatenate([ch, [a.size]])
    out = bytearray()
    for v, n in zip(a[s], e - s):
        out.append(int(v)); n = int(n)
        while n >= 128: out.append(n & 127 | 128); n >>= 7
        out.append(n)
    return bytes(out)

C = rd('ne_10m_admin_0_countries')

def build_core():
    W, H = 1440, 720
    big = depth_raster(W*4, H*4)
    sea = big > 0
    frac = sea.reshape(H, 4, W, 4).mean((1, 3))
    med = np.sort(big.reshape(H, 4, W, 4).transpose(0, 2, 1, 3).reshape(H, W, 16), 2)[:, :, 10]
    grid = np.zeros((H, W), np.uint8)
    # classes: 1 shelf (<200 m), 2 slope (<2000 m), 3 deep
    grid[frac >= .5] = 1
    grid[(frac >= .5) & (med >= 3)] = 2      # deeper than 1000 m polygon index
    grid[(frac >= .5) & (med >= 4)] = 3
    for line in CARVE:
        for (a, b), (c, d) in zip(line, line[1:] or line):
            n = int(max(abs(a-c), abs(b-d)) * 12) + 1
            for t in np.linspace(0, 1, n + 1):
                y, x = int((90-(a+(c-a)*t))*4), int((b+(d-b)*t+180)*4) % W
                if grid[y, x] == 0: grid[y, x] = 1
                if grid[y, (x+1) % W] == 0 and t < 1: grid[y, (x+1) % W] = 1
    lab, _ = ndimage.label(grid > 0, np.ones((3, 3)))
    # join across the date line, then keep only the world ocean
    main = np.bincount(lab[lab > 0]).argmax()
    keep = {main} | {b for a, b in zip(lab[:, 0], lab[:, -1]) if a == main and b} | {a for a, b in zip(lab[:, 0], lab[:, -1]) if b == main and a}
    grid[~np.isin(lab, list(keep))] = 0
    print('sea cells', (grid > 0).mean().round(3))
    ow = raster([g for r, g in C], 1440, 720, [owner(r)+1 if owner(r) != NOBODY else 0 for r, _ in C])
    ow = ow[::1, ::1]
    o2 = np.where(ow == 0, NOBODY, ow - 1).astype(np.uint8)[1::2, 1::2].copy()
    for n in yaml.safe_load(open(ROOT/'worldpack/2026-12/nations.yaml'))['nations']:
        for c in n['cities']:
            y, x = int((90-c['lat'])*2), int((c['lon']+180)*2) % 720
            if o2[y, x] == NOBODY or n['tier'] >= 4: o2[y, x] = IDX[n['id']]
    ids = ','.join(nations).encode()
    A, B = rle(grid), rle(o2)
    (CORE/'geo.bin').write_bytes(b'BGE1' + struct.pack('<III', len(ids), len(A), len(B)) + ids + A + B)
    print('geo.bin', (CORE/'geo.bin').stat().st_size, 'owned nations', len(set(o2.ravel()) - {NOBODY}))
    # every port must reach the sea
    bs = yaml.safe_load(open(ROOT/'worldpack/2026-12/bases.yaml'))['bases']
    for b in bs:
        if b['kind'] != 'port': continue
        y, x = int((90-b['lat'])*4), int((b['lon']+180)*4) % W
        r = next((r for r in range(0, 9) if (np.take(grid[max(0,y-r):y+r+1], range(x-r, x+r+1), 1, mode='wrap') > 0).any()), None)
        if r is None or r > 3: print('  far from sea:', b['nation'], b['name'], r)

def tri(poly):
    rings = [np.asarray(poly.exterior.coords)[:-1, :2]] + [np.asarray(i.coords)[:-1, :2] for i in poly.interiors]
    v = np.concatenate(rings).astype(np.float64)
    return v, earcut.triangulate_float64(v, np.cumsum([len(r) for r in rings]).astype(np.uint32))

def mesh(items, cell):
    """items: [(value, geom)] -> verts (lon, lat), vals, idx. Clipped to a grid so flat triangles hug the sphere."""
    V, K, I, base = [], [], [], 0
    for val, g in items:
        for p in getattr(g, 'geoms', [g]):
            if p.geom_type != 'Polygon' or p.area <= 0: continue
            x0, y0, x1, y1 = p.bounds
            for cx in np.arange(np.floor(x0/cell)*cell, x1, cell):
                strip = shapely.clip_by_rect(p, cx, -91, cx+cell, 91) if x1-x0 > cell else p
                if strip.is_empty: continue
                _, a0, _, a1 = strip.bounds
                for cy in np.arange(np.floor(a0/cell)*cell, a1, cell):
                    q = shapely.clip_by_rect(strip, cx, cy, cx+cell, cy+cell)
                    for s in getattr(q, 'geoms', [q]):
                        if s.geom_type != 'Polygon' or s.is_empty or s.area < 1e-9: continue
                        v, i = tri(s)
                        if len(i) == 0: continue
                        V.append(v); K.append(np.full(len(v), val, np.uint8)); I.append(i + base); base += len(v)
    return np.concatenate(V), np.concatenate(K), np.concatenate(I).astype(np.uint32)

def lines(geoms, owners):
    """split shared edges into coast (one owner) and border (two owners); returns [(kind, polyline)]"""
    seg = {}
    for g, o in zip(geoms, owners):
        for p in getattr(g, 'geoms', [g]):
            if p.geom_type != 'Polygon': continue
            for r in [p.exterior, *p.interiors]:
                c = [tuple(q) for q in np.round(np.asarray(r.coords)[:, :2], 6)]
                for a, b in zip(c, c[1:]):
                    if a != b: seg.setdefault((a, b) if a < b else (b, a), set()).add(o)
    out = {0: [], 1: []}
    cnt = {}
    for (a, b), o in seg.items():
        if abs(a[0]) > 179.98 and abs(b[0]) > 179.98 or a[1] < -89 or b[1] < -89: continue
        if len(o) > 1: out[1].append((a, b))
        else: out[0].append((a, b))
    res = []
    for k in (0, 1):
        ml = shapely.line_merge(shapely.multilinestrings([shapely.linestrings(x) for x in out[k]]))
        for l in getattr(ml, 'geoms', [ml]): res.append((k, np.asarray(l.segmentize(1.0).coords)))
    return res

def vz(a):
    """zigzag varint of a 1-D int array"""
    a = a.astype(np.int64); u = ((a << 1) ^ (a >> 63)).astype(np.uint64)
    n = np.ones(len(u), int)
    for k in range(1, 6): n += u >= (1 << 7*k)
    end = np.cumsum(n); out = np.zeros(end[-1], np.uint8); st = end - n
    for k in range(6):
        m = n > k
        out[st[m]+k] = ((u[m] >> np.uint64(7*k)) & np.uint64(127)).astype(np.uint8) | np.where(n[m] > k+1, 128, 0).astype(np.uint8)
    return out.tobytes()
delta = lambda a: np.diff(a, prepend=0)
SCALE = 1e4   # 11 m, finer than any zoom level shows

def section(f, *parts):
    for p in parts: f.write(struct.pack('<I', len(p))); f.write(p)

def pack_mesh(f, v, k, i):
    q = np.round(v * SCALE).astype(np.int64)
    f.write(struct.pack('<II', len(v), len(i)))
    ch = np.flatnonzero(np.diff(k, prepend=-1)); runs = np.diff(np.append(ch, len(k)))
    section(f, vz(delta(q[:, 0])), vz(delta(q[:, 1])), vz(np.stack([k[ch], runs], 1).ravel()), vz(delta(i.astype(np.int64))))

def pack_lines(f, ls):
    q = np.round(np.concatenate([l for _, l in ls]) * SCALE).astype(np.int64)
    f.write(struct.pack('<II', len(ls), len(q)))
    section(f, vz(np.array([len(l)*2+k for k, l in ls])), vz(delta(q[:, 0])), vz(delta(q[:, 1])))

def build_mesh():
    geoms, own = [], []
    for r, g in C:
        geoms.append(shapely.set_precision(g, 1e-6)); own.append(owner(r))
    own = np.array(own)
    fine = shapely.coverage_simplify(geoms, .016); coarse = shapely.coverage_simplify(geoms, .11)
    drop = lambda gs, a: [shapely.MultiPolygon([p for p in getattr(g, 'geoms', [g]) if p.area > a or len(getattr(g, 'geoms', [g])) < 4]) if not g.is_empty else g for g in gs]
    with open(GEO/'land.bin', 'wb') as f:
        f.write(b'BLN2')
        v, k, i = mesh(list(zip(own, fine)), 4.0); pack_mesh(f, v, k, i); print('fill', len(v), len(i)//3)
        dis = [(NOBODY, shapely.simplify(shapely.make_valid(g), .01)) for r, g in rd('ne_10m_admin_0_disputed_areas') if r['BRK_NAME'].strip('\ufeff') in DISPUTED]
        v, k, i = mesh(dis, 4.0); pack_mesh(f, v, k, i); print('disputed', len(dis), len(v))
        for gs in (coarse, fine):
            gs = drop(gs, .02) if gs is coarse else gs
            l = lines(gs, own); pack_lines(f, l); print('lines', len(l), sum(len(x) for _, x in l))
    print('land.bin', (GEO/'land.bin').stat().st_size)
    r = shapefile.Reader(str(NE/'ne_10m_populated_places/ne_10m_populated_places.shp'), encoding='utf-8')
    rows = []
    for rec, s in zip(r.records(), r.shapes()):
        x, y = s.points[0]; rows.append((x, y, max(1, int(rec['POP_MAX'])), owner(rec) if rec['SOV_A3'] else NOBODY))
    a = np.array([(int(x*1e6), int(y*1e6)) for x, y, *_ in rows], '<i4'); p = np.array([r[2] for r in rows], '<u4'); o = np.array([r[3] for r in rows], np.uint8)
    (GEO/'places.bin').write_bytes(struct.pack('<I', len(rows)) + a.tobytes() + p.tobytes() + o.tobytes())
    print('places', len(rows))

def fbm_sphere(w, h, seed, octaves=7, base=3):
    rng = np.random.default_rng(seed)
    lat = np.pi*(.5-(np.arange(h)+.5)/h)[:, None]; lon = 2*np.pi*((np.arange(w)+.5)/w-.5)[None, :]
    P = np.stack([np.cos(lat)*np.cos(lon), np.cos(lat)*np.sin(lon), np.broadcast_to(np.sin(lat), (h, w))])
    out = np.zeros((h, w)); amp = 1
    warp = None
    for o in range(octaves):
        n = 64; vol = rng.random((n, n, n)); f = base * 2**o
        q = P * f * .5 + rng.random(3)[:, None, None]*n
        if warp is not None: q = q + warp * .9 * f * .12
        v = ndimage.map_coordinates(vol, q.reshape(3, -1), order=1, mode='grid-wrap').reshape(h, w)
        if o == 1: warp = np.stack([v-.5, np.roll(v, 37, 1)-.5, np.roll(v, 91, 1)-.5])
        out += (v-.5)*amp; amp *= .56
    return out

def build_tex():
    day = Image.open(IMG/'earth-blue-marble.jpg').convert('RGB'); day.save(GEO/'day.webp', quality=84, method=5)
    Image.open(IMG/'earth-night.jpg').convert('L').save(GEO/'night.webp', quality=82, method=5)
    d = depth_raster(4096, 2048).astype(np.float32)
    # smooth steps into a continuous field, but keep the shoreline crisp
    s = ndimage.gaussian_filter(np.where(d == 0, 0, d), 2.2, mode=('nearest', 'wrap'))
    Image.fromarray(np.clip(s/12*255, 0, 255).astype(np.uint8)).save(GEO/'depth.webp', quality=90, method=5)
    Image.open(IMG/'earth-topology.png').convert('L').save(GEO/'relief.webp', quality=86, method=5)
    c = fbm_sphere(2048, 1024, 11); lat = np.linspace(90, -90, 1024)[:, None]
    band = .06*np.cos(np.radians(lat*6)) + .05*(np.abs(lat) > 45)
    c = np.clip((c + band - .02)*2.6, 0, 1)**1.15
    Image.fromarray((c*255).astype(np.uint8)).save(GEO/'clouds.webp', quality=78, method=5)
    for p in sorted(GEO.glob('*.webp')): print(p.name, p.stat().st_size, Image.open(p).size)

if what in ('core', 'all'): build_core()
if what in ('mesh', 'all'): build_mesh()
if what in ('tex', 'all'): build_tex()
