import { useEffect, useRef, useState } from "react"
import { Pause, Play } from "lucide-react"
import { Button } from "@/components/ui/button"
import { effects, GLYPH_ROWS, LedPanel, wordCells, type Rgb } from "@/lib/leds"
import { cn } from "@/lib/utils"

const copy = {
  wall: "The word freeRGB on an LED matrix, lit by the chosen effect",
  effects: "Effects",
  pause: "Pause animation",
  play: "Play animation",
}

const FRAME_MS = 1000 / 30
/** Seconds until the word is fully lit after the page opens. */
const INTRO = 0.9
/** Unlit letters stay readable, for example between two passes of the scanner. */
const LETTER_FLOOR = 70
const OFF: Rgb = [0, 0, 0]

/** The CSS height of the wall (.led-wall in index.css) matches these sizes. */
const wallPitch = (width: number) => (width < 768 ? width / 42 : Math.min(width / 92, 20))

const reducedMotion = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches

export function LightWall() {
  const [selected, setSelected] = useState(0)
  const [playing, setPlaying] = useState(true)
  const section = useRef<HTMLElement>(null)
  const wall = useRef<HTMLCanvasElement>(null)
  const align = useRef<HTMLDivElement>(null)
  const tiles = useRef<(HTMLCanvasElement | null)[]>([])
  // Read by the drawing loop, which is set up once.
  const state = useRef({ selected, playing })
  const redraw = useRef(() => {})

  useEffect(() => {
    if (reducedMotion()) setPlaying(false)
  }, [])

  useEffect(() => {
    state.current = { selected, playing }
    redraw.current()
  }, [selected, playing])

  useEffect(() => {
    const canvas = wall.current!
    const panel = new LedPanel(canvas)
    const previews = tiles.current.map((tile) => new LedPanel(tile!))
    let letters = new Uint8Array(0)
    let heat = new Float32Array(0)
    let ripples: { column: number; row: number; start: number }[] = []
    let time = 0
    let last = 0
    let frame = 0
    let visible = true
    let intro = !reducedMotion()

    const layout = () => {
      const width = canvas.clientWidth
      panel.resize(wallPitch(width))
      previews.forEach((preview) => preview.resize(6))
      letters = new Uint8Array(panel.columns * panel.rows)
      heat = new Float32Array(panel.columns * panel.rows)
      const lines = width < 768 ? ["free", "RGB"] : ["freeRGB"]
      const gap = 3
      const left = Math.round((align.current!.getBoundingClientRect().left * (window.devicePixelRatio || 1)) / panel.pitch)
      let top = Math.floor((panel.rows - lines.length * GLYPH_ROWS - (lines.length - 1) * gap) / 2)
      for (const line of lines) {
        for (const [column, row] of wordCells(line)) {
          const x = left + column
          const y = top + row
          if (x < panel.columns && y >= 0 && y < panel.rows) letters[y * panel.columns + x] = 1
        }
        top += GLYPH_ROWS + gap
      }
    }

    const draw = () => {
      const { columns, rows } = panel
      const { paint } = effects[state.current.selected]
      const lit = intro ? (time / INTRO) * columns : Infinity
      panel.draw((column, row) => {
        const cell = row * columns + column
        const letter = letters[cell] === 1
        const warm = heat[cell]
        if (letter ? column > lit : warm < 0.02) return OFF
        const color = paint((column + 0.5) / columns, (row + 0.5) / rows, time, cell)
        return letter
          ? [Math.max(color[0], LETTER_FLOOR), Math.max(color[1], LETTER_FLOOR), Math.max(color[2], LETTER_FLOOR)]
          : [color[0] * warm, color[1] * warm, color[2] * warm]
      })
      previews.forEach((preview, i) =>
        preview.draw((column, row) =>
          effects[i].paint((column + 0.5) / preview.columns, (row + 0.5) / preview.rows, time, row * preview.columns + column),
        ),
      )
    }

    const step = (now: number) => {
      frame = requestAnimationFrame(step)
      const elapsed = now - last
      if (elapsed < FRAME_MS - 2) return
      last = now
      const seconds = Math.min(elapsed, 100) / 1000
      time += seconds
      if (time > INTRO) intro = false
      const fade = Math.exp(-seconds * 3.2)
      for (let i = 0; i < heat.length; i++) heat[i] *= fade
      ripples = ripples.filter((ripple) => {
        const radius = (time - ripple.start) * 34
        for (let row = 0; row < panel.rows; row++)
          for (let column = 0; column < panel.columns; column++)
            if (Math.abs(Math.hypot(column - ripple.column, row - ripple.row) - radius) < 1) heat[row * panel.columns + column] = 1
        return radius < panel.columns
      })
      draw()
    }

    const run = () => {
      cancelAnimationFrame(frame)
      if (state.current.playing && visible && !document.hidden) {
        last = performance.now()
        frame = requestAnimationFrame(step)
        return
      }
      // A paused wall shows the full word and an effect in the middle of its movement.
      if (!state.current.playing) {
        intro = false
        time = Math.max(time, 1.2)
      }
      draw()
    }
    redraw.current = run

    const cellAt = (event: PointerEvent) => {
      const box = canvas.getBoundingClientRect()
      const scale = (window.devicePixelRatio || 1) / panel.pitch
      return { column: Math.floor((event.clientX - box.left) * scale), row: Math.floor((event.clientY - box.top) * scale) }
    }
    const onMove = (event: PointerEvent) => {
      if (!state.current.playing) return
      const at = cellAt(event)
      for (let row = Math.max(0, at.row - 3); row <= Math.min(panel.rows - 1, at.row + 3); row++)
        for (let column = Math.max(0, at.column - 3); column <= Math.min(panel.columns - 1, at.column + 3); column++) {
          const cell = row * panel.columns + column
          heat[cell] = Math.max(heat[cell], 1 - Math.hypot(column - at.column, row - at.row) / 3.6)
        }
    }
    const onDown = (event: PointerEvent) => {
      if (state.current.playing) ripples = [...ripples.slice(-3), { ...cellAt(event), start: time }]
    }

    const resized = new ResizeObserver(() => {
      layout()
      draw()
    })
    const seen = new IntersectionObserver(([entry]) => {
      visible = entry.isIntersecting
      run()
    })
    layout()
    run()
    resized.observe(canvas)
    seen.observe(section.current!)
    canvas.addEventListener("pointermove", onMove)
    canvas.addEventListener("pointerdown", onDown)
    document.addEventListener("visibilitychange", run)
    return () => {
      cancelAnimationFrame(frame)
      resized.disconnect()
      seen.disconnect()
      canvas.removeEventListener("pointermove", onMove)
      canvas.removeEventListener("pointerdown", onDown)
      document.removeEventListener("visibilitychange", run)
      redraw.current = () => {}
    }
  }, [])

  // The class "dark" keeps the panel dark in the light theme too, as in the app.
  return (
    <section ref={section} aria-label={copy.effects} className="dark bg-panel text-foreground">
      <div className="relative">
        <canvas ref={wall} role="img" aria-label={copy.wall} className="led-wall block w-full touch-pan-y" />
        <Button
          variant="ghost"
          size="icon"
          onClick={() => setPlaying(!playing)}
          aria-label={playing ? copy.pause : copy.play}
          className="absolute bottom-2 right-3 size-11 bg-panel text-muted-foreground"
        >
          {playing ? <Pause aria-hidden /> : <Play aria-hidden />}
        </Button>
      </div>
      <div className="container">
        <div ref={align} />
        <ul className="-mx-4 flex snap-x gap-3 overflow-x-auto px-4 pb-6 pt-5 [scrollbar-width:none] lg:mx-0 lg:grid lg:grid-cols-8 lg:px-0">
          {effects.map((effect, i) => (
            <li key={effect.id} className="w-32 shrink-0 snap-center lg:w-auto">
              <button type="button" aria-pressed={selected === i} onClick={() => setSelected(i)} className="group block w-full rounded-lg text-left">
                <span
                  className={cn(
                    "block overflow-hidden rounded-lg border p-1.5 transition-colors duration-fast",
                    selected === i ? "border-foreground" : "group-hover:border-border-strong",
                  )}
                >
                  <canvas
                    ref={(node) => {
                      tiles.current[i] = node
                    }}
                    aria-hidden
                    className="block h-12 w-full"
                  />
                </span>
                <span className={cn("mt-2 block text-[13px] leading-5", selected === i ? "font-medium" : "text-muted-foreground")}>{effect.name}</span>
              </button>
            </li>
          ))}
        </ul>
      </div>
    </section>
  )
}
