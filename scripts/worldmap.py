"""Build src/lib/worldmap.json for the rotator map from Natural Earth (public domain).

Download into the current directory, from
https://github.com/nvkelso/natural-earth-vector/tree/master/geojson :
  ne_10m_land.geojson, ne_50m_land.geojson, ne_110m_land.geojson,
  ne_50m_admin_1_states_provinces_lines.geojson
then run:  python3 scripts/worldmap.py src/lib/worldmap.json

Australia and New Zealand use the 1:10m coastline, the region around them
1:50m, and the rest of the world 1:110m. Coordinates are flat
[lon, lat, lon, lat, ...] arrays.
"""

import json, sys

VKZL = (110.0, 185.0, -50.0, -8.0)  # lon0, lon1 (0..360), lat0, lat1
REGION = (95.0, 190.0, -60.0, 10.0)


def inside(box, lon, lat):
    lon360 = lon % 360
    return box[0] <= lon360 <= box[1] and box[2] <= lat <= box[3]


def dp(pts, tol):
    if len(pts) < 3:
        return pts
    keep = [False] * len(pts)
    keep[0] = keep[-1] = True
    stack = [(0, len(pts) - 1)]
    while stack:
        a, b = stack.pop()
        ax, ay = pts[a]
        bx, by = pts[b]
        dx, dy = bx - ax, by - ay
        n = (dx * dx + dy * dy) ** 0.5
        best, bi = -1, -1
        for i in range(a + 1, b):
            px, py = pts[i]
            if n == 0:
                d = ((px - ax) ** 2 + (py - ay) ** 2) ** 0.5
            else:
                d = abs(dy * px - dx * py + bx * ay - by * ax) / n
            if d > best:
                best, bi = d, i
        if best > tol:
            keep[bi] = True
            stack += [(a, bi), (bi, b)]
    return [p for p, k in zip(pts, keep) if k]


def flat(pts, nd):
    out = []
    prev = None
    for x, y in pts:
        q = (round(x, nd), round(y, nd))
        if q != prev:
            out += [q[0], q[1]]
            prev = q
    return out


def rings(feature):
    g = feature["geometry"]
    polys = [g["coordinates"]] if g["type"] == "Polygon" else g["coordinates"]
    for poly in polys:
        yield poly[0]


def lines(feature):
    g = feature["geometry"]
    return [g["coordinates"]] if g["type"] == "LineString" else g["coordinates"]


def centroid(ring):
    xs = [p[0] for p in ring]
    ys = [p[1] for p in ring]
    return sum(xs) / len(xs), sum(ys) / len(ys)


land = []
for name, keep, tol, nd in (
    ("ne_10m_land", lambda c: inside(VKZL, *c), 0.01, 2),
    ("ne_50m_land", lambda c: inside(REGION, *c) and not inside(VKZL, *c), 0.02, 2),
    ("ne_110m_land", lambda c: not inside(REGION, *c), 0.1, 1),
):
    for f in json.load(open(name + ".geojson"))["features"]:
        for r in rings(f):
            if keep(centroid(r)):
                s = flat(dp(r, tol), nd)
                if len(s) >= 8:
                    land.append(s)

states = []
for f in json.load(open("ne_50m_admin_1_states_provinces_lines.geojson"))["features"]:
    if f["properties"].get("ADM0_A3") == "AUS":
        for l in lines(f):
            s = flat(dp(l, 0.02), 2)
            if len(s) >= 4:
                states.append(s)

out = {"land": land, "borders": states}
json.dump(out, open(sys.argv[1], "w"), separators=(",", ":"))
print(len(land), sum(len(r) for r in land) // 2, len(states))
