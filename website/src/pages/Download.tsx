import { useEffect, useState, type ReactNode } from "react"
import * as Tabs from "@radix-ui/react-tabs"
import { Download } from "lucide-react"
import data, { type ReleaseAsset } from "virtual:release"
import { AssetTable } from "@/components/download/AssetTable"
import { CodeBlock } from "@/components/download/CodeBlock"
import { useDetectedOs } from "@/components/download/useDetectedOs"
import { Accordion, AccordionContent, AccordionItem, AccordionTrigger } from "@/components/ui/accordion"
import { Button } from "@/components/ui/button"
import { blob, download, linuxCommands } from "@/content/site"
import { formatBytes, formatDate } from "@/lib/paths"

// Copy used only on this page (rules: header of src/content/site.ts).
const copy = {
  systems: "Operating system",
  windows: "Windows 10 and 11, 64-bit",
  windowsButton: "Download for Windows",
  windowsNext: "Run the file and follow the setup. Windows may warn you, because the installer is not signed yet.",
  deb: "Ubuntu 24.04, Debian 13 or newer",
  debButton: "Download .deb",
  debNext: "Install it and open freeRGB from your application menu.",
  appImage: "Arch, CachyOS, Fedora and others",
  appImageButton: "Download AppImage",
  appImageNext: "Allow the file to run (Properties, or chmod +x) and open it. freeRGB offers to set up device access.",
  missing: "This release has no such file.",
  smartscreenTitle: "Windows says it protected your PC",
  smartscreenText: "Windows does not know the publisher yet. Check the file as described below. If the checksum matches, choose More info, then Run anyway.",
  verifyTitle: "Check the download",
  verifyText: "The result must match the SHA-256 value here.",
  upgradeTitle: "Coming from beta.5 to beta.8",
  upgradeText: "These versions cannot update themselves. Run the new installer once over the old version. Your profiles are kept.",
  filesTitle: "All files and source code",
  source: "Build from source",
}

type System = "windows" | "linux"

const release = data.release
const find = (pattern: RegExp): ReleaseAsset | undefined => release?.assets.find((a) => pattern.test(a.name))
const installer = find(/windows.*setup\.exe$/i)
const deb = find(/\.deb$/i)
const appImage = find(/\.AppImage$/i)

/** The system chosen by the visitor, else the one in the address (#linux), else the detected one. */
function useSystem() {
  const os = useDetectedOs()
  const [hash, setHash] = useState<string | null>(null)
  useEffect(() => {
    const read = () => setHash(window.location.hash.slice(1))
    read()
    window.addEventListener("hashchange", read)
    return () => window.removeEventListener("hashchange", read)
  }, [])
  const asked = hash === "windows" || hash === "linux" ? hash : null
  const system: System = asked ?? (os === "linux" ? "linux" : "windows")
  const choose = (next: string) => {
    window.history.replaceState(window.history.state, "", `#${next}`)
    setHash(next)
  }
  return { system, choose, unsupported: os === "mac" || os === "other" }
}

function File({ asset, title, button, next, primary }: { asset: ReleaseAsset | undefined; title: string; button: string; next: string; primary?: boolean }) {
  return (
    <div className="grid gap-x-10 gap-y-5 py-8 md:grid-cols-[minmax(0,1fr)_16rem] md:items-start">
      <div>
        <h2 className="text-h3">{title}</h2>
        <p className="mt-1.5 max-w-lg text-body text-muted-foreground">{next}</p>
      </div>
      {asset ? (
        <div>
          <Button size="lg" variant={primary ? "default" : "outline"} className="h-14 w-full text-body" asChild>
            <a href={asset.url}>
              <Download aria-hidden className="!size-5" />
              {button}
            </a>
          </Button>
          <p className="mt-2 text-center text-small text-muted-foreground">{formatBytes(asset.size)}</p>
        </div>
      ) : (
        <p className="text-small text-muted-foreground">{copy.missing}</p>
      )}
    </div>
  )
}

function Item({ value, title, children }: { value: string; title: string; children: ReactNode }) {
  return (
    <AccordionItem value={value}>
      <AccordionTrigger className="min-h-14 text-left text-body font-medium">{title}</AccordionTrigger>
      <AccordionContent className="space-y-4 pb-6 text-body text-muted-foreground">{children}</AccordionContent>
    </AccordionItem>
  )
}

