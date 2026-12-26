---
name: vibesect
description: Take a part of an interface out of a project and put it into the Vardrobe of Avarx, or bring one from there into a project. Use when asked to "vibe-sect" something, to collect a button, dialog, card or other part, or to reuse a piece by name or number.
---

# Vibesect

The Vardrobe is a collection of interface parts that this person likes. Each piece shows itself alive in the browser, without the project it is from. You cut it out so well that somebody can use it years later.

## Put a piece in

1. Call `start` with your folder, the repository and `create: true`.
2. Find out what is meant. "The delete button" is one piece. "All buttons" is one piece for each design, not one for each size. Ask only if you cannot tell. Call `vardrobe_find` to see whether it is there already.
3. Read the code of the part and everything it leans on: component, styles, tokens, icons, fonts, animation. Follow every variable to its real value.
4. Write it again as plain `html`, `css` and `js` that look and behave **exactly** like the original. Do not improve, simplify or restyle anything.
5. Send it with `vardrobe_save`, together with the original code in `files`. The answer says what the preview will lack. Correct that with the same `number`.
6. If you can open a browser, put the three parts into one file outside of the project, and compare it with the original. Then delete the file.

Tell the person the numbers and names, and give them the address.

### The preview

It runs in a frame of its own, without any network.

- **No framework and no classes of one.** Tailwind classes, CSS modules and design tokens become ordinary CSS with real values. Keep variables only if they are defined in the same `css`.
- **Every state.** What only appears on hover, focus or press has to work. What a pointer cannot reach, such as loading, disabled, empty or failed, stands next to it.
- **Visible at once.** A dialog, menu or toast is shown open, in the flow of the page and not `fixed`. Add a way to open it again if the animation matters.
- **At its natural size.** Something that fills its parent, such as a bar or a card, gets a width that is usual for it.
- **Nothing from elsewhere.** Icons become inline SVG. Small pictures and fonts become `data:`, the pictures as AVIF or JPEG XL and no larger than they are shown. Large fonts are left out, with a fallback that comes close; say so in `how_to`.
- **No private data.** Names, texts and pictures of real people or customers become invented ones of the same length.
- Style only the piece. The frame centres it. Set `stage` to the ground it was made for.

A part that a browser cannot show, for example QML, gets a `picture` instead of `html`: a screenshot of only that part, under 100 KB. The Vardrobe takes AVIF and JPEG XL and nothing else. Prefer AVIF, which is smaller for interfaces: `avifenc -q 60 shot.png shot.avif`, or `ffmpeg` if that is missing. For JPEG XL it is `cjxl shot.png shot.jxl`. Look at the result before you send it.

### Name, kind and tags

- `kind` is the section where a person would look first.
- The name says what it is, and what makes it different: "Ghost button", "Card with a torn edge". Not the name of the component.
- Three to eight tags: how it looks (`glass`, `dark`), how it behaves (`hover`, `drag`), what it is for (`search`, `danger`), and what it was made with (`solid`, `react`). Look at the tags that are in use already.
- `how_to` is short: what to change to fit it in, what it needs, and what breaks easily.

## Use a piece

1. `vardrobe_find` if you do not know the number. If several fit, name them and let the person choose.
2. `vardrobe_get` with the number, and the project it goes to as `into`.
3. Build it in the way of this project: its framework, tokens, naming and rules. Take the colours of the project unless the person wants the piece as it is. Keep what makes it special, such as its shape, movement and sound.
4. Check its states and that it works by keyboard, even if the original did not.
