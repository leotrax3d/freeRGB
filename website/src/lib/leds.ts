// The LED matrix of the app (crates/freergb-gui-slint/src/matrix.rs) for the browser: a grid of
// small square lights on a dark panel. The effects follow the formulas and default settings in
// crates/freergb-effects and are pure functions of position and time.

export type Rgb = [number, number, number]

/** x and y run from 0 to 1 across the panel, t is in seconds, cell is the index of the LED. */
type Paint = (x: number, y: number, t: number, cell: number) => Rgb

const PANEL = "rgb(13 13 16)"
/** An LED without light stays faintly visible. */
const UNLIT: Rgb = [32, 32, 37]
const ACCENT: Rgb = [0, 155, 222]

const mix = (a: Rgb, b: Rgb, k: number): Rgb => {
  const s = Math.min(1, Math.max(0, k))
  return [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s, a[2] + (b[2] - a[2]) * s]
}

function hue(turns: number): Rgb {
  const h = (turns - Math.floor(turns)) * 6
  const channel = (n: number) => {
    const k = (n + h) % 6
    return 255 * (1 - Math.max(0, Math.min(k, 4 - k, 1)))
  }
  return [channel(5), channel(3), channel(1)]
}

/** Integer hash to 0..1, so twinkling needs no stored state. */
function hash(a: number, b: number) {
  let z = Math.imul(a ^ 0x9e3779b9, 0x85ebca6b) ^ Math.imul(b + 0x7f4a7c15, 0xc2b2ae35)
  z = Math.imul(z ^ (z >>> 15), 0x2c1b3c6d)
  z = Math.imul(z ^ (z >>> 12), 0x297a2d39)
  return ((z ^ (z >>> 15)) >>> 0) / 2 ** 32
}

const rainbow: Paint = (x, _y, t) => hue(x - t * 0.2)

const scan = (x: number, t: number, period: number, width: number) => {
  const tri = 1 - Math.abs(2 * ((t / period) % 1) - 1)
  const k = Math.max(0, 1 - Math.abs(x - (0.5 - 0.5 * Math.cos(tri * Math.PI))) / width)
  return k * k
}

export const effects: { id: string; name: string; paint: Paint }[] = [
  { id: "rainbow_wave", name: "Rainbow wave", paint: rainbow },
  { id: "radial_rainbow", name: "Radial rainbow", paint: (x, y, t) => hue(Math.hypot(x - 0.5, y - 0.5) * Math.SQRT2 - t * 0.3) },
  { id: "gradient", name: "Gradient", paint: (x) => mix([255, 0, 128], ACCENT, x) },
  { id: "scanner", name: "Scanner", paint: (x, _y, t) => mix([0, 0, 0], [255, 0, 0], scan(x, t, 2, 0.12)) },
  {
    id: "twinkle",
    name: "Twinkle",
    paint: (_x, _y, t, cell) => {
      const local = t / 1.2 + hash(cell, 0)
      const slot = Math.floor(local)
      if (hash(cell, slot + 1) >= 0.15) return [0, 0, 40]
      const f = local - slot
      return mix([0, 0, 40], [255, 255, 255], f < 0.15 ? f / 0.15 : 1 - (f - 0.15) / 0.85)
    },
  },
  { id: "breathing", name: "Breathing", paint: (_x, _y, t) => mix([0, 0, 0], ACCENT, 0.5 - 0.5 * Math.cos((t / 3) * Math.PI * 2)) },
  { id: "color_cycle", name: "Colour cycle", paint: (_x, _y, t) => hue(t / 10) },
  {
    id: "layers",
    name: "Custom layers",
    paint: (x, y, t, cell) => {
      const base = rainbow(x, y, t, cell)
      const add = scan(x, t, 2, 0.1) * 0.8 * 255
      return [Math.min(255, base[0] + add), Math.min(255, base[1] + add), Math.min(255, base[2] + add)]
    },
  },
]

