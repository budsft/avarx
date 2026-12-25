import { square } from '../glsl'
import { SHORE } from './land'

export const flat = /* glsl */ `
  varying vec2 vGround;
  uniform float height;
  void main() {
    vGround = position.xy;
    gl_Position = projectionMatrix * viewMatrix * vec4(position.x, height, position.y, 1.0);
  }
`

/** What every part of the world has to know about the place it is at. */
const world = /* glsl */ `
  uniform sampler2D grain;
  uniform sampler2D kinds;
  uniform sampler2D fields;
  uniform vec4 frame; // left, top, size, squares on a side
  uniform float time;

  vec4 grainAt(vec2 p, float size) { return texture2D(grain, p / size); }

  /** Borders and shores are never straight. */
  vec2 warped(vec2 p) {
    vec2 wide = vec2(grainAt(p, 540.0).r, grainAt(p + 131.0, 540.0).a) - 0.5;
    vec2 fine = vec2(grainAt(p, 120.0).a, grainAt(p + 57.0, 120.0).r) - 0.5;
    return p + wide * 58.0 + fine * 20.0;
  }

  vec2 cellOf(vec2 p) { return (p - frame.xy) / frame.z; }

  /** The biome with the largest share of the four squares around a point. */
  float kindAt(vec2 p) {
    vec2 spot = cellOf(p) * frame.w - 0.5;
    vec2 base = floor(spot), part = spot - base;
    vec4 found, share;
    for (int i = 0; i < 4; i++) {
      vec2 corner = vec2(mod(float(i), 2.0), floor(float(i) / 2.0));
      found[i] = floor(texture2D(kinds, (base + corner + 0.5) / frame.w).r * 255.0 + 0.5);
      vec2 near = mix(1.0 - part, part, corner);
      share[i] = near.x * near.y;
    }
    float best = 0.0, kind = found.x;
    for (int i = 0; i < 4; i++) {
      vec4 same = step(abs(found - found[i]), vec4(0.5));
      float sum = dot(share, same);
      if (sum > best) { best = sum; kind = found[i]; }
    }
    return kind;
  }
`

