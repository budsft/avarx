import { square } from '../glsl'

/** Small random numbers from a place, always the same. */
const chance = /* glsl */ `
  float chance(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
  }
`

/** Wet streets: a faint grid, and lights that run down in the water. */
export const street = {
  vertex: /* glsl */ `
    varying vec2 vGround;
    void main() {
      vGround = position.xy;
      gl_Position = projectionMatrix * viewMatrix * vec4(position.x, 0.0, position.y, 1.0);
    }
  `,
  fragment: /* glsl */ `
    uniform sampler2D glow;
    uniform sampler2D grain;
    uniform vec4 frame;
    uniform float unit;
    uniform float time;
    uniform float hush;
    varying vec2 vGround;
    ${chance}

    vec3 light(vec2 p) {
      vec2 spot = (p - frame.xy) / frame.z;
      vec2 inside = step(vec2(0.0), spot) * step(spot, vec2(1.0));
      return texture2D(glow, spot).rgb * inside.x * inside.y;
    }

    float lines(vec2 p, float size, float width) {
      vec2 away = abs(fract(p / size + 0.5) - 0.5) * size;
      vec2 line = 1.0 - smoothstep(vec2(width), vec2(width + unit * 1.2), away);
      return max(line.x, line.y) * smoothstep(4.0, 16.0, size / unit);
    }

    void main() {
      vec2 p = vGround;
      vec4 wide = texture2D(grain, p / 360.0);
      vec4 fine = texture2D(grain, p / 70.0);
      float puddle = smoothstep(0.44, 0.68, wide.r * 0.62 + fine.a * 0.38);
      vec3 near = light(p);
      vec3 color = vec3(0.0042, 0.0044, 0.0115) * (0.7 + fine.r * 0.7);
      color += near * 0.036;
      color += (vec3(0.0035, 0.0065, 0.018) + near * 0.075) * lines(p, 26.0, 0.3);
      color += (vec3(0.008, 0.005, 0.026) + near * 0.05) * lines(p, 130.0, 0.7);

      // What shines farther back is seen upside down in the water, drawn long.
      vec3 mirrored = vec3(0.0);
      vec2 sway = (fine.rg - 0.5) * 9.0;
      for (int i = 1; i <= 6; i++) {
        float far = float(i) * 9.0;
        mirrored += light(p - vec2(sway.x * float(i) * 0.4, far + sway.y)) * exp(-float(i) * 0.3);
      }
      color += mirrored * mix(0.008, 0.1, puddle);

      // Drops make rings.
      vec2 cell = floor(p / 5.0);
      float born = chance(cell);
      float age = fract(time * 0.85 + born * 17.0);
      vec2 centre = (cell + 0.5 + (vec2(chance(cell + 7.0), chance(cell + 13.0)) - 0.5) * 0.5) * 5.0;
      float ring = abs(length(p - centre) - age * 1.9);
      float drops = (1.0 - smoothstep(0.0, max(0.13, unit * 0.8), ring)) * (1.0 - age) * step(0.72, born) * smoothstep(1.1, 0.35, unit);
      color += drops * (near * 0.9 + vec3(0.03, 0.05, 0.09)) * (0.35 + puddle);
      gl_FragColor = vec4(color * (1.0 - hush * 0.5), 1.0);
    }
  `,
}

/** Plates under the districts, and the neon along their edges. */
export const district = {
  vertex: /* glsl */ `
    attribute vec3 tint;
    attribute float part;
    uniform float chosen;
    uniform float hush;
    varying vec3 vTint;
    varying float vShown;
    void main() {
      vTint = tint;
      vShown = mix(1.0, 0.25, hush * step(0.5, abs(part - chosen)));
      gl_Position = projectionMatrix * viewMatrix * vec4(position.x, 0.05, position.z, 1.0);
    }
  `,
  fragment: /* glsl */ `
    varying vec3 vTint;
    varying float vShown;
    void main() { gl_FragColor = vec4(vTint * 0.028 * vShown, 0.0); }
  `,
  edgeVertex: /* glsl */ `
    attribute vec3 tint;
    attribute vec4 outward;
    attribute float part;
    uniform float unit;
    uniform float chosen;
    uniform float hush;
    varying vec3 vTint;
    varying float vAcross;
    varying float vAlong;
    varying float vShown;
    void main() {
      vTint = tint;
      vAcross = outward.z;
      vAlong = outward.w;
      vShown = mix(1.0, 0.2, hush * step(0.5, abs(part - chosen)));
      vec2 p = position.xz + outward.xy * outward.z * max(1.5, unit * 3.0);
      gl_Position = projectionMatrix * viewMatrix * vec4(p.x, 0.3, p.y, 1.0);
    }
  `,
  edgeFragment: /* glsl */ `
  ${square}
    uniform float time;
    varying vec3 vTint;
    varying float vAcross;
    varying float vAlong;
    varying float vShown;
    void main() {
      float core = exp(-vAcross * vAcross * 9.0);
      float run = exp(-square((fract(vAlong / 420.0 - time * 0.07) - 0.5) * 16.0));
      gl_FragColor = vec4(vTint * core * (0.4 + run * 2.0) * vShown, 1.0);
    }
  `,
}

