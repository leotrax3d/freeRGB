# Website design

## Idea

The start page opens with the LED matrix from the app. The word "freeRGB" is lit by
an effect, and the visitor picks another one below it. Colour on the site comes from
these LEDs and from screenshots; everything else is black, white and grey.

- `website/src/lib/leds.ts` draws the matrix like `crates/freergb-gui-slint/src/matrix.rs`
  and follows the effect formulas in `crates/freergb-effects`. Twinkle uses a different
  hash, so its pattern differs. Effects that need sound or the screen are left out.
- The matrix is the only thing that moves by itself. It has a pause button, stops when it
  is out of view, and stands still with `prefers-reduced-motion`.
- No glow, gradients, scroll effects, custom cursor or drawn devices.

## Structure

| Page | Job |
|---|---|
| Home | Matrix, download for the visitor's system, screenshots, facts, hardware search, questions |
| Download | One tab per system, chosen from the browser or the address (`#windows`, `#linux`) |
| Devices | Search in the device list, fan controller chips |
| Guide | `docs/USER_GUIDE.md` |
| Privacy and legal | Linked in the footer |

## Text rules

All copy is in `website/src/content/site.ts`.

- Few words. If a picture or a control says it, leave the sentence out.
- State only what is on `main`.
- The start page and the download page must say that the beta is for testing only, at the
  user's own risk. The start page and the device pages must say that most support has only been tested in simulation.
- Never call a device or board tested or confirmed. Never use "safe", "certified",
  "protects your hardware" or "guaranteed". No donation or sponsor links.
- Add a Linux install command to `linuxCommands` only once it works for everyone.

## Tokens

Neutral zinc values as in the app, defined in `website/src/index.css` (`:root` light, `.dark`
dark) and used through `website/tailwind.config.js`. The matrix panel (`panel`) stays dark in
both themes. `warning` marks the beta notice only. Links are underlined, not coloured.

Font: Inter Variable, self-hosted. Page gutter 16 px, content width 1200 px, touch targets at
least 44 px on phones.
