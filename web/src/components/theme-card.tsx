import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Check, Monitor, Moon, Palette as PaletteIcon, Sun } from "lucide-react"
import { toast } from "sonner"
import { api, type Me } from "@/lib/api"
import { errorText } from "@/lib/format"
import { t } from "@/lib/i18n"
import { applyPalette, PALETTES, type Palette } from "@/lib/palette"
import { useTheme } from "@/components/theme-provider"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { cn } from "@/lib/utils"

type Swatch = { bg: string; card: string; accent: string; ink: string }

/** What each theme looks like at night and by day, for its tile (the colours of palettes.css). */
const PREVIEW: Record<
  Palette,
  { font: string; dark: Swatch; light: Swatch; gradient?: string }
> = {
  original: {
    font: '"Geist Variable", sans-serif',
    dark: { bg: "#070c16", card: "#111723", accent: "#1ad1d1", ink: "#eef2f7" },
    light: {
      bg: "#f8fafd",
      card: "#ffffff",
      accent: "#009098",
      ink: "#0e1624",
    },
  },
  classic: {
    font: '"Inter Tight Variable", sans-serif',
    dark: { bg: "#0d1636", card: "#16224c", accent: "#5fd0c3", ink: "#eef1fb" },
    light: {
      bg: "#f4f6fc",
      card: "#ffffff",
      accent: "#0f7f78",
      ink: "#0d1636",
    },
    gradient: "linear-gradient(90deg,#5fd0c3,#4f86e8,#7f7fd2,#f0a24f)",
  },
  breezone: {
    font: '"Geist Variable", sans-serif',
    dark: { bg: "#0e1320", card: "#161c2b", accent: "#40d0d8", ink: "#f1f4f9" },
    light: {
      bg: "#eef2f7",
      card: "#ffffff",
      accent: "#0b7c8c",
      ink: "#141a2a",
    },
  },
  aurora: {
    font: '"Fraunces Variable", serif',
    dark: { bg: "#17120f", card: "#221b16", accent: "#f08a6c", ink: "#f6efe7" },
    light: {
      bg: "#fbf7f2",
      card: "#ffffff",
      accent: "#b8482c",
      ink: "#2a1f17",
    },
  },
  graphite: {
    font: '"Inter Variable", sans-serif',
    dark: { bg: "#0b0c0e", card: "#15171a", accent: "#7aa2f7", ink: "#ededee" },
    light: {
      bg: "#f6f6f7",
      card: "#ffffff",
      accent: "#3b6fd9",
      ink: "#18181b",
    },
  },
}

function label(p: Palette) {
  switch (p) {
    case "original":
      return t("Actuel")
    case "classic":
      return t("Classique")
    case "breezone":
      return "Breezone"
    case "aurora":
      return t("Aurore")
    case "graphite":
      return t("Graphite")
  }
}

function description(p: Palette) {
  switch (p) {
    case "original":
      return t("Le thème d'origine : Geist, accent cyan.")
    case "classic":
      return t("Bleu nuit et accent turquoise, titres très gras.")
    case "breezone":
      return t(
        "Le thème d'origine retouché : clair plus net, cyan plus lisible."
      )
    case "aurora":
      return t("Chaleureux : sable, brun et terracotta.")
    case "graphite":
      return t("Sobre : gris neutres et un seul accent bleu.")
  }
}

function Half({ s, font }: { s: Swatch; font: string }) {
  return (
    <div
      className="flex flex-1 flex-col gap-1.5 p-2"
      style={{ background: s.bg }}
    >
      <span
        className="text-sm leading-none font-bold"
        style={{ color: s.ink, fontFamily: font }}
      >
        Aa
      </span>
      <div className="rounded-md p-1.5" style={{ background: s.card }}>
        <div
          className="h-1.5 w-3/4 rounded-full"
          style={{ background: s.accent }}
        />
        <div
          className="mt-1 h-1 w-1/2 rounded-full opacity-40"
          style={{ background: s.ink }}
        />
      </div>
    </div>
  )
}

/** The theme of the web UI (kept in the profile) and its mode (kept on this browser). */
export function ThemeCard() {
  const qc = useQueryClient()
  const me = useQuery({ queryKey: ["me"], queryFn: api.me })
  const { theme: mode, setTheme: setMode } = useTheme()
  const current: Palette = me.data
    ? (me.data.web_theme ?? "original")
    : "original"
  const save = useMutation({
    mutationFn: (p: Palette) => api.setWebTheme(p),
    onMutate: (p) => applyPalette(p),
    onSuccess: (_, p) =>
      qc.setQueryData<Me>(["me"], (old) =>
        old ? { ...old, web_theme: p === "original" ? null : p } : old
      ),
    onError: (e) => {
      applyPalette(current)
      toast.error(errorText(e))
    },
  })
  return (
    <Card className="rounded-3xl">
      <CardHeader>
        <CardTitle className="flex items-center gap-2">
          <PaletteIcon className="size-4" /> {t("Thème")}
        </CardTitle>
        <CardDescription>
          {t(
            "Celui de l'interface web, gardé dans votre profil. L'application mobile a son propre réglage, sur le téléphone."
          )}
        </CardDescription>
      </CardHeader>
      <CardContent className="grid gap-5">
        <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5">
          {PALETTES.map((p) => {
            const v = PREVIEW[p]
            const on = p === current
            return (
              <button
                key={p}
                type="button"
                disabled={!me.data || save.isPending}
                onClick={() => save.mutate(p)}
                aria-pressed={on}
                className={cn(
                  "group flex flex-col overflow-hidden rounded-2xl border text-left transition-shadow focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:outline-none disabled:opacity-60",
                  on
                    ? "border-primary ring-2 ring-primary"
                    : "hover:border-foreground/30"
                )}
              >
                <div className="flex h-20">
                  <Half s={v.dark} font={v.font} />
                  <Half s={v.light} font={v.font} />
                </div>
                {v.gradient && (
                  <div className="h-1" style={{ background: v.gradient }} />
                )}
                <div className="grid gap-0.5 p-3">
                  <span className="flex items-center gap-1.5 text-sm font-medium">
                    {label(p)}
                    {on && <Check className="size-3.5 text-primary" />}
                  </span>
                  <span className="text-xs text-muted-foreground">
                    {description(p)}
                  </span>
                </div>
              </button>
            )
          })}
        </div>
        <div className="grid gap-2">
          <span className="text-sm font-medium">{t("Mode")}</span>
          <ToggleGroup
            type="single"
            variant="outline"
            value={mode}
            onValueChange={(v) =>
              v && setMode(v as "dark" | "light" | "system")
            }
            className="justify-start"
          >
            <ToggleGroupItem value="dark" className="gap-1.5 px-3">
              <Moon className="size-4" /> {t("Sombre")}
            </ToggleGroupItem>
            <ToggleGroupItem value="light" className="gap-1.5 px-3">
              <Sun className="size-4" /> {t("Clair")}
            </ToggleGroupItem>
            <ToggleGroupItem value="system" className="gap-1.5 px-3">
              <Monitor className="size-4" /> {t("Système")}
            </ToggleGroupItem>
          </ToggleGroup>
          <span className="text-xs text-muted-foreground">
            {t("Le mode reste propre à ce navigateur.")}
          </span>
        </div>
      </CardContent>
    </Card>
  )
}