/**
 * Buildings. `kind` is 0 for a tower, 1 for what only fills the streets, 2 for
 * a name inside of a file, and 3 for the plate that names stand on.
 */
export const building = {
  vertex: /* glsl */ `
    attribute vec4 spot;   // x, y, how far up it begins, radius of the file
    attribute vec3 extent; // width, height, depth
    attribute vec3 tint;
    attribute vec4 traits; // kind, state, seed, how bright
    attribute float lit;
    uniform float unit;
    uniform float grown;
    varying vec3 vAt;
    varying vec3 vSize;
    varying vec3 vNormal_;
    varying vec3 vTint;
    varying vec4 vTraits;
    varying float vLit;
    varying float vBase;
    varying vec2 vGround;
    varying float vOpen;
    void main() {
      float open = smoothstep(54.0, 84.0, spot.w / unit);
      float kind = traits.x;
      float grow = kind < 0.5 ? mix(1.0, 0.03, open) : kind < 1.5 ? 1.0 : open;
      grow *= grown;
      vSize = vec3(extent.x, extent.y * grow, extent.z);
      vBase = spot.z * grow;
      vAt = position * extent;
      vAt.y = position.y * vSize.y;
      vNormal_ = normal;
      vTint = tint;
      vTraits = traits;
      vLit = lit;
      vOpen = open;
      vec3 p = vec3(spot.x + vAt.x, vBase + vAt.y, spot.y + vAt.z);
      vGround = p.xz;
      // Names are not there at all while their file is closed.
      if (kind > 1.5 && open < 0.02) p = vec3(0.0, -1.0e5, 0.0);
      gl_Position = projectionMatrix * viewMatrix * vec4(p, 1.0);
    }
  `,
  fragment: /* glsl */ `
  ${square}
    uniform sampler2D glow;
    uniform vec4 frame;
    uniform float unit;
    uniform float time;
    uniform float hush;
    uniform vec3 mark;
    varying vec3 vAt;
    varying vec3 vSize;
    varying vec3 vNormal_;
    varying vec3 vTint;
    varying vec4 vTraits;
    varying float vLit;
    varying float vBase;
    varying vec2 vGround;
    varying float vOpen;
    ${chance}

    void main() {
      float kind = vTraits.x, state = vTraits.y, seed = vTraits.z;
      bool top = vNormal_.y > 0.5;
      bool side = abs(vNormal_.x) > 0.5;
      float along = side ? vAt.z : vAt.x;
      float wide = side ? vSize.z : vSize.x;
      float high = vBase + vAt.y;
      float chosen = step(1.5, vLit);
      vec3 neon = mix(vTint, mark, chosen);

      // Distance to the nearest edge of this side, in units of the map.
      float toSide = wide * 0.5 - abs(along);
      float toTop = vSize.y - vAt.y;
      vec2 roofAway = vSize.xz * 0.5 - abs(vAt.xz);
      float rim = top ? min(roofAway.x, roofAway.y) : min(toSide, toTop);
      float thin = max(0.55, unit * 1.1);

      // Not described yet: only its plan, drawn in light.
      if (state < 0.5 && kind < 0.5) {
        float frame_ = 1.0 - smoothstep(thin, thin + unit * 1.4, rim);
        float floors = 1.0 - smoothstep(thin * 0.4, thin * 0.4 + unit * 1.2, abs(fract(high / 13.0) - 0.5) * 13.0);
        float scan = exp(-square((fract(high / 90.0 - time * 0.24 + seed) - 0.5) * 20.0));
        float lines = max(frame_, top ? 0.0 : floors * 0.42);
        if (lines + scan * 0.3 < 0.12) discard;
        vec3 plan = mix(vec3(0.06, 0.42, 0.62), neon, 0.25) * (lines * 0.6 + scan * 0.7);
        gl_FragColor = vec4(plan * mix(1.0, 0.2, hush * (1.0 - min(vLit, 1.0))) + mark * frame_ * chosen, 1.0);
        return;
      }

      vec2 spot = (vGround - frame.xy) / frame.z;
      vec3 around = texture2D(glow, spot).rgb;
      vec3 color = vec3(0.0085, 0.0095, 0.021) * (top ? 1.7 : side ? 0.72 : 1.15);
      color += around * 0.07 * exp(-high / 13.0);
      float power = state > 1.5 ? 0.1 : 1.0;                    // changed since: no power
      float failing = state > 1.5 ? step(0.93, chance(vec2(floor(time * 9.0), seed))) : 0.0;
      power = max(power, failing * 0.9);

      if (kind < 1.5 && !top) {
        // Windows. From afar they blur into a shimmer instead of flickering.
        vec2 size = kind < 0.5 ? vec2(2.3, 3.4) : vec2(2.7, 3.9);
        vec2 grid = vec2(along, high) / size;
        vec2 cell = floor(grid), at = fract(grid);
        float sharp = 1.0 - smoothstep(0.32, 0.85, unit / size.x);
        float pane = step(0.2, at.x) * step(at.x, 0.8) * step(0.26, at.y) * step(at.y, 0.76);
        float luck = chance(cell + seed * 91.0 + (side ? 37.0 : 0.0));
        float floor_ = chance(vec2(cell.y, seed * 53.0));
        float share = (kind < 0.5 ? 0.32 : 0.13) + floor_ * 0.16;
        float on = step(1.0 - share * mix(0.12, 1.0, power), luck);
        on *= 0.82 + 0.18 * sin(time * (0.6 + luck * 2.0) + luck * 80.0);
        vec3 warm = vec3(0.95, 0.62, 0.28), cold = vec3(0.3, 0.72, 1.0);
        vec3 lamp = luck > 0.965 ? neon * 1.6 : mix(warm, cold, step(0.58, chance(cell.yy + seed)));
        float strength = kind < 0.5 ? 0.95 : 0.4;
        float average = share * 0.2 * mix(0.12, 1.0, power);
        color += mix(lamp * 0.0 + mix(warm, cold, 0.5) * average, lamp * pane * on, sharp) * strength * step(2.0, toTop);
      }
      if (kind < 0.5) {
        float line = 1.0 - smoothstep(thin, thin + unit * 1.5, rim);
        float crown = top ? line : line * smoothstep(thin * 3.0, 0.0, min(toTop, 40.0));
        float corners = top ? 0.0 : (1.0 - smoothstep(thin * 0.6, thin * 0.6 + unit * 1.2, toSide)) * 0.3;
        float beat = 0.92 + 0.08 * sin(time * 2.0 + seed * 40.0);
        color += neon * (crown * 0.78 + corners * smoothstep(0.0, vSize.y, vAt.y)) * vTraits.w * power * beat;
        // A band of light around some of them.
        float ring = step(0.55, chance(vec2(seed, 3.0))) * step(abs(vAt.y / max(vSize.y, 0.01) - 0.72), 0.012);
        color += neon * ring * (top ? 0.0 : 1.0) * power * 0.9;
        if (top) color += neon * 0.012 * power;
        if (state > 1.5 && top) {
          float lamp = 1.0 - smoothstep(1.0, 1.6 + unit, length(vAt.xz));
          color += vec3(1.0, 0.32, 0.04) * lamp * step(0.5, fract(time * 0.8 + seed)) * 2.2;
        }
      }
      if (kind > 1.5) {
        // Names glow from inside. Plates only have an edge.
        float line = 1.0 - smoothstep(thin * 0.5, thin * 0.5 + unit * 1.3, rim);
        float shared = vTraits.w;
        if (kind < 2.5) {
          color += neon * (0.075 + (top ? 0.24 : 0.12 * smoothstep(0.0, vSize.y, vAt.y))) * mix(0.42, 1.0, shared);
          color += neon * line * mix(0.42, 1.15, shared);
        } else {
          color = vec3(0.006, 0.0075, 0.018) + neon * (0.014 + line * 0.75);
        }
        color *= vOpen;
      }
      float dim = mix(1.0, 0.16, hush * (1.0 - min(vLit, 1.0)));
      color *= dim;
      color += mark * chosen * (top ? 0.22 : 0.09) * step(kind, 0.5);
      gl_FragColor = vec4(color, 1.0);
    }
  `,
}

