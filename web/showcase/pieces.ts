/**
 * Parts of Avarx in its own Vardrobe, taken out as the skill `vibesect` asks
 * for: they run without the project, and have real values in place of tokens.
 */

const type = `* { box-sizing: border-box; margin: 0 }
body { font: 15px/1.5 "Hanken Grotesk Variable", ui-sans-serif, system-ui, sans-serif }`

const corner = (turn: string) =>
  `url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='26' height='26' fill='none' stroke='%23b48f55'%3E%3Cg transform='matrix(${turn})'%3E%3Cpath d='M1 26V8a7 7 0 0 1 7-7h18'/%3E%3Cpath d='M5 26V11a6 6 0 0 0 6-6h15' stroke-opacity='.55'/%3E%3Cpath d='m9 5.6 3.4 3.4L9 12.4 5.6 9z' fill='%23d9b271' stroke='none'/%3E%3C/g%3E%3C/svg%3E")`

export const pieces = [
  {
    name: 'Step track',
    kind: 'list',
    stage: 'light',
    tags: ['progress', 'steps', 'pulse'],
    summary: 'How far some work is, with one piece for each step. The one being worked on breathes.',
    source_path: 'web/src/features/reports/track.tsx',
    html: `<div class="plan"><p><b>4 of 7 steps</b> done</p><div class="track"><i class="done"></i><i class="done"></i><i class="done"></i><i class="done"></i><i class="doing"></i><i class="blocked"></i><i></i></div></div>`,
    css: `${type}
.plan { width: 300px } p { margin-bottom: 10px; color: #5a6470; font-size: 14px } b { color: #1b232c; font-weight: 550 }
.track { display: flex; gap: 3px; height: 8px }
.track i { flex: 1; border-radius: 5px; background: #1b232c17 }
.track .done { background: #1b8056 } .track .blocked { background: #c02a43 }
.track .doing { background: #d6402a; animation: breathe 2s ease-in-out infinite }
@keyframes breathe { 50% { opacity: .5 } }
@media (prefers-reduced-motion: reduce) { .track .doing { animation: none } }`,
  },
  {
    name: 'Carved panel',
    kind: 'card',
    stage: 'dark',
    tags: ['ornament', 'bronze', 'atlas'],
    summary: 'Dark wood with bronze in every corner, drawn with backgrounds only, so that it can scroll.',
    source_path: 'web/src/styles/atlas.css',
    html: `<section class="panel"><h2>Harbour of Tides</h2><p>Four roads lead here. None of them is dry.</p></section>`,
    css: `* { box-sizing: border-box; margin: 0 }
body { font: 16px/1.5 "Alegreya Sans", ui-sans-serif, sans-serif }
.panel { width: 300px; padding: 26px 30px; color: #bda98a; border: 1px solid #4a3a24; border-radius: 9px; background-color: #1d1610;
  background-image: ${corner('1 0 0 1 0 0')}, ${corner('-1 0 0 1 26 0')}, ${corner('1 0 0 -1 0 26')}, ${corner('-1 0 0 -1 26 26')}, radial-gradient(130% 90% at 50% 0%, #2f2417, transparent 72%);
  background-position: -1px -1px, right -1px top -1px, left -1px bottom -1px, right -1px bottom -1px, 0 0; background-repeat: no-repeat;
  box-shadow: 0 0 0 1px #0a0704, inset 0 0 34px #0a070490 }
h2 { color: #eddcbd; font: 400 25px/1.2 "IM Fell English SC", Georgia, serif; margin-bottom: 6px }`,
  },
  {
    name: 'Switch row',
    kind: 'input',
    stage: 'light',
    tags: ['switch', 'setting', 'label'],
    summary: 'A setting that applies at once, with what it means. All of the row can be pressed.',
    source_path: 'web/src/components/ui/switch.tsx',
    html: `<label class="row"><span><b>Weather on maps</b>Fog, rain and moving lights.</span><input type="checkbox" role="switch" checked></label>`,
    css: `${type}
.row { display: flex; justify-content: space-between; align-items: start; gap: 28px; width: 300px; cursor: pointer; color: #5a6470; font-size: 13px }
b { display: block; color: #1b232c; font-size: 14px; font-weight: 550 }
input { appearance: none; flex: none; width: 36px; height: 20px; margin-top: 2px; padding: 1px; border: 1px solid #1b232c3d; border-radius: 99px; cursor: pointer; transition: .15s }
input::before { content: ""; display: block; width: 16px; height: 16px; border-radius: 99px; background: #5a6470; transition: .15s }
input:checked { background: #1b232c; border-color: #1b232c } input:checked::before { background: #fff; translate: 16px }
input:focus-visible { outline: 2px solid #d6402a; outline-offset: 2px }`,
  },
  {
    name: 'Cut glass',
    kind: 'card',
    stage: 'dark',
    tags: ['neon', 'cut corners', 'cyberpunk'],
    summary: 'Glass with two cut corners, lit from its edge. Square where a browser cannot cut.',
    source_path: 'web/src/styles/cyberpunk.css',
    html: `<section class="panel"><h2>Sector 7</h2><p>Rain until morning. Trains run late.</p></section>`,
    css: `* { box-sizing: border-box; margin: 0 }
body { font: 15px/1.5 "Chakra Petch", ui-sans-serif, sans-serif }
.panel { width: 300px; padding: 22px 26px; color: #8fb4d6; border: 1px solid #22d9e675; border-radius: 0 16px 0 16px; corner-shape: bevel; background: linear-gradient(#22d9e614, transparent 88px), repeating-linear-gradient(0deg, #dff6ff06 0 1px, transparent 1px 3px), #14102e;
  box-shadow: 0 0 26px -8px #22d9e6, inset 0 0 22px -12px #22d9e6 }
h2 { color: #e4fbff; font-size: 21px; font-weight: 700; margin-bottom: 4px; text-shadow: 1.5px 0 #ff2f9c6b, -1.5px 0 #22d9e66b }`,
  },
  {
    name: 'One of a few',
    kind: 'input',
    stage: 'light',
    tags: ['segmented', 'radio', 'choice'],
    summary: 'A choice with all options in sight. Real radio buttons, so arrow keys work.',
    source_path: 'web/src/components/ui/choice.tsx',
    html: `<fieldset><label><input type="radio" name="state">Draft</label><label><input type="radio" name="state" checked>Ready</label><label><input type="radio" name="state">Doing</label><label><input type="radio" name="state">Done</label></fieldset>`,
    css: `${type}
fieldset { display: flex; gap: 2px; width: fit-content; padding: 3px; border: 1px solid #1b232c3d; border-radius: 10px; background: #fff }
label { position: relative; padding: 5px 13px; border-radius: 7px; color: #5a6470; font-size: 13px; cursor: pointer; transition: .15s }
label:hover { background: #1b232c0c } label:has(:checked) { background: #1b232c; color: #fafbfc }
label:has(:focus-visible) { outline: 2px solid #d6402a; outline-offset: 1px }
input { position: absolute; inset: 0; margin: 0; opacity: 0; cursor: pointer }`,
  },
  {
    name: 'Metal plate',
    kind: 'button',
    stage: 'dark',
    tags: ['bronze', 'atlas', 'primary'],
    summary: 'A button like a small plate of bronze, for the one thing a page is about.',
    source_path: 'web/src/styles/atlas.css',
    html: `<button>Set out</button>`,
    css: `button { padding: 10px 24px; color: #22170a; border: 1px solid #efd3a0; border-radius: 3px; background: linear-gradient(#dcb575, #a27641); box-shadow: 0 0 0 1px #120b04, inset 0 1px #fff3d699; font: 500 16px "Alegreya Sans", ui-sans-serif, sans-serif; cursor: pointer }
button:hover { filter: brightness(1.08) } button:active { translate: 0 1px }
button:focus-visible { outline: 2px solid #f0b95a; outline-offset: 3px }`,
  },
]
