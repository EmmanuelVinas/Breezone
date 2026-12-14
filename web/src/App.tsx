import { Suspense, lazy, useSyncExternalStore } from "react"
import {
  BrowserRouter,
  Navigate,
  Route,
  Routes,
  useLocation,
} from "react-router"
import { useQuery } from "@tanstack/react-query"
import { api, isSignedIn, onAuthChange } from "@/lib/api"
import { basePath } from "@/lib/base"
import { useLive } from "@/hooks/use-live"
import { AppShell } from "@/components/app-shell"
import { LoginPage, SetupPage } from "@/pages/auth"
import { DashboardPage } from "@/pages/dashboard"
import { OverviewPage } from "@/pages/overview"

// Secondary pages are loaded on demand (the charts library is heavy).
const ZonePage = lazy(() =>
  import("@/pages/zone").then((m) => ({ default: m.ZonePage }))
)
const HeaterRoomPage = lazy(() =>
  import("@/pages/heater-room").then((m) => ({ default: m.HeaterRoomPage }))
)
const ModulePage = lazy(() =>
  import("@/pages/module-page").then((m) => ({ default: m.ModulePage }))
)
const RoutinesPage = lazy(() =>
  import("@/pages/routines").then((m) => ({ default: m.RoutinesPage }))
)
const SchedulesPage = lazy(() =>
  import("@/pages/routines").then((m) => ({ default: m.SchedulesPage }))
)
const ActivityPage = lazy(() =>
  import("@/pages/activity").then((m) => ({ default: m.ActivityPage }))
)
const EnergyPage = lazy(() =>
  import("@/pages/energy").then((m) => ({ default: m.EnergyPage }))
)
const ChargingPage = lazy(() =>
  import("@/pages/charging").then((m) => ({ default: m.ChargingPage }))
)
const ChargeProfilesPage = lazy(() =>
  import("@/pages/charge-profiles").then((m) => ({
    default: m.ChargeProfilesPage,
  }))
)
const SolarPage = lazy(() =>
  import("@/pages/solar").then((m) => ({ default: m.SolarPage }))
)
const LightsPage = lazy(() =>
  import("@/pages/lights").then((m) => ({ default: m.LightsPage }))
)
const PlugsPage = lazy(() =>
  import("@/pages/plugs").then((m) => ({ default: m.PlugsPage }))
)
const VentilationPage = lazy(() =>
  import("@/pages/ventilation").then((m) => ({ default: m.VentilationPage }))
)
const ShuttersPage = lazy(() =>
  import("@/pages/shutters").then((m) => ({ default: m.ShuttersPage }))
)
const CamerasPage = lazy(() =>
  import("@/pages/cameras").then((m) => ({ default: m.CamerasPage }))
)
const WelcomePage = lazy(() =>
  import("@/pages/welcome").then((m) => ({ default: m.WelcomePage }))
)
const SettingsPage = lazy(() =>
  import("@/pages/settings").then((m) => ({ default: m.SettingsPage }))
)

function useSignedIn() {
  return useSyncExternalStore((cb) => {
    const off = onAuthChange(cb)
    return () => {
      off()
    }
  }, isSignedIn)
}

function Protected() {
  const signedIn = useSignedIn()
  const live = useLive(signedIn)
  const location = useLocation()
  if (!signedIn)
    return <Navigate to="/login" replace state={{ from: location.pathname }} />
  return (
    <AppShell live={live}>
      <Suspense fallback={null}>
        <Routes>
          <Route path="/" element={<DashboardPage />} />
          <Route path="/installations/:id" element={<DashboardPage />} />
          <Route path="/maison" element={<OverviewPage />} />
          <Route
            path="/climatisation"
            element={<DashboardPage view="climate" />}
          />
          <Route path="/zones/:inst/:sys/:zone" element={<ZonePage />} />
          <Route
            path="/climatisation/radiateurs/:key"
            element={<HeaterRoomPage />}
          />
          <Route path="/energie" element={<EnergyPage />} />
          <Route path="/recharge" element={<ChargingPage />} />
          <Route path="/recharge/profils" element={<ChargeProfilesPage />} />
          <Route path="/solaire" element={<SolarPage />} />
          <Route path="/lumieres" element={<LightsPage />} />
          <Route path="/volets" element={<ShuttersPage />} />
          <Route path="/prises" element={<PlugsPage />} />
          <Route path="/cameras" element={<CamerasPage />} />
          <Route path="/ventilation" element={<VentilationPage />} />
          <Route path="/m/:module/:page" element={<ModulePage />} />
          <Route path="/programmations" element={<SchedulesPage />} />
          <Route path="/routines" element={<RoutinesPage />} />
          <Route path="/activity" element={<ActivityPage />} />
          <Route path="/settings" element={<SettingsPage />} />
          <Route path="*" element={<Navigate to="/" replace />} />
        </Routes>
      </Suspense>
    </AppShell>
  )
}

function Gate() {
  const setup = useQuery({
    queryKey: ["setup"],
    queryFn: api.setupStatus,
    staleTime: Infinity,
  })
  const signedIn = useSignedIn()
  if (setup.isLoading) return null
  if (setup.data?.needs_setup) {
    return (
      <Routes>
        <Route path="*" element={<SetupPage />} />
      </Routes>
    )
  }
  return (
    <Routes>
      <Route
        path="/login"
        element={signedIn ? <Navigate to="/" replace /> : <LoginPage />}
      />
      <Route
        path="/bienvenue"
        element={
          signedIn ? (
            <Suspense fallback={null}>
              <WelcomePage />
            </Suspense>
          ) : (
            <Navigate to="/login" replace />
          )
        }
      />
      <Route path="/*" element={<Protected />} />
    </Routes>
  )
}

export default function App() {
  return (
    <BrowserRouter basename={basePath || undefined}>
      <Gate />
    </BrowserRouter>
  )
}