/** What is outside of the city: a crystal of light that turns above its place. */
export const beacon = {
  vertex: /* glsl */ `
    attribute vec4 spot; // x, y, radius, seed
    attribute vec3 tint;
    attribute float lit;
    uniform float time;
    uniform float grown;
    varying vec3 vTint;
    varying vec3 vPosition_;
    varying float vLit;
    void main() {
      float turn = time * 0.5 + spot.w * 9.0;
      vec3 p = position * vec3(0.72, 1.25, 0.72) * spot.z;
      p.xz = mat2(cos(turn), -sin(turn), sin(turn), cos(turn)) * p.xz;
      p.y = (p.y + spot.z * 2.1 + sin(time * 1.1 + spot.w * 5.0) * 1.6) * grown;
      vPosition_ = position;
      vTint = tint;
      vLit = lit;
      gl_Position = projectionMatrix * viewMatrix * vec4(p + vec3(spot.x, 0.0, spot.y), 1.0);
    }
  `,
  fragment: /* glsl */ `
    uniform float hush;
    uniform float time;
    uniform vec3 mark;
    varying vec3 vTint;
    varying vec3 vPosition_;
    varying float vLit;
    void main() {
      vec3 near = abs(vPosition_);
      float edge = min(min(near.x, near.y), near.z);
      float line = 1.0 - smoothstep(0.0, 0.07, edge);
      float scan = 0.5 + 0.5 * sin(vPosition_.y * 26.0 - time * 5.0);
      vec3 color = mix(vTint, mark, step(1.5, vLit)) * (line * 1.3 + 0.1 + scan * 0.1);
      gl_FragColor = vec4(color * mix(1.0, 0.2, hush * (1.0 - min(vLit, 1.0))), 1.0);
    }
  `,
}

