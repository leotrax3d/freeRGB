import { useDeferredValue, useRef, useState } from "react"
import { Search } from "lucide-react"
import { Input } from "@/components/ui/input"
import { devicesPage, hardwareCheck } from "@/content/site"
import { href } from "@/lib/paths"

type DeviceData = typeof import("@/components/devices/deviceData")

const SHOWN = 5
const STATUS_KEY = { s: "supported", m: "module", u: "unpublished", b: "blocked", n: "missing" } as const

/** Searches the device list in place. The list is only loaded once the field is used. */
export function HardwareCheck() {
  const [query, setQuery] = useState("")
  const [data, setData] = useState<DeviceData | null>(null)
  const input = useRef<HTMLInputElement>(null)
  const load = () => {
    if (!data) void import("@/components/devices/deviceData").then(setData)
  }
  const words = useDeferredValue(query).trim()
  const matches = data && words ? data.matchQuery(data.queryWords(words), "all") : null
  const listUrl = words ? `${href("devices/")}?q=${encodeURIComponent(words)}` : href("devices/")

  return (
    <section aria-labelledby="hardware-title" className="container grid gap-8 py-20 md:py-28 lg:grid-cols-2 lg:gap-16">
      <div>
        <h2 id="hardware-title" className="text-h2">
          {hardwareCheck.title}
        </h2>
        <p className="mt-4 max-w-md text-body text-muted-foreground">{hardwareCheck.text}</p>
      </div>
      <div>
        <form
          role="search"
          onSubmit={(event) => {
            // The page's security policy allows no form submission.
            event.preventDefault()
            window.location.assign(listUrl)
          }}
        >
          <label htmlFor="hardware-input" className="sr-only">
            {hardwareCheck.label}
          </label>
          <div className="relative">
            <Search aria-hidden className="pointer-events-none absolute left-4 top-1/2 size-5 -translate-y-1/2 text-muted-foreground" />
            <Input
              ref={input}
              id="hardware-input"
              type="search"
              autoComplete="off"
              spellCheck={false}
              enterKeyHint="search"
              value={query}
              onFocus={load}
              onChange={(event) => {
                load()
                setQuery(event.target.value)
              }}
              placeholder={hardwareCheck.label}
              className="h-14 rounded-lg bg-card pl-12 text-lead md:text-lead"
            />
          </div>
        </form>
        {!words && (
          <ul className="mt-3 flex flex-wrap gap-2">
            {hardwareCheck.examples.map((example) => (
              <li key={example}>
                <button
                  type="button"
                  onClick={() => {
                    load()
                    setQuery(example)
                    input.current?.focus()
                  }}
                  className="min-h-11 rounded-md border px-3.5 text-small text-muted-foreground transition-colors duration-fast hover:bg-accent hover:text-foreground md:min-h-9"
                >
                  {example}
                </button>
              </li>
            ))}
          </ul>
        )}
        <div aria-live="polite">
          {matches && matches.length === 0 && <p className="mt-6 text-body text-muted-foreground">{devicesPage.empty}</p>}
          {matches && matches.length > 0 && (
            <ul className="mt-3">
              {matches.slice(0, SHOWN).map((device) => (
                <li key={device.key} className="flex flex-col gap-x-6 border-b py-3 sm:flex-row sm:items-baseline sm:justify-between">
                  <span className="min-w-0 break-words font-medium">{device.name}</span>
                  <span className="shrink-0 text-small text-muted-foreground">{devicesPage.statusLabels[STATUS_KEY[device.status]]}</span>
                </li>
              ))}
            </ul>
          )}
        </div>
        <p className="mt-4 text-small">
          <a className="link inline-flex min-h-11 items-center" href={listUrl}>
            {matches && matches.length > SHOWN ? hardwareCheck.showAll(matches.length) : hardwareCheck.list}
          </a>
        </p>
      </div>
    </section>
  )
}
