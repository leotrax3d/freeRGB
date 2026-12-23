import { useEffect, useState, type ReactNode } from "react"
import { Github, Menu, Moon, Sun } from "lucide-react"
import ring from "../../../../assets/brand/ring-dark.svg"
import { Button } from "@/components/ui/button"
import { Sheet, SheetContent, SheetDescription, SheetTitle, SheetTrigger } from "@/components/ui/sheet"
import { footer, legal, nav, repo } from "@/content/site"
import { cn } from "@/lib/utils"
import { href } from "@/lib/paths"

export type PageId = "home" | "download" | "devices" | "docs" | "privacy"

function ThemeToggle() {
  // The real theme is set before paint by public/theme-init.js; React syncs after mount.
  const [dark, setDark] = useState(true)
  useEffect(() => setDark(document.documentElement.classList.contains("dark")), [])
  const toggle = () => {
    const next = !dark
    setDark(next)
    document.documentElement.classList.toggle("dark", next)
    try {
      localStorage.setItem("freergb-theme", next ? "dark" : "light")
    } catch {
      /* storage blocked: the toggle still works for this page view */
    }
  }
  return (
    <Button variant="ghost" size="icon" onClick={toggle} aria-label={dark ? "Switch to light theme" : "Switch to dark theme"}>
      {dark ? <Sun aria-hidden /> : <Moon aria-hidden />}
    </Button>
  )
}

function Logo() {
  return (
    <a href={href("")} className="flex items-center gap-2.5 rounded-md text-[17px] font-semibold tracking-tight">
      <img src={ring} alt="" width={28} height={28} className="size-7 rounded-[7px]" />
      freeRGB
    </a>
  )
}

function Header({ page }: { page: PageId }) {
  const current = (path: string) => (path === `${page}/` ? "page" : undefined)
  return (
    <header className="sticky top-0 z-40 border-b bg-background">
      <div className="container flex h-16 items-center gap-6">
        <Logo />
        <nav aria-label="Main" className="ml-4 hidden md:block">
          <ul className="flex items-center gap-1">
            {nav.map((item) => (
              <li key={item.href}>
                <a
                  href={href(item.href)}
                  aria-current={current(item.href)}
                  className={cn(
                    "rounded-md px-3 py-2 text-small font-medium text-muted-foreground transition-colors duration-fast hover:text-foreground",
                    current(item.href) && "text-foreground",
                  )}
                >
                  {item.label}
                </a>
              </li>
            ))}
          </ul>
        </nav>
        <div className="ml-auto flex items-center gap-1">
          <Button variant="ghost" size="icon" className="max-[359px]:hidden" asChild>
            <a href={repo} aria-label="freeRGB source code on GitHub">
              <Github aria-hidden />
            </a>
          </Button>
          <ThemeToggle />
          <Button size="sm" className="ml-2" asChild>
            <a href={href("download/")}>Download</a>
          </Button>
          <Sheet>
            <SheetTrigger asChild>
              <Button variant="ghost" size="icon" className="md:hidden" aria-label="Open menu">
                <Menu aria-hidden />
              </Button>
            </SheetTrigger>
            <SheetContent side="right" className="w-72">
              <SheetTitle>freeRGB</SheetTitle>
              <SheetDescription className="sr-only">Site navigation</SheetDescription>
              <nav aria-label="Mobile" className="mt-6">
                <ul className="flex flex-col gap-1">
                  {[{ href: "", label: "Home" }, { href: "download/", label: "Download" }, ...nav, { href: "privacy/", label: "Privacy and legal" }].map((item) => (
                    <li key={item.href}>
                      <a
                        href={href(item.href)}
                        aria-current={item.href === "" ? (page === "home" ? "page" : undefined) : current(item.href)}
                        className="block rounded-md px-3 py-3 text-body text-muted-foreground hover:bg-accent hover:text-foreground aria-[current=page]:text-foreground"
                      >
                        {item.label}
                      </a>
                    </li>
                  ))}
                  <li>
                    <a href={repo} className="block rounded-md px-3 py-3 text-body text-muted-foreground hover:bg-accent hover:text-foreground">
                      GitHub
                    </a>
                  </li>
                </ul>
              </nav>
            </SheetContent>
          </Sheet>
        </div>
      </div>
    </header>
  )
}

function Footer() {
  const links = [
    { label: "Source code", url: repo },
    { label: "Report a bug", url: `${repo}/issues` },
    { label: "Privacy and legal", url: href("privacy/") },
    { label: "Impressum", url: legal.imprint },
    { label: "Datenschutzerklärung", url: legal.privacy },
  ]
  return (
    <footer className="mt-12 border-t">
      <div className="container flex flex-col gap-6 py-10 text-small text-muted-foreground lg:flex-row lg:justify-between">
        <div className="max-w-md space-y-1">
          <p>{footer.line}</p>
          <p>{footer.affiliation}</p>
        </div>
        <ul className="flex flex-wrap items-start gap-x-6 gap-y-1">
          {links.map((link) => (
            <li key={link.label}>
              <a href={link.url} className="inline-flex min-h-11 items-center transition-colors duration-fast hover:text-foreground lg:min-h-0">
                {link.label}
              </a>
            </li>
          ))}
        </ul>
      </div>
    </footer>
  )
}

export function Layout({ page, children }: { page: PageId; children: ReactNode }) {
  return (
    <>
      <a
        href="#main"
        className="sr-only z-50 rounded-md bg-primary px-4 py-3 text-primary-foreground focus:not-sr-only focus:fixed focus:left-4 focus:top-3"
      >
        Skip to content
      </a>
      <Header page={page} />
      <main id="main" tabIndex={-1} className="outline-none">
        {children}
      </main>
      <Footer />
    </>
  )
}