const tab =
  "min-h-11 flex-1 rounded-md px-6 text-body font-medium text-muted-foreground transition-colors duration-fast hover:text-foreground data-[state=active]:bg-background data-[state=active]:text-foreground sm:flex-none"

export function DownloadPage() {
  const { system, choose, unsupported } = useSystem()
  const files = system === "windows" ? [installer] : [deb, appImage]
  return (
    <div className="container max-w-4xl pb-16 pt-12 md:pt-16">
      <h1 className="text-h1">{download.title}</h1>
      <p className="mt-3 text-body text-muted-foreground">
        {release ? (
          <>
            <a className="link" href={release.url}>
              {release.name}
            </a>
            , <time dateTime={release.publishedAt}>{formatDate(release.publishedAt)}</time>
          </>
        ) : (
          download.noRelease
        )}
      </p>
      <p className="mt-6 max-w-2xl border-l-2 border-warning pl-4 text-body text-muted-foreground">
        <strong className="font-semibold text-foreground">{download.betaTitle}</strong> {download.betaText}{" "}
        <a className="link" href={blob("docs/COOLING_SAFETY.md")}>
          {download.betaLink}
        </a>
      </p>
      {unsupported && <p className="mt-6 text-body font-medium">{download.otherOs}</p>}

      <Tabs.Root value={system} onValueChange={choose} className="mt-10">
        <Tabs.List aria-label={copy.systems} className="flex gap-1 rounded-lg bg-muted p-1 sm:inline-flex">
          <Tabs.Trigger value="windows" className={tab}>
            Windows
          </Tabs.Trigger>
          <Tabs.Trigger value="linux" className={tab}>
            Linux
          </Tabs.Trigger>
        </Tabs.List>
        <Tabs.Content value="windows" className="mt-2 rounded-lg">
          <File asset={installer} title={copy.windows} button={copy.windowsButton} next={copy.windowsNext} primary />
        </Tabs.Content>
        <Tabs.Content value="linux" className="mt-2 divide-y rounded-lg">
          {linuxCommands.length > 0 && (
            <div className="space-y-5 py-8">
              {linuxCommands.map((item) => (
                <CodeBlock key={item.label} wrap caption={item.label} code={item.command} copyLabel={`Copy command for ${item.label}`} />
              ))}
            </div>
          )}
          <File asset={deb} title={copy.deb} button={copy.debButton} next={copy.debNext} primary />
          <File asset={appImage} title={copy.appImage} button={copy.appImageButton} next={copy.appImageNext} primary />
        </Tabs.Content>
      </Tabs.Root>

      <Accordion type="multiple" className="mt-6 border-t">
        {system === "windows" && (
          <Item value="smartscreen" title={copy.smartscreenTitle}>
            <p>{copy.smartscreenText}</p>
          </Item>
        )}
        <Item value="verify" title={copy.verifyTitle}>
          <p>{copy.verifyText}</p>
          {files.map(
            (asset) =>
              asset?.sha256 && (
                <div key={asset.name} className="space-y-2">
                  <CodeBlock
                    wrap
                    caption={system === "windows" ? "PowerShell" : "Terminal"}
                    code={system === "windows" ? `Get-FileHash .\\${asset.name}` : `sha256sum ${asset.name}`}
                    copyLabel={`Copy command to check ${asset.name}`}
                  />
                  <CodeBlock wrap code={asset.sha256} copyLabel={`Copy SHA-256 of ${asset.name}`} />
                </div>
              ),
          )}
        </Item>
        {system === "windows" && (
          <Item value="upgrade" title={copy.upgradeTitle}>
            <p>{copy.upgradeText}</p>
          </Item>
        )}
        <Item value="files" title={copy.filesTitle}>
          {release && release.assets.length > 0 && <AssetTable assets={release.assets} />}
          <p>
            <a className="link" href={blob("docs/INSTALL.md")}>
              {copy.source}
            </a>
          </p>
        </Item>
      </Accordion>
    </div>
  )
}
