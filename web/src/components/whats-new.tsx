import { useState } from "react"
import { useNavigate } from "react-router"
import { useQuery, useQueryClient } from "@tanstack/react-query"
import {
  ChevronRight,
  History,
  Music,
  Palette,
  Server,
  Sparkles,
  Timer,
  Zap,
} from "lucide-react"
import { api, type News, type NewsItem } from "@/lib/api"
import { t, tn } from "@/lib/i18n"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "@/components/ui/dialog"

const RELEASES_URL = "https://github.com/breezone-cloud/breezone/releases"

/** At most this many points at first; the others on demand. */
const SHOWN = 4

const ICONS: Record<string, typeof Zap> = {
  palette: Palette,
  music: Music,
  energy: Zap,
  routine: Timer,
  server: Server,
  history: History,
}

const ACCENTS: Record<string, string> = {
  palette: "var(--chart-4)",
  music: "var(--chart-3)",
  energy: "var(--warning)",
  routine: "var(--primary)",
  server: "var(--chart-2)",
  history: "var(--chart-5)",
}

/** Where « Voir » leads, by the `target` of a point. */
export const NEWS_TARGETS: Record<string, string> = {
  account: "/settings?tab=account",
  breezone: "/settings?tab=breezone",
  users: "/settings?tab=users",
  modules: "/settings?tab=modules",
  home: "/maison",
  climate: "/climatisation",
  energy: "/energie",
  lights: "/lumieres",
  shutters: "/volets",
  charging: "/recharge",
  solar: "/solaire",
  cameras: "/cameras",
  ventilation: "/ventilation",
  routines: "/routines",
  schedules: "/programmations",
  activity: "/activity",
}

function Point({ item, onOpen }: { item: NewsItem; onOpen: () => void }) {
  const Icon = ICONS[item.icon] ?? Sparkles
  const accent = ACCENTS[item.icon] ?? "var(--primary)"
  const to = item.target ? NEWS_TARGETS[item.target] : undefined
  return (
    <li className="flex items-start gap-3.5 border-t border-border/60 px-7 py-3.5">
      <span
        className="inline-flex size-10 flex-none items-center justify-center rounded-xl"
        style={{
          background: `color-mix(in oklch, ${accent} 18%, transparent)`,
          color: accent,
        }}
        aria-hidden
      >
        <Icon className="size-5" />
      </span>
      <div className="min-w-0 flex-1">
        <div className="text-[15px] font-semibold">{item.title}</div>
        <p className="mt-0.5 text-sm leading-relaxed text-muted-foreground">
          {item.text}
        </p>
      </div>
      {to && (
        <Button
          variant="ghost"
          size="sm"
          className="-mr-2 text-primary hover:text-primary"
          onClick={() => onOpen()}
        >
          {t("Voir")}
          <ChevronRight />
        </Button>
      )}
    </li>
  )
}

/**
 * « Quoi de neuf »: what came with the versions installed since the user last looked, shown once
 * after an update. [all]: read again from the menu (every version up to now).
 */
export function WhatsNewDialog({
  open,
  onOpenChange,
  news,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  news: News | undefined
}) {
  const navigate = useNavigate()
  const [more, setMore] = useState(false)
  const items = (news?.releases ?? []).flatMap((r) => r.items)
  const shown = more ? items : items.slice(0, SHOWN)
  const oldest = news?.releases.at(-1)?.version
  return (
    <Dialog
      open={open}
      onOpenChange={(o) => {
        if (!o) setMore(false)
        onOpenChange(o)
      }}
    >
      <DialogContent className="max-h-[90svh] gap-0 overflow-y-auto rounded-3xl p-0 sm:max-w-xl">
        <div className="bg-[radial-gradient(40rem_16rem_at_0%_0%,color-mix(in_oklch,var(--primary)_22%,transparent),transparent_70%),radial-gradient(30rem_14rem_at_100%_0%,color-mix(in_oklch,var(--heat)_16%,transparent),transparent_70%)] px-7 pt-6 pb-5">
          {news && (
            <span className="inline-flex rounded-full border border-primary/40 px-2.5 py-0.5 text-xs text-primary">
              {t("Breezone {version}", { version: news.version })}
            </span>
          )}
          <DialogTitle className="mt-4 font-heading text-2xl font-semibold">
            {t("Quoi de neuf")}
          </DialogTitle>
          <DialogDescription className="mt-1">
            {oldest && news && oldest !== news.version
              ? t("Les nouveautés depuis la version {version}.", {
                  version: oldest,
                })
              : t("Voici ce qui change avec cette version.")}
          </DialogDescription>
        </div>
        <ul>
          {shown.map((item, i) => (
            <Point
              key={i}
              item={item}
              onOpen={() => {
                onOpenChange(false)
                navigate(NEWS_TARGETS[item.target!])
              }}
            />
          ))}
        </ul>
        {items.length > shown.length && (
          <button
            type="button"
            className="border-t border-border/60 px-7 py-3 text-left text-sm text-primary hover:underline"
            onClick={() => setMore(true)}
          >
            {tn(
              items.length - shown.length,
              "Et {n} autre nouveauté",
              "Et {n} autres nouveautés"
            )}
          </button>
        )}
        <div className="flex items-center justify-between gap-3 border-t bg-muted/40 px-7 py-4">
          <a
            href={RELEASES_URL}
            target="_blank"
            rel="noreferrer"
            className="text-sm text-muted-foreground hover:text-foreground hover:underline"
          >
            {t("Toutes les notes de version")}
          </a>
          <Button onClick={() => onOpenChange(false)}>{t("C'est noté")}</Button>
        </div>
      </DialogContent>
    </Dialog>
  )
}

/**
 * Opens « Quoi de neuf » by itself after an update, once: closing it (or following a point) marks
 * the news seen for this user, on every browser. [asked]: opened again from the menu.
 */
export function WhatsNew({
  asked,
  onAskedChange,
}: {
  asked: boolean
  onAskedChange: (open: boolean) => void
}) {
  const qc = useQueryClient()
  const unseen = useQuery({
    queryKey: ["news"],
    queryFn: () => api.news(),
    staleTime: Infinity,
  })
  const all = useQuery({
    queryKey: ["news", "all"],
    queryFn: () => api.news(true),
    enabled: asked,
    staleTime: Infinity,
  })
  const pending = (unseen.data?.releases.length ?? 0) > 0
  const [closed, setClosed] = useState(false)
  const close = () => {
    setClosed(true)
    if (!pending) return
    void api.newsSeen().finally(() => {
      qc.setQueryData<News>(["news"], (n) => n && { ...n, releases: [] })
      qc.invalidateQueries({ queryKey: ["me"] })
    })
  }
  return (
    <>
      <WhatsNewDialog
        open={pending && !closed && !asked}
        onOpenChange={(o) => !o && close()}
        news={unseen.data}
      />
      <WhatsNewDialog
        open={asked && !!all.data}
        onOpenChange={(o) => {
          onAskedChange(o)
          if (!o) close()
        }}
        news={all.data}
      />
    </>
  )
}
