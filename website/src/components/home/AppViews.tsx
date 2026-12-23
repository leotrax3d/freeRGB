import * as Tabs from "@radix-ui/react-tabs"
import { Screenshot } from "@/components/site/Screenshot"
import { appViews } from "@/content/site"

/** The app itself, one large screenshot at a time. */
export function AppViews() {
  return (
    <section aria-labelledby="app-title" className="container pb-20 pt-10 md:pb-28 md:pt-14">
      <h2 id="app-title" className="sr-only">
        {appViews.title}
      </h2>
      <Tabs.Root defaultValue={appViews.views[0].id}>
        <Tabs.List aria-labelledby="app-title" className="flex max-w-full gap-1 overflow-x-auto rounded-lg bg-muted p-1 sm:inline-flex">
          {appViews.views.map((view) => (
            <Tabs.Trigger
              key={view.id}
              value={view.id}
              className="min-h-11 flex-1 rounded-md px-2.5 text-small font-medium text-muted-foreground transition-colors duration-fast hover:text-foreground data-[state=active]:bg-background data-[state=active]:text-foreground sm:flex-none sm:px-5"
            >
              {view.label}
            </Tabs.Trigger>
          ))}
        </Tabs.List>
        {appViews.views.map((view) => (
          <Tabs.Content key={view.id} value={view.id} className="mt-5 rounded-card">
            <p className="max-w-2xl text-lead">{view.text}</p>
            <Screenshot name={view.id} alt={view.alt} sizes="(min-width: 1200px) 1136px, (min-width: 768px) 100vw, 200vw" className="mt-6 border" />
          </Tabs.Content>
        ))}
      </Tabs.Root>
      <p className="mt-3 text-small text-muted-foreground">{appViews.note}</p>
    </section>
  )
}
