/** `pow(x, 2.0)` is undefined for a negative x, and some cards take it at its word. */
export const square = /* glsl */ `
  float square(float x) { return x * x; }
`