export const terrain = /* glsl */ `
  #define BIOMES 12
  ${world}
  uniform vec3 low[BIOMES];
  uniform vec3 middle[BIOMES];
  uniform vec3 high[BIOMES];
  uniform vec4 form[BIOMES]; // ridges, width, steepness, shine
  uniform vec3 band[BIOMES];
  uniform vec3 torch; // x, y, strength
  uniform float unit;
  uniform float hush;
  uniform float chosen;
  varying vec2 vGround;

  float heightAt(vec2 p, vec4 shape) {
    vec4 a = grainAt(p, shape.y * 2.4);
    vec4 b = grainAt(p + 40.0, shape.y * 0.7);
    return mix(a.r * 0.72 + b.a * 0.28, a.g * 0.74 + b.g * 0.26, shape.x);
  }

  vec3 land(vec2 p, int kind, float reach) {
    vec4 shape = form[kind];
    float h = heightAt(p, shape);
    float e = max(1.6, unit * 1.2);
    vec2 slope = vec2(heightAt(p + vec2(e, 0.0), shape), heightAt(p + vec2(0.0, e), shape)) - h;
    slope *= shape.z * 58.0 / e;
    // The light comes from the upper left, as on old maps.
    float light = clamp(0.95 + dot(slope, vec2(0.62, 0.78)) * 0.6, 0.55, 1.34);
    vec4 patches = grainAt(p, 310.0);
    vec3 color = mix(low[kind], middle[kind], smoothstep(0.22, 0.52, h + (patches.a - 0.5) * 0.34));
    color = mix(color, high[kind], smoothstep(0.56, 0.86, h + (patches.r - 0.5) * 0.22));
    // Strokes of a wide brush, across the light.
    float brush = texture2D(grain, vec2(p.x * 0.9 + p.y * 0.5, p.y * 0.9 - p.x * 0.5) / vec2(260.0, 46.0)).a;
    color *= 0.86 + brush * 0.3;
    color *= light;
    // Wet ground shines where it is low.
    float wet = shape.w * smoothstep(0.42, 0.26, h);
    color = mix(color, vec3(0.2, 0.36, 0.4) * (0.7 + 0.5 * grainAt(p + time * 2.0, 90.0).r), wet);
    // Trodden ground around the files.
    color = mix(color, color * 1.18 + vec3(0.035, 0.026, 0.012), smoothstep(9.0, 1.0, reach) * 0.55);
    return color;
  }

  void main() {
    vec2 p = vGround;
    vec2 q = warped(p);
    vec4 field = texture2D(fields, cellOf(q));
    float reach = field.r * 255.0 - 40.0;
    float border = field.g * 63.75;
    float rough = (grainAt(p, 74.0).r - 0.5) * 15.0;
    float shore = reach + rough - ${SHORE.toFixed(1)};

    int kind = int(kindAt(q) + 0.5);
    vec3 ground = land(p, kind, texture2D(fields, cellOf(p)).r * 255.0 - 40.0);

    // Borders: a dark line, and a band of colour along it on both sides.
    float line = max(0.9, unit * 1.1);
    float inked = 1.0 - smoothstep(line * 0.5, line * 1.3, border);
    float dashes = smoothstep(0.28, 0.42, grainAt(p, 38.0).b);
    ground = mix(ground, ground * 0.62 + band[kind] * 0.3, smoothstep(9.0, 0.5, border) * 0.62);
    ground = mix(ground, vec3(0.075, 0.05, 0.035), inked * 0.8 * dashes);
    float other = step(0.5, abs(float(kind) - chosen)) * step(0.0, chosen);
    ground *= 1.0 - hush * 0.34 * mix(1.0, other, step(0.0, chosen));

    // The sea, with lines that follow the shore.
    float deep = clamp(shore / 150.0, 0.0, 1.0);
    vec3 sea = mix(vec3(0.115, 0.215, 0.235), vec3(0.035, 0.07, 0.098), sqrt(deep));
    float swell = grainAt(p + vec2(time * 3.0, time * 1.6), 210.0).r;
    sea *= 0.82 + swell * 0.4;
    float ring = abs(fract((shore + rough * 0.4) / 13.0 - time * 0.02) - 0.5) * 13.0;
    float rings = (1.0 - smoothstep(0.35, 0.35 + unit * 1.3, ring)) * smoothstep(84.0, 6.0, shore) * step(5.0, shore);
    sea = mix(sea, vec3(0.42, 0.52, 0.5), rings * 0.34);

    vec3 color = mix(ground, sea, smoothstep(-0.6, 0.6, shore));
    // Sand and surf, and the ink of the coast.
    float beach = smoothstep(-7.0, -1.0, shore) * step(shore, 0.0);
    color = mix(color, vec3(0.52, 0.45, 0.32) * (0.72 + rough * 0.012), beach * 0.62);
    color = mix(color, vec3(0.055, 0.045, 0.04), (1.0 - smoothstep(line * 0.7, line * 1.7, abs(shore))) * 0.86);

    // A torch where the pointer is.
    float glow = exp(-dot(p - torch.xy, p - torch.xy) / 9500.0) * torch.z;
    color += color * glow * vec3(0.95, 0.66, 0.34);
    gl_FragColor = vec4(color, 1.0);
  }
`

export const mist = /* glsl */ `
  ${world}
  uniform sampler2D before;
  uniform float lifted;
  uniform float lively;
  uniform vec3 torch;
  varying vec2 vGround;

  void main() {
    vec2 p = vGround;
    vec2 spot = cellOf(p);
    vec4 now = texture2D(fields, spot);
    float hidden = mix(texture2D(before, spot).b, now.b, lifted);
    float reach = now.r * 255.0 - 40.0;
    // The world ends in clouds.
    float edge = smoothstep(${(SHORE + 40).toFixed(1)}, ${(SHORE + 168).toFixed(1)}, reach);
    vec2 inside = smoothstep(vec2(0.0), vec2(0.06), spot) * smoothstep(vec2(0.0), vec2(0.06), 1.0 - spot);
    edge = max(edge, 1.0 - inside.x * inside.y);

    float t = time * lively;
    float a = texture2D(grain, (p + vec2(t * 7.0, t * 2.2)) / 640.0).r;
    float b = texture2D(grain, (p * 1.02 - vec2(t * 4.4, -t * 3.0)) / 290.0).a;
    float c = texture2D(grain, (p + vec2(-t * 6.0, t * 5.0)) / 120.0).r;
    float cloud = a * 0.55 + b * 0.32 + c * 0.13;

    float cover = max(hidden * 1.06, edge * 1.25);
    float dense = smoothstep(0.24, 0.8, cover * 0.95 + (cloud - 0.5) * 0.95);
    dense *= step(0.004, cover);
    // Billows: bright at their upper left, dark below.
    float lit = texture2D(grain, (p - vec2(13.0, 17.0) + vec2(t * 7.0, t * 2.2)) / 640.0).r * 0.55
              + texture2D(grain, ((p - vec2(13.0, 17.0)) * 1.02 - vec2(t * 4.4, -t * 3.0)) / 290.0).a * 0.32 + c * 0.13;
    float relief = clamp(0.5 + (cloud - lit) * 5.2, 0.0, 1.0);
    vec3 color = mix(vec3(0.115, 0.125, 0.15), vec3(0.42, 0.435, 0.46), relief * 0.62 + cloud * 0.32);
    color = mix(color, vec3(0.055, 0.058, 0.07), edge * 0.62);
    float glow = exp(-dot(p - torch.xy, p - torch.xy) / 7000.0) * torch.z;
    color += glow * vec3(0.24, 0.15, 0.07);
    gl_FragColor = vec4(color, dense * 0.955);
  }
`

