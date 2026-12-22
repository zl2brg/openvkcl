/** F5LEN's tropo forecast (average refractive index) redrawn on the station-centred map. */

export const TROPO_SOURCE = "https://tropo.f5len.org/WW/";
export const HEPBURN_AU = "https://www.dxinfocentre.com/tropo_aus.html";

const EARTH_KM = 6371;
const RAD = Math.PI / 180;

/** The colours and values F5LEN's own map uses, drawn at half opacity as there. */
const STOPS: [number, [number, number, number]][] = [
  [43, [187, 187, 187]],
  [45, [186, 85, 211]],
  [55, [128, 0, 128]],
  [60, [0, 128, 0]],
  [70, [255, 255, 0]],
  [110, [255, 0, 0]],
  [157, [255, 255, 255]],
];
const ALPHA = 128;

export const TROPO_MIN = STOPS[0][0];
export const TROPO_MAX = STOPS[STOPS.length - 1][0];
export const TROPO_GRADIENT = `linear-gradient(to right, ${STOPS.map(
  ([v, [r, g, b]]) => `rgb(${r} ${g} ${b}) ${(((v - TROPO_MIN) / (TROPO_MAX - TROPO_MIN)) * 100).toFixed(1)}%`,
).join(", ")})`;

function colour(v: number): [number, number, number] {
  if (v <= STOPS[0][0]) return STOPS[0][1];
  for (let i = 1; i < STOPS.length; i++) {
    const [v1, c1] = STOPS[i];
    if (v <= v1) {
      const [v0, c0] = STOPS[i - 1];
      const t = (v - v0) / (v1 - v0);
      return [c0[0] + (c1[0] - c0[0]) * t, c0[1] + (c1[1] - c0[1]) * t, c0[2] + (c1[2] - c0[2]) * t];
    }
  }
  return STOPS[STOPS.length - 1][1];
}

export interface Grid {
  w: number;
  h: number;
  /** Centre of the first (north-west) cell, degrees. */
  lon0: number;
  lat0: number;
  dlon: number;
  dlat: number;
  values: Float32Array;
}

/** The backend's grid: six header floats, then the values row by row from the north. */
export function readGrid(buf: ArrayBuffer): Grid {
  const f = new Float32Array(buf);
  const [w, h, lon0, lat0, dlon, dlat] = f;
  return { w, h, lon0, lat0, dlon, dlat, values: f.subarray(6) };
}

/** Refractive index at a point, interpolated between the four nearest cells; null off the grid. */
export function sample(g: Grid, lat: number, lon: number): number | null {
  const x = ((((lon - g.lon0) % 360) + 360) % 360) / g.dlon;
  const y = (g.lat0 - lat) / g.dlat;
  if (y < 0 || y > g.h - 1 || x > g.w - 1) return null;
  const x0 = Math.floor(x);
  const y0 = Math.floor(y);
  const x1 = Math.min(x0 + 1, g.w - 1);
  const y1 = Math.min(y0 + 1, g.h - 1);
  const fx = x - x0;
  const fy = y - y0;
  const at = (xx: number, yy: number) => g.values[yy * g.w + xx];
  const v =
    (at(x0, y0) * (1 - fx) + at(x1, y0) * fx) * (1 - fy) + (at(x0, y1) * (1 - fx) + at(x1, y1) * fx) * fy;
  return Number.isFinite(v) ? v : null;
}

/** The point `c` radians of arc from (lat, lon) on bearing `az` radians. */
export function destination(lat: number, lon: number, az: number, c: number): [number, number] {
  const p0 = lat * RAD;
  const p = Math.asin(Math.sin(p0) * Math.cos(c) + Math.cos(p0) * Math.sin(c) * Math.cos(az));
  const l = lon * RAD + Math.atan2(Math.sin(az) * Math.sin(c) * Math.cos(p0), Math.cos(c) - Math.sin(p0) * Math.sin(p));
  return [p / RAD, ((((l / RAD + 180) % 360) + 360) % 360) - 180];
}

/**
 * The forecast as an image for the azimuthal equidistant map centred on the
 * station, `size` pixels square, with `rangeKm` from the centre to the edge.
 */
export function renderTropo(g: Grid, lat: number, lon: number, rangeKm: number, size: number): string {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = size;
  const ctx = canvas.getContext("2d");
  if (!ctx) return "";
  const img = ctx.createImageData(size, size);
  const half = size / 2;
  const perPixel = rangeKm / EARTH_KM / half;
  for (let j = 0; j < size; j++) {
    for (let i = 0; i < size; i++) {
      const dx = i + 0.5 - half;
      const dy = half - (j + 0.5);
      const c = Math.hypot(dx, dy) * perPixel;
      if (c > Math.PI) continue;
      const [plat, plon] = destination(lat, lon, Math.atan2(dx, dy), c);
      const v = sample(g, plat, plon);
      if (v == null) continue;
      const [r, gr, b] = colour(v);
      const k = (j * size + i) * 4;
      img.data[k] = r;
      img.data[k + 1] = gr;
      img.data[k + 2] = b;
      img.data[k + 3] = ALPHA;
    }
  }
  ctx.putImageData(img, 0, 0);
  return canvas.toDataURL();
}
