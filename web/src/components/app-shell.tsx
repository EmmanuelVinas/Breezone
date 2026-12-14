import {
  createContext,
  useContext,
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from "react"
import { Link, NavLink, useLocation, useNavigate } from "react-router"
import { PageNotices } from "@/components/page-notices"
import {
  Activity,
  CalendarClock,
  House,
  LayoutGrid,
  Blinds,
  Fan,
  Lightbulb,
  Power,
  Thermometer,
  LogOut,
  Maximize,
  Minimize,
  Moon,
  PlugZap,
  Puzzle,
  Settings,
  SolarPanel,
  Smartphone,
  Sparkles,
  Sun,
  Timer,
  Zap,
  Cctv,
} from "lucide-react"
import { useQuery, useQueryClient } from "@tanstack/react-query"
import type { LiveState } from "@/hooks/use-live"
import { ANDROID_APP_URL, api, currentUser, hasLiveFigure } from "@/lib/api"
import { appUrl } from "@/lib/base"
import { deviceType } from "@/lib/device-icons"
import { cn } from "@/lib/utils"
import { forgetCameraPictures } from "@/components/camera-picture"
import {
  useGoesWithChosen,
  useSelectedInstallationId,
} from "@/lib/selected-installation"
import { useTheme } from "@/components/theme-provider"
import { Brand, BrandMark } from "@/components/brand"
import { Button } from "@/components/ui/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { lang, t } from "@/lib/i18n"
import { uiIcon } from "@/lib/ui-icons"
import { isThermal } from "@/components/overview/model"
import { useProfileLanguage } from "@/hooks/use-profile-language"
import { useProfilePalette } from "@/hooks/use-profile-palette"
import { WhatsNew } from "@/components/whats-new"

type NavItem = {
  to: string
  label: string
  icon: typeof Zap
  end: boolean
  /** Shown only when a module provides it, or to administrators. */
  when?:
    | "climate"
    | "energy"
    | "solar"
    | "charger"
    | "light"
    | "cover"
    | "plug"
    | "ventilation"
    | "camera"
    | "admin"
}

/** The menu, in sections as in the mockups; a section without an item is not shown. */
const NAV: { title: string | null; items: NavItem[] }[] = [
  {
    title: null,
    items: [
      { to: "/", label: t("Installations"), icon: LayoutGrid, end: true },
    ],
  },
  {
    title: t("Maison"),
    items: [
      { to: "/maison", label: t("Vue d'ensemble"), icon: House, end: false },
      {
        to: "/climatisation",
        label: t("Confort thermique"),
        icon: Thermometer,
        end: false,
        when: "climate",
      },
      {
        to: "/energie",
        label: t("Énergie"),
        icon: Zap,
        end: false,
        when: "energy",
      },
      {
        to: "/lumieres",
        label: t("Lumières"),
        icon: Lightbulb,
        end: false,
        when: "light",
      },
      {
        to: "/volets",
        label: t("Ouvertures"),
        icon: Blinds,
        end: false,
        when: "cover",
      },
      {
        to: "/prises",
        label: t("Prises et télécommandes"),
        icon: Power,
        end: false,
        when: "plug",
      },
      {
        to: "/ventilation",
        label: t("Ventilation"),
        icon: Fan,
        end: false,
        when: "ventilation",
      },
      {
        to: "/cameras",
        label: t("Caméras"),
        icon: Cctv,
        end: false,
        when: "camera",
      },
      {
        to: "/solaire",
        label: t("Solaire"),
        icon: SolarPanel,
        end: false,
        when: "solar",
      },
      {
        to: "/recharge",
        label: t("Recharge"),
        icon: PlugZap,
        end: false,
        when: "charger",
      },
    ],
  },
  {
    title: t("Automatismes"),
    items: [
      {
        to: "/programmations",
        label: t("Programmations"),
        icon: CalendarClock,
        end: false,
      },
      { to: "/routines", label: t("Routines"), icon: Timer, end: false },
      { to: "/activity", label: t("Activité"), icon: Activity, end: false },
    ],
  },
  {
    title: t("Serveur"),
    items: [
      {
        to: "/settings?tab=modules",
        label: t("Modules"),
        icon: Puzzle,
        end: false,
        when: "admin",
      },
      { to: "/settings", label: t("Réglages"), icon: Settings, end: false },
    ],
  },
]

/** Beyond this many entries under « Maison », the menu drops its Modules entry. */
const CROWDED_HOME = 8

function LiveIndicator({ state }: { state: LiveState }) {
  const label =
    state === "live"
      ? t("Temps réel")
      : state === "connecting"
        ? t("Connexion…")
        : t("Reconnexion…")
  return (
    <span className="inline-flex items-center gap-2 text-xs text-muted-foreground">
      <span
        className={cn(
          "size-2 rounded-full",
          state === "live" ? "bg-success" : "animate-pulse bg-warning"
        )}
      />
      {label}
    </span>
  )
}

/** The energy page is shown once a measure has a role (Settings › Modules) and something to show:
 * a live figure, or a day measured. */
function useEnergy() {
  const live = useQuery({
    queryKey: ["energy-live"],
    queryFn: api.energyLive,
    staleTime: 60_000,
  }).data
  const range = useQuery({
    queryKey: ["energy-range"],
    queryFn: api.energyRange,
    staleTime: 3_600_000,
  }).data
  return (
    !!live &&
    Object.values(live.roles).some(Boolean) &&
    (hasLiveFigure(live) || !!range?.first_day)
  )
}

/** The kinds of devices the installation chosen has (see [goesWith]), and whether this server's
 * modules go with it. */
function useModules() {
  const goes = useGoesWithChosen()
  const devices = useQuery({
    queryKey: ["devices"],
    queryFn: api.devices,
    staleTime: 60_000,
  }).data?.filter(goes)
  return {
    ours: goes({ installation_id: null }),
    charger: !!devices?.some((d) => d.traits.includes("ev.charger@1")),
    solar: !!devices?.some(
      (d) =>
        d.traits.includes("solar.inverter@1") ||
        d.traits.includes("solar.forecast@1")
    ),
    light: !!devices?.some((d) => d.traits.includes("light@1")),
    cover: !!devices?.some((d) => d.traits.includes("cover.position@1")),
    ventilation: !!devices?.some((d) =>
      d.traits.includes("ventilation.unit@1")
    ),
    camera: !!devices?.some((d) => d.traits.includes("camera@1")),
    plug: !!devices?.some(
      (d) =>
        deviceType(d).id === "switch" ||
        d.traits.includes("button@1") ||
        d.traits.includes("remote.codes@1") ||
        d.traits.includes("vacuum@1") ||
        d.traits.includes("fan@1")
    ),
  }
}

/** A newer Breezone, for administrators (the server checks once a day). */
function useAvailableUpdate(admin: boolean) {
  return useQuery({
    queryKey: ["system-update"],
    queryFn: api.update,
    enabled: admin,
    staleTime: 3_600_000,
  }).data
}

/**
 * Version of the Breezone server. The web UI comes with the server: when the server is updated
 * (from Settings › Breezone, or a new image), the page reloads to get the matching interface.
 */
function useServerVersion() {
  const version = useQuery({
    queryKey: ["server-version"],
    queryFn: api.version,
    refetchInterval: 60_000,
  }).data?.version
  const loaded = useRef<string | undefined>(undefined)
  useEffect(() => {
    if (!version) return
    if (loaded.current === undefined) loaded.current = version
    else if (version !== loaded.current) window.location.reload()
  }, [version])
  return version
}

const Presenting = createContext(false)

/** Whether the page is shown alone, in full screen (see `usePresentation`). */
export function usePresenting() {
  return useContext(Presenting)
}

/** A page shown alone, like a presentation: the browser in full screen, the bars of the
 * application hidden. Where the browser has no full screen (an iPhone), the bars are hidden all
 * the same. Leaves with Escape, the button that shows when the mouse moves, or when the browser
 * leaves full screen. */
function usePresentation() {
  const [on, setOn] = useState(false)
  useEffect(() => {
    if (!on) return
    const left = () => {
      if (!document.fullscreenElement) setOn(false)
    }
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOn(false)
    }
    document.addEventListener("fullscreenchange", left)
    window.addEventListener("keydown", key)
    return () => {
      document.removeEventListener("fullscreenchange", left)
      window.removeEventListener("keydown", key)
    }
  }, [on])
  const enter = async () => {
    const root = document.documentElement
    if (root.requestFullscreen && !document.fullscreenElement) {
      try {
        await root.requestFullscreen({ navigationUI: "hide" })
      } catch {
        // Refused by the browser: the bars are hidden all the same.
      }
    }
    setOn(true)
  }
  const leave = () => {
    setOn(false)
    if (document.fullscreenElement) void document.exitFullscreen()
  }
  return { on, enter, leave }
}