/** Drawings that stand on the map and face whoever looks at it. */
export const standing = /* glsl */ `
  attribute vec4 spot;  // x, y, width, whether it is mirrored
  attribute vec4 cell;  // left, bottom, width, height in the sheet
  attribute float faded;
  uniform vec3 up;
  uniform float foot;
  uniform float unit;
  varying vec2 vSheet;
  varying float vFaded;
  varying vec2 vGround;
  void main() {
    vec2 corner = position.xz * vec2(0.5, -0.5) + 0.5; // from the lower left
    vec3 p = vec3(spot.x, 0.0, spot.y);
    p.x += (corner.x - 0.5) * spot.z;
    p += up * (corner.y - foot) * spot.z;
    vSheet = cell.xy + vec2(mix(corner.x, 1.0 - corner.x, spot.w), corner.y) * cell.zw;
    vFaded = faded;
    vGround = spot.xy;
    gl_Position = projectionMatrix * viewMatrix * vec4(p, 1.0);
  }
`

export const drawing = /* glsl */ `
  uniform sampler2D sheet;
  uniform sampler2D grain;
  uniform vec3 torch;
  uniform float hush;
  varying vec2 vSheet;
  varying float vFaded;
  varying vec2 vGround;
  void main() {
    vec4 color = texture2D(sheet, vSheet);
    if (color.a < 0.01) discard;
    // Colours of the ground come through, and the evening.
    float cloud = texture2D(grain, vGround / 700.0).r;
    vec3 dim = color.rgb * vec3(0.76, 0.73, 0.7) * (0.74 + cloud * 0.42);
    float grey = dot(dim, vec3(0.3, 0.55, 0.15));
    dim = mix(vec3(grey) * vec3(1.04, 1.0, 0.94), dim, 0.8);
    float glow = exp(-dot(vGround - torch.xy, vGround - torch.xy) / 9500.0) * torch.z;
    dim += dim * glow * vec3(0.8, 0.55, 0.28);
    dim *= 1.0 - hush * 0.3;
    gl_FragColor = vec4(dim, color.a) * vFaded;
  }
`

/** Light on the ground, from towers and from what is chosen. */
export const glow = {
  vertex: /* glsl */ `
    attribute vec4 spot; // x, y, radius, phase
    attribute vec3 tint;
    varying vec2 vAt;
    varying vec3 vTint;
    varying float vPhase;
    void main() {
      vAt = position.xz;
      vTint = tint;
      vPhase = spot.w;
      gl_Position = projectionMatrix * viewMatrix * vec4(spot.x + position.x * spot.z, 0.0, spot.y + position.z * spot.z, 1.0);
    }
  `,
  fragment: /* glsl */ `
    uniform float time;
    varying vec2 vAt;
    varying vec3 vTint;
    varying float vPhase;
    void main() {
      float far = length(vAt);
      if (far > 1.0) discard;
      float flicker = 0.9 + 0.1 * sin(time * 7.3 + vPhase) * sin(time * 3.1 + vPhase * 2.0);
      gl_FragColor = vec4(vTint * pow(1.0 - far, 2.2) * flicker, 1.0);
    }
  `,
}

/** Paths between files: dots, as somebody would draw them by hand. */
export const trail = /* glsl */ `
  uniform float opacity;
  uniform float unit;
  varying vec4 vTint;
  varying float vAcross;
  varying float vAlong;
  varying float vLength;
  varying float vWidth;
  void main() {
    float step_ = max(7.5, unit * 6.5);
    float count = max(2.0, floor(vLength / step_));
    float along = (fract(vAlong * count) - 0.5) * vLength / count / unit;
    float half_ = vWidth * 0.5;
    // A dash with round ends.
    float distance_ = length(vec2(max(0.0, abs(along) - half_ * 0.9), vAcross));
    float dash = clamp(half_ + 0.5 - distance_, 0.0, 1.0);
    float ink = clamp(half_ + 1.8 - distance_, 0.0, 1.0);
    float ends = smoothstep(0.0, 0.03, vAlong) * smoothstep(1.0, 0.97, vAlong);
    vec3 color = mix(vec3(0.07, 0.045, 0.03), vTint.rgb, dash);
    gl_FragColor = vec4(color, max(dash, ink * 0.55) * vTint.a * opacity * ends);
  }
`