/** Draws LEDs on whole device pixels, so that every one is equally large and sharp. */
export class LedPanel {
  columns = 0
  rows = 0
  /** Distance from LED to LED in device pixels. */
  pitch = 1
  private lights = document.createElement("canvas")
  private mask = document.createElement("canvas")
  private image: ImageData | null = null

  constructor(private canvas: HTMLCanvasElement) {}

  /** Fits the canvas to its CSS box. `pitch` is the wanted distance between LEDs in CSS pixels. */
  resize(pitch: number) {
    const scale = window.devicePixelRatio || 1
    const width = Math.max(1, Math.round(this.canvas.clientWidth * scale))
    const height = Math.max(1, Math.round(this.canvas.clientHeight * scale))
    this.pitch = Math.max(3, Math.round(pitch * scale))
    this.columns = Math.ceil(width / this.pitch)
    this.rows = Math.ceil(height / this.pitch)
    this.canvas.width = this.mask.width = width
    this.canvas.height = this.mask.height = height
    this.lights.width = this.columns
    this.lights.height = this.rows
    this.image = new ImageData(this.columns, this.rows)

    // The mask is the panel with one rounded hole per LED. The lights show through it.
    const gap = Math.max(1, Math.round(this.pitch * 0.3))
    const led = this.pitch - gap
    const mask = this.mask.getContext("2d")!
    mask.fillStyle = PANEL
    mask.fillRect(0, 0, width, height)
    mask.globalCompositeOperation = "destination-out"
    mask.beginPath()
    for (let row = 0; row < this.rows; row++)
      for (let column = 0; column < this.columns; column++)
        mask.roundRect(column * this.pitch + (gap >> 1), row * this.pitch + (gap >> 1), led, led, led * 0.28)
    mask.fill()
  }

  draw(light: (column: number, row: number) => Rgb) {
    const context = this.canvas.getContext("2d")
    if (!context || !this.image) return
    const { data } = this.image
    for (let row = 0, i = 0; row < this.rows; row++)
      for (let column = 0; column < this.columns; column++, i += 4) {
        const color = light(column, row)
        for (let c = 0; c < 3; c++) data[i + c] = UNLIT[c] + (color[c] * (255 - UNLIT[c])) / 255
        data[i + 3] = 255
      }
    this.lights.getContext("2d")!.putImageData(this.image, 0, 0)
    context.imageSmoothingEnabled = false
    context.drawImage(this.lights, 0, 0, this.columns * this.pitch, this.rows * this.pitch)
    context.drawImage(this.mask, 0, 0)
  }
}

const glyphs: Record<string, string[]> = {
  f: ["...###", "..####", "..##..", "..##..", "######", "######", "..##..", "..##..", "..##..", "..##..", "..##..", "..##.."],
  r: ["", "", "", "", "##.###", "######", "###...", "##....", "##....", "##....", "##....", "##...."],
  e: ["", "", "", "", ".######.", "########", "##....##", "########", "########", "##......", "########", ".#######"],
  R: ["########.", "#########", "##.....##", "##.....##", "##.....##", "#########", "########.", "##..###..", "##...###.", "##....###", "##.....##", "##.....##"],
  G: [".########", "#########", "##.......", "##.......", "##.......", "##..#####", "##..#####", "##.....##", "##.....##", "##.....##", "#########", ".#######."],
  B: ["########.", "#########", "##.....##", "##.....##", "##.....##", "########.", "########.", "##.....##", "##.....##", "##.....##", "#########", "########."],
}
export const GLYPH_ROWS = 12

/** LED positions of a word, relative to its top left corner. */
export function wordCells(word: string) {
  const cells: [number, number][] = []
  let left = 0
  for (const letter of word) {
    const lines = glyphs[letter]
    lines.forEach((line, row) => [...line].forEach((mark, column) => mark === "#" && cells.push([left + column, row])))
    left += Math.max(...lines.map((line) => line.length)) + 2
  }
  return cells
}