/** The way out of a presentation: shown a few seconds after the mouse or a finger moves. */
function LeavePresentation({ onLeave }: { onLeave: () => void }) {
  const [shown, setShown] = useState(true)
  useEffect(() => {
    let timer = window.setTimeout(() => setShown(false), 2500)
    const moved = () => {
      setShown(true)
      window.clearTimeout(timer)
      timer = window.setTimeout(() => setShown(false), 2500)
    }
    window.addEventListener("pointermove", moved)
    window.addEventListener("pointerdown", moved)
    return () => {
      window.clearTimeout(timer)
      window.removeEventListener("pointermove", moved)
      window.removeEventListener("pointerdown", moved)
    }
  }, [])
  return (
    <Button
      variant="outline"
      size="icon"
      onClick={onLeave}
      aria-label={t("Quitter le plein écran")}
      title={t("Quitter le plein écran")}
      className={cn(
        "fixed top-4 right-4 z-50 rounded-full bg-card/80 shadow-lg backdrop-blur-xl transition-opacity duration-500",
        shown ? "opacity-100" : "pointer-events-none opacity-0"
      )}
    >
      <Minimize />
    </Button>
  )
}

export function AppShell({
  live,
  children,
}: {
  live: LiveState
  children: ReactNode
}) {
  const { theme, setTheme } = useTheme()
  const user = currentUser()
  const navigate = useNavigate()
  const qc = useQueryClient()
  const version = useServerVersion()
  const update = useAvailableUpdate(user?.role === "admin")
  useProfileLanguage()
  useProfilePalette()
  const energy = useEnergy()
  const modules = useModules()
  const presentation = usePresentation()
  const [whatsNew, setWhatsNew] = useState(false)
  const pages = useQuery({
    queryKey: ["ui-pages"],
    queryFn: api.uiPages,
    staleTime: 60_000,
  }).data
  // Confort thermique as soon as an installation has Airzone (its own or through another server),
  // or a module has a device that heats or cools (a pellet stove, an electric heater).
  const airzone = !!useQuery({
    queryKey: ["status"],
    queryFn: api.status,
    staleTime: 60_000,
  }).data?.some((i) => i.airzone)
  const heaters = !!useQuery({
    queryKey: ["devices"],
    queryFn: api.devices,
    staleTime: 60_000,
  }).data?.some(isThermal)
  const climate = airzone || heaters
  const location = useLocation()
  const shown = (n: NavItem) =>
    n.when === undefined ||
    (n.when === "climate" && climate) ||
    (n.when === "energy" && modules.ours && energy) ||
    (n.when === "solar" && modules.solar) ||
    (n.when === "light" && modules.light) ||
    (n.when === "cover" && modules.cover) ||
    (n.when === "plug" && modules.plug) ||
    (n.when === "ventilation" && modules.ventilation) ||
    (n.when === "camera" && modules.camera) ||
    (n.when === "charger" && modules.charger) ||
    // This server's modules, only while the installation chosen is its own.
    (n.when === "admin" && user?.role === "admin" && modules.ours)
  // The pages of this server's modules (an « Ambiance » page…), with its installations.
  const modulePages: NavItem[] = modules.ours
    ? (pages ?? []).map((p) => ({
        to: `/m/${p.module}/${p.id}`,
        label: p.label[lang()],
        icon: uiIcon(p.icon),
        end: false,
      }))
    : []
  const withPages = NAV.map((s, i) => ({
    ...s,
    items: [...s.items.filter(shown), ...(i === 1 ? modulePages : [])],
  }))
  // A home with many pages leaves no height for Modules, also reached from the settings.
  const crowded = withPages[1].items.length > CROWDED_HOME
  const sections = withPages
    .map((s) => ({
      ...s,
      items: crowded
        ? s.items.filter((n) => !n.to.includes("tab=modules"))
        : s.items,
    }))
    .filter((s) => s.items.length > 0)
  // Modules is a tab of the settings: each of the two entries is active on its own.
  const onModules =
    location.pathname === "/settings" &&
    new URLSearchParams(location.search).get("tab") === "modules"
  // A zone's page belongs to Confort thermique.
  const active = (n: NavItem, isActive: boolean) =>
    n.to.startsWith("/settings")
      ? isActive && (n.to.includes("tab=modules") ? onModules : !onModules)
      : isActive ||
        (n.to === "/climatisation" && location.pathname.startsWith("/zones/"))
  // The bottom bar of a phone: everything but Modules (reached from the settings).
  const nav = sections
    .flatMap((s) => s.items)
    .filter((n) => !n.to.includes("tab=modules"))
  const dark =
    theme === "dark" ||
    (theme === "system" &&
      window.matchMedia("(prefers-color-scheme: dark)").matches)

  // The installation chosen in « Mes installations », under the menu entry.
  const chosenId = useSelectedInstallationId()
  const status = useQuery({
    queryKey: ["status"],
    queryFn: api.status,
    staleTime: 60_000,
  }).data
  const chosen =
    status?.find((x) => x.id === chosenId) ??
    (status?.length ? status[0] : null)

  const logout = async () => {
    await api.logout()
    qc.clear()
    forgetCameraPictures()
    navigate("/login")
  }

  return (
    <div className="fz-backdrop min-h-svh">
      <aside
        className={cn(
          "fixed inset-y-0 left-0 hidden w-64 flex-col border-r bg-sidebar/70 p-4 backdrop-blur-xl",
          !presentation.on && "md:flex"
        )}
      >
        <div className="px-2 py-3">
          <Brand />
        </div>
        <nav className="-mx-1 mt-6 flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto px-1 pb-4">
          {sections.map((section, i) => (
            <div key={section.title ?? i} className="flex flex-col gap-1">
              {section.title && (
                <div className="mt-4 px-3 pb-1 text-[11px] font-medium tracking-wide text-muted-foreground/80 uppercase">
                  {section.title}
                </div>
              )}
              {section.items.map((n) => (
                <NavLink
                  key={n.to}
                  to={n.to}
                  end={n.end}
                  className={({ isActive }) =>
                    cn(
                      "flex items-center gap-3 rounded-xl px-3 py-2.5 text-sm font-medium text-muted-foreground transition-colors hover:bg-sidebar-accent hover:text-foreground",
                      active(n, isActive) && "bg-sidebar-accent text-foreground"
                    )
                  }
                >
                  <n.icon className="size-4.5" />
                  {n.label}
                </NavLink>
              ))}
              {i === 0 && chosen && (
                <span
                  className="-mt-2 truncate pr-3 pl-10.5 text-[11px] text-muted-foreground"
                  title={t("Installation choisie")}
                >
                  {chosen.name}
                </span>
              )}
            </div>
          ))}
        </nav>
        <div className="mt-auto flex flex-col gap-1.5 px-3">
          <button
            type="button"
            onClick={() => setWhatsNew(true)}
            className="-mx-3 mb-1 flex items-center gap-3 rounded-xl px-3 py-2 text-sm text-muted-foreground transition-colors hover:bg-sidebar-accent hover:text-foreground"
          >
            <Sparkles className="size-4" />
            {t("Quoi de neuf")}
          </button>
          <LiveIndicator state={live} />
          {version && (
            <span className="text-xs text-muted-foreground/70">
              Breezone {version} ·{" "}
              <a
                href={appUrl("/third-party-licenses.txt")}
                target="_blank"
                rel="noopener noreferrer"
                className="hover:text-foreground hover:underline"
              >
                {t("Licences")}
              </a>
            </span>
          )}
          {update?.available && update.latest && (
            <Link
              to="/settings?tab=breezone"
              className="text-xs font-medium text-primary hover:underline"
            >
              {t("Breezone {version} disponible", { version: update.latest })}
            </Link>
          )}
        </div>
      </aside>

      <div className={cn(!presentation.on && "md:pl-64")}>
        <header
          className={cn(
            "sticky top-0 z-30 flex h-16 items-center gap-3 border-b bg-background/70 px-4 backdrop-blur-xl md:px-8",
            presentation.on && "hidden"
          )}
        >
          <div className="md:hidden">
            <BrandMark className="size-8" />
          </div>
          <div className="md:hidden">
            <LiveIndicator state={live} />
          </div>
          <div className="ml-auto flex items-center gap-1">
            <Button
              variant="ghost"
              size="icon"
              onClick={() => void presentation.enter()}
              aria-label={t("Plein écran")}
              title={t("Plein écran")}
            >
              <Maximize />
            </Button>
            <Button
              variant="ghost"
              size="icon"
              onClick={() => setTheme(dark ? "light" : "dark")}
              aria-label={t("Changer de thème")}
            >
              {dark ? <Sun /> : <Moon />}
            </Button>
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <Button variant="ghost" className="gap-2 rounded-full px-2">
                  <span className="inline-flex size-8 items-center justify-center rounded-full bg-primary/15 text-sm font-semibold text-primary uppercase">
                    {user?.username.slice(0, 1) ?? "?"}
                  </span>
                  <span className="hidden text-sm sm:inline">
                    {user?.username}
                  </span>
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end" className="w-52">
                <DropdownMenuLabel>
                  {user?.username}
                  <div className="text-xs font-normal text-muted-foreground">
                    {user?.role === "admin"
                      ? t("Administrateur")
                      : t("Utilisateur")}
                  </div>
                </DropdownMenuLabel>
                <DropdownMenuSeparator />
                <DropdownMenuItem
                  onClick={() => navigate("/settings?tab=account")}
                >
                  <Settings /> {t("Mon compte")}
                </DropdownMenuItem>
                <DropdownMenuItem onClick={() => setWhatsNew(true)}>
                  <Sparkles /> {t("Quoi de neuf")}
                </DropdownMenuItem>
                <DropdownMenuItem onClick={logout} variant="destructive">
                  <LogOut /> {t("Se déconnecter")}
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem asChild>
                  <a href={ANDROID_APP_URL} target="_blank" rel="noopener">
                    <Smartphone /> {t("Application Android")}
                  </a>
                </DropdownMenuItem>
                {version && (
                  <>
                    <DropdownMenuSeparator />
                    <div className="px-2 py-1.5 text-xs text-muted-foreground">
                      {t("Serveur Breezone {version}", { version })}
                    </div>
                  </>
                )}
              </DropdownMenuContent>
            </DropdownMenu>
          </div>
        </header>
        <main
          className={cn(
            "mx-auto",
            presentation.on
              ? "max-w-[1800px] px-4 py-6 md:px-10 md:py-8"
              : "px-4 pt-6 pb-28 md:px-8 md:pb-12",
            // The pages of the modules (a mixing console) take the width of the screen.
            !presentation.on &&
              (location.pathname.startsWith("/m/")
                ? "max-w-[1800px]"
                : "max-w-7xl")
          )}
        >
          <Presenting.Provider value={presentation.on}>
            {!presentation.on && <PageNotices />}
            {children}
          </Presenting.Provider>
        </main>
      </div>
      {presentation.on && <LeavePresentation onLeave={presentation.leave} />}
      {!presentation.on && (
        <WhatsNew asked={whatsNew} onAskedChange={setWhatsNew} />
      )}

      <nav
        className={cn(
          "fixed inset-x-3 bottom-3 z-40 flex overflow-x-auto rounded-3xl border bg-card/80 p-1.5 shadow-2xl backdrop-blur-xl md:hidden",
          presentation.on && "hidden"
        )}
      >
        {nav.map(({ to, label, icon: Icon, end }) => (
          <NavLink
            key={to}
            to={to}
            end={end}
            className={({ isActive }) =>
              cn(
                "flex min-w-16 flex-1 flex-col items-center gap-1 rounded-2xl py-2 text-[11px] text-muted-foreground",
                isActive && "bg-primary/12 text-primary"
              )
            }
          >
            <Icon className="size-5" />
            <span className="max-w-full truncate px-0.5">{label}</span>
          </NavLink>
        ))}
      </nav>
    </div>
  )
}

export function PageHeader({
  title,
  description,
  actions,
}: {
  title: ReactNode
  description?: ReactNode
  actions?: ReactNode
}) {
  return (
    <div className="mb-6 flex flex-wrap items-end justify-between gap-4">
      <div className="min-w-0">
        <h1 className="font-heading text-2xl font-semibold tracking-tight md:text-3xl">
          {title}
        </h1>
        {description && (
          <div className="mt-1 text-sm text-muted-foreground">
            {description}
          </div>
        )}
      </div>
      {actions && (
        <div className="flex flex-wrap items-center gap-2">{actions}</div>
      )}
    </div>
  )
}
