import { AppViews } from "@/components/home/AppViews"
import { DownloadCta } from "@/components/home/DownloadCta"
import { HardwareCheck } from "@/components/home/HardwareCheck"
import { LightWall } from "@/components/home/LightWall"
import { Accordion, AccordionContent, AccordionItem, AccordionTrigger } from "@/components/ui/accordion"
import { facts, faq, hero } from "@/content/site"
import { href } from "@/lib/paths"

function Intro() {
  return (
    <div className="container grid gap-8 py-10 md:py-14 lg:grid-cols-[minmax(0,1fr)_auto] lg:items-start lg:gap-16">
      <div>
        <h1 className="max-w-2xl text-display">{hero.title}</h1>
        <p className="mt-5 max-w-xl text-lead text-muted-foreground">{hero.lead}</p>
      </div>
      <div className="lg:max-w-sm lg:pt-2">
        <DownloadCta />
        <p className="mt-5 border-l-2 border-warning pl-4 text-small text-muted-foreground">
          <strong className="font-semibold text-foreground">{hero.betaTitle}</strong> {hero.betaText}
        </p>
      </div>
    </div>
  )
}

function Facts() {
  return (
    <section aria-label={facts.label} className="border-y">
      <dl className="container grid gap-x-8 gap-y-8 py-12 sm:grid-cols-2 lg:grid-cols-4">
        {facts.items.map((fact) => (
          <div key={fact.title}>
            <dt className="text-h3">{fact.title}</dt>
            <dd className="mt-1.5 max-w-xs text-small text-muted-foreground">{fact.text}</dd>
          </div>
        ))}
      </dl>
    </section>
  )
}

function Faq() {
  return (
    <section aria-labelledby="faq-title" className="container grid gap-8 py-20 md:py-28 lg:grid-cols-[1fr_2fr] lg:gap-16">
      <div>
        <h2 id="faq-title" className="text-h2">
          {faq.title}
        </h2>
        <a href={href("docs/")} className="link mt-3 inline-flex min-h-11 items-center text-small">
          {faq.guide}
        </a>
      </div>
      <Accordion type="single" collapsible className="border-t">
        {faq.items.map((item) => (
          <AccordionItem key={item.q} value={item.q}>
            <AccordionTrigger className="min-h-14 text-left text-body font-medium">{item.q}</AccordionTrigger>
            <AccordionContent className="max-w-2xl pb-6 text-body text-muted-foreground">{item.a}</AccordionContent>
          </AccordionItem>
        ))}
      </Accordion>
    </section>
  )
}

export function HomePage() {
  return (
    <>
      <LightWall />
      <Intro />
      <AppViews />
      <Facts />
      <HardwareCheck />
      <Faq />
    </>
  )
}