/** A column of light over what is chosen, and weaker ones where the program begins. */
export const column = {
  vertex: /* glsl */ `
    attribute vec4 spot; // x, y, radius, height
    attribute vec3 tint;
    varying vec3 vTint;
    varying vec2 vAt;
    void main() {
      vTint = tint;
      vAt = position.xy;
      vec3 p = vec3(spot.x + position.x * spot.z, position.y * spot.w, spot.y);
      gl_Position = projectionMatrix * viewMatrix * vec4(p, 1.0);
    }
  `,
  fragment: /* glsl */ `
    uniform float time;
    varying vec3 vTint;
    varying vec2 vAt;
    void main() {
      float across = exp(-vAt.x * vAt.x * 7.0) * 0.5 + exp(-vAt.x * vAt.x * 90.0);
      // With several samples for a pixel, one can lie just outside of the shape.
      float up = pow(clamp(1.0 - vAt.y, 0.0, 1.0), 1.7);
      float pulse = 0.86 + 0.14 * sin(vAt.y * 22.0 - time * 5.0);
      gl_FragColor = vec4(vTint * across * up * pulse, 1.0);
    }
  `,
}

/** Streets with cars: white lights on one side, red ones on the other. */
export const traffic = /* glsl */ `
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
  ${chance}
  void main() {
    float half_ = vWidth * 0.5;
    float lane = sign(vAcross);
    float centre = abs(vAcross) / half_;
    float road = exp(-centre * centre * 3.0);
    float run = vAlong * vLength;
    float gap = 34.0;
    float where_ = run / gap - lane * time * (0.62 + 0.2 * chance(vec2(vLength, lane)));
    float car = chance(vec2(floor(where_), vLength + lane * 3.0));
    float at = fract(where_) * gap;
    float trailLength = lane > 0.0 ? gap - at : at;
    float light = step(0.45, car) * exp(-trailLength / 4.2) * exp(-square((centre - 0.5) * 3.4));
    vec3 lamps = lane > 0.0 ? vec3(1.0, 0.94, 0.8) : vec3(1.0, 0.07, 0.12);
    vec3 color = vTint.rgb * road * 0.16 + lamps * light * 1.9 * flow;
    gl_FragColor = vec4(color * vTint.a * opacity, 1.0);
  }
`

