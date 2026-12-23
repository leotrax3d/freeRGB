import type { ReactNode } from "react"
import { cn } from "@/lib/utils"

/** Page title block used at the top of every sub-page. */
export function PageHeader({ title, lead, children }: { title: string; lead: string; children?: ReactNode }) {
  return (
    <div className="container pb-8 pt-12 md:pb-10 md:pt-16">
      <h1 className="max-w-3xl text-h1">{title}</h1>
      <p className="mt-4 max-w-2xl text-lead text-muted-foreground">{lead}</p>
      {children}
    </div>
  )
}

/** Section with the standard vertical rhythm (96 px desktop, 64 px mobile). */
export function Section({ id, className, children, labelledBy }: { id?: string; className?: string; children: ReactNode; labelledBy?: string }) {
  return (
    <section id={id} aria-labelledby={labelledBy} className={cn("container py-16 md:py-24", className)}>
      {children}
    </section>
  )
}