/** Paths that glow, with lights that travel along them. */
export const ember = /* glsl */ `
  ${square}
  uniform float opacity;
  uniform float time;
  uniform float flow;
  uniform float unit;
  varying vec4 vTint;
  varying float vAcross;
  varying float vAlong;
  varying float vLength;
  varying float vWidth;
  void main() {
    float half_ = vWidth * 0.5;
    float core = exp(-vAcross * vAcross / (half_ * half_ * 0.05));
    float halo = exp(-vAcross * vAcross / (half_ * half_ * 0.34));
    float run = vAlong * vLength / 86.0 - time * 0.62;
    float mote = exp(-square((fract(run) - 0.5) * 9.0)) * flow;
    vec3 light = vTint.rgb * (halo * 0.26 + core * 0.62) + mix(vTint.rgb, vec3(1.0, 0.9, 0.7), 0.5) * mote * (core + halo * 0.3) * 0.8;
    gl_FragColor = vec4(light * vTint.a * opacity * mix(0.55, 1.0, vAlong), 1.0);
  }
`

/** A medal for each file, and what it opens up to from close by. */
export const medal = /* glsl */ `
  ${square}
  uniform sampler2D signs;
  uniform float hush;
  uniform float unit;
  uniform float time;
  uniform vec3 mark;
  varying vec2 vAt;
  varying float vRadius;
  varying vec3 vStrong;
  varying vec3 vSoft;
  varying vec4 vTraits; // state, sign, rank, test
  varying float vLit;

  float cover(float distance_) { return clamp(0.5 - distance_, 0.0, 1.0); }

  void main() {
    float r = vRadius;
    float far = length(vAt);
    float edge = far - r;
    float chosen = step(1.5, vLit);
    float lit = min(vLit, 1.0);
    float open = smoothstep(40.0, 60.0, r);
    float thick = clamp(r * 0.2, 1.6, 6.0);
    vec2 toLight = normalize(vec2(-0.6, -0.8));
    float sheen = dot(vAt / max(far, 0.001), toLight);

    // The rim: metal that catches the light, better metal for what matters more.
    vec3 iron = vec3(0.35, 0.35, 0.37), bronze = vec3(0.63, 0.45, 0.25), gold = vec3(0.93, 0.72, 0.36);
    vec3 metal = mix(iron, bronze, step(0.5, vTraits.x) * (1.0 - vTraits.w * 0.6));
    metal = mix(metal, gold, max(vTraits.z, chosen));
    vec3 rim = metal * (0.62 + 0.5 * sheen);
    rim = mix(rim, metal * 1.35, exp(-square((edge + thick * 0.5) * 1.6 / thick)) * 0.55);

    // The plate, dark, with a trace of the colour of its region.
    vec3 plate = mix(vec3(0.085, 0.07, 0.06), vStrong * 0.42, 0.52) * (0.92 - 0.35 * sheen * smoothstep(0.0, r, far));
    plate = mix(plate, vStrong * 0.5 + mark * 0.32, chosen * 0.5);
    float icon = texture2D(signs, vec2((vTraits.y + 0.5 + clamp(vAt.x / r * 0.62, -0.46, 0.46)) / 16.0, 0.5 - vAt.y / r * 0.62)).r;
    icon *= step(max(abs(vAt.x), abs(vAt.y)) / r, 0.76) * smoothstep(5.0, 8.0, r);
    vec3 ivory = mix(vec3(0.86, 0.8, 0.66), mark, chosen * 0.6);
    plate = mix(plate, ivory * mix(0.62, 1.0, step(0.5, vTraits.x)), icon);

    // From close by, a clearing with a ring of stones.
    vec3 clearing = mix(vec3(0.36, 0.3, 0.22), vStrong * 0.5, 0.35) * (0.9 + 0.2 * fract(sin(dot(floor(vAt * 0.4), vec2(12.9, 78.2))) * 43758.5));
    plate = mix(plate, clearing, open * 0.86);
    vec3 color = mix(rim, plate, cover(edge + thick));
    color = mix(color, vec3(0.05, 0.035, 0.025), cover(abs(edge + thick) - 0.6) * 0.7);

    float body = cover(edge);
    float seen = mix(1.0, mix(1.0, 0.72, cover(edge + thick)), open);
    float line = cover(abs(edge) - 0.9);
    color = mix(color, vec3(0.04, 0.03, 0.022), line * 0.85);
    float alpha = max(body * seen, line);

    // A shadow, and light around what is looked at.
    float shade = exp(-square(max(0.0, length(vAt - vec2(1.5, 3.0)) - r) / 3.6)) * 0.55 * (1.0 - body);
    float halo = exp(-square(max(0.0, edge) / mix(4.0, 7.0, chosen))) * (1.0 - body);
    vec3 fire = mix(vec3(1.0, 0.72, 0.36), mark, chosen);
    float burn = halo * (lit * 0.5 + chosen * (0.35 + 0.15 * sin(time * 3.0)));
    color = mix(color * alpha, fire, burn / max(0.001, max(alpha, max(shade, burn))));
    alpha = max(alpha, max(shade * (1.0 - burn), burn));
    if (body < 0.01 && burn < 0.02) color = vec3(0.02, 0.014, 0.01);

    // A trace of mist on what has changed since.
    float changed = step(1.5, vTraits.x);
    float ember_ = length(vAt - vec2(0.7071, -0.7071) * r) - 3.6;
    color = mix(color, vec3(0.06, 0.04, 0.03), cover(ember_ - 1.6) * changed);
    color = mix(color, vec3(1.0, 0.62, 0.24), cover(ember_) * changed);
    alpha = max(alpha, cover(ember_ - 1.6) * changed);

    float shown = mix(1.0, 0.36, hush * (1.0 - lit));
    gl_FragColor = vec4(color, alpha * shown);
  }
`