/** Links of what is chosen: arcs through the air, with light that rushes along. */
export const skyway = /* glsl */ `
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
    float core = exp(-vAcross * vAcross / (half_ * half_ * 0.06));
    float halo = exp(-vAcross * vAcross / (half_ * half_ * 0.4));
    float run = vAlong * vLength / 110.0 - time * 1.15;
    float pulse = pow(clamp(fract(run), 0.0, 1.0), 7.0) * flow;
    vec3 color = vTint.rgb * (halo * 0.22 + core * 0.95) + (vTint.rgb * 0.6 + 0.4) * pulse * (core * 2.4 + halo * 0.4);
    gl_FragColor = vec4(color * vTint.a * opacity * mix(0.6, 1.0, vAlong), 1.0);
  }
`

export const rain = {
  vertex: /* glsl */ `
    attribute vec4 seed;
    uniform vec3 eye;  // the point that is looked at, and the size of the view
    uniform float time;
    uniform float unit;
    varying float vFade;
    varying float vAlong;
    void main() {
      float high = 640.0 * unit;
      float fall = fract(seed.y - time * (1.15 + seed.w * 0.5));
      vec3 p = vec3((seed.x - 0.5) * eye.z * 1.7, fall * high, (seed.z - 0.5) * eye.z * 1.5);
      float reach = (15.0 + seed.w * 19.0) * unit;
      p.y += position.z * reach;
      p.x += position.z * reach * 0.13 + position.x * unit * 0.6;
      vAlong = position.z * 0.5 + 0.5;
      vFade = (0.35 + seed.w * 0.65) * smoothstep(0.0, 0.12, fall);
      gl_Position = projectionMatrix * viewMatrix * vec4(p + vec3(eye.x, 0.0, eye.y), 1.0);
    }
  `,
  fragment: /* glsl */ `
    varying float vFade;
    varying float vAlong;
    void main() { gl_FragColor = vec4(vec3(0.34, 0.5, 0.72) * vFade * vAlong * 0.055, 1.0); }
  `,
}

/** The last step: haze, colours that split at the edges, lines and grain. */
export const lens = {
  uniforms: {
    tDiffuse: { value: null },
    time: { value: 0 },
    screen: { value: null },
    lively: { value: 1 },
  },
  vertexShader: /* glsl */ `
    varying vec2 vSpot;
    void main() {
      vSpot = uv;
      gl_Position = vec4(position.xy, 0.0, 1.0);
    }
  `,
  fragmentShader: /* glsl */ `
    uniform sampler2D tDiffuse;
    uniform float time;
    uniform float lively;
    uniform vec2 screen;
    varying vec2 vSpot;
    ${chance}
    void main() {
      vec2 away = vSpot - 0.5;
      vec2 split = away * dot(away, away) * 0.0085;
      vec3 color = vec3(
        texture2D(tDiffuse, vSpot + split).r,
        texture2D(tDiffuse, vSpot).g,
        texture2D(tDiffuse, vSpot - split).b
      );
      // Haze gathers where the city is farther away.
      float far = smoothstep(0.35, 1.05, vSpot.y);
      color += mix(vec3(0.004, 0.0015, 0.01), vec3(0.013, 0.004, 0.026), vSpot.x) * far;
      color = 1.0 - exp(-color * 1.9);
      color = pow(color, vec3(1.0 / 2.2));
      color = mix(color, color * color * (3.0 - 2.0 * color), 0.28);
      color *= 0.972 + 0.028 * sin(vSpot.y * screen.y * 2.1);
      color *= 1.0 - dot(away, away) * 0.62;
      color += (chance(gl_FragCoord.xy + floor(time * 20.0 * lively)) - 0.5) * 0.026;
      gl_FragColor = vec4(color, 1.0);
    }
  `,
}
