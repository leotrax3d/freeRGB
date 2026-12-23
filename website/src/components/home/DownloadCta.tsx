import data from "virtual:release"
import { Download } from "lucide-react"
import { useDetectedOs } from "@/components/download/useDetectedOs"
import { Button } from "@/components/ui/button"
import { hero } from "@/content/site"
import { href } from "@/lib/paths"

/** One button for the visitor's own system. The server render shows the neutral label. */
export function DownloadCta() {
  const os = useDetectedOs()
  const known = os === "windows" || os === "linux" ? os : null
  const other = os === "linux" ? "windows" : "linux"
  return (
    <div>
      <Button size="lg" className="h-14 w-full px-7 text-body sm:w-auto sm:min-w-64" asChild>
        <a href={href(known ? `download/#${known}` : "download/")}>
          <Download aria-hidden className="!size-5" />
          {known ? hero.downloadFor[known] : hero.download}
        </a>
      </Button>
      <p className="mt-3 text-small text-muted-foreground">
        {data.release && <>{data.release.tag.replace(/^v/, "")}, </>}
        {hero.free}
        {known && (
          <>
            {" "}
            <a className="link" href={href(`download/#${other}`)}>
              {hero.also[other]}
            </a>
          </>
        )}
      </p>
    </div>
  )
}