/** Names inside of a file: gems, set in rings where they belong together. */
export const gem = /* glsl */ `
  ${square}
  uniform float hush;
  uniform float unit;
  uniform vec3 mark;
  varying vec2 vAt;
  varying float vRadius;
  varying vec3 vStrong;
  varying vec3 vSoft;
  varying vec4 vTraits; // shape, shared, radius of the file, -
  varying float vLit;
  float cover(float distance_) { return clamp(0.5 - distance_, 0.0, 1.0); }
  void main() {
    float open = smoothstep(44.0, 64.0, vTraits.z / unit);
    if (open <= 0.0) discard;
    float r = vRadius;
    float shape = vTraits.x;
    float far = length(vAt);
    float edge = far - r;
    if (shape > 2.5) edge = (abs(vAt.x) + abs(vAt.y)) * 0.7071 - r * 0.72;
    else if (shape > 1.5) edge = max(abs(vAt.x), abs(vAt.y)) - r * 0.84;
    float ring = step(0.5, shape) * step(shape, 1.5);
    float chosen = step(1.5, vLit);
    float light = clamp(0.62 - dot(vAt, vec2(0.55, 0.75)) / max(1.0, r) * 0.55, 0.0, 1.4);
    vec3 stone = mix(vStrong * 0.52, vStrong, vTraits.y);
    stone = mix(stone, mark, chosen);
    vec3 color = stone * (0.5 + light * 0.72) + square(max(0.0, 1.0 - length(vAt + r * vec2(0.34, 0.4)) / (r * 0.42))) * 0.5;
    vec3 setting = vec3(0.7, 0.54, 0.32);
    float inner = cover(edge + max(1.6, r * 0.07));
    color = mix(color, mix(setting * (0.7 + light * 0.4), vec3(0.16, 0.125, 0.09), inner), ring);
    float alpha = cover(edge) * mix(1.0, mix(1.0, 0.72, inner), ring);
    color = mix(color, vec3(0.05, 0.035, 0.025), cover(abs(edge) - 0.7) * 0.75);
    gl_FragColor = vec4(color, max(alpha, cover(abs(edge) - 0.7) * 0.8) * open * mix(1.0, 0.3, hush * (1.0 - min(vLit, 1.0))));
  }
`

/** Darker towards the corners, and a little grain, as on old paper. */
export const veil = {
  vertex: /* glsl */ `
    varying vec2 vScreen;
    void main() {
      vScreen = position.xy;
      gl_Position = vec4(position.xy, 0.0, 1.0);
    }
  `,
  fragment: /* glsl */ `
    uniform sampler2D grain;
    uniform vec2 screen;
    varying vec2 vScreen;
    void main() {
      float corner = dot(vScreen * vec2(0.78, 0.86), vScreen * vec2(0.78, 0.86));
      float dust = texture2D(grain, (vScreen * 0.5 + 0.5) * screen / 190.0).b;
      gl_FragColor = vec4(0.03, 0.02, 0.012, clamp(corner * 0.52 - 0.1, 0.0, 0.72) + dust * 0.035);
    }
  `,
}
