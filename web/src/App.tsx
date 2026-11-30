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
import { ThisServerOnly } from "@/components/this-server-only"
import { LoginPage, SetupPage } from "@/pages/auth"
import { DashboardPage } from "@/pages/dashboard"
import { OverviewPage } from "@/pages/overview"

// Secondary pages are loaded on demand (the charts library is heavy).
const ZonePage = lazy(() =>
  import("@/pages/zone").then((m) => ({ default: m.ZonePage }))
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
const VentilationPage = lazy(() =>
  import("@/pages/ventilation").then((m) => ({ default: m.VentilationPage }))
)
const ShuttersPage = lazy(() =>
  import("@/pages/shutters").then((m) => ({ default: m.ShuttersPage }))
)
const CamerasPage = lazy(() =>
  import("@/pages/cameras").then((m) => ({ default: m.CamerasPage }))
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
            path="/energie"
            element={
              <ThisServerOnly>
                <EnergyPage />
              </ThisServerOnly>
            }
          />
          <Route
            path="/recharge"
            element={
              <ThisServerOnly>
                <ChargingPage />
              </ThisServerOnly>
            }
          />
          <Route
            path="/recharge/profils"
            element={
              <ThisServerOnly>
                <ChargeProfilesPage />
              </ThisServerOnly>
            }
          />
          <Route
            path="/solaire"
            element={
              <ThisServerOnly>
                <SolarPage />
              </ThisServerOnly>
            }
          />
          <Route
            path="/lumieres"
            element={
              <ThisServerOnly>
                <LightsPage />
              </ThisServerOnly>
            }
          />
          <Route
            path="/volets"
            element={
              <ThisServerOnly>
                <ShuttersPage />
              </ThisServerOnly>
            }
          />
          <Route
            path="/cameras"
            element={
              <ThisServerOnly>
                <CamerasPage />
              </ThisServerOnly>
            }
          />
          <Route
            path="/ventilation"
            element={
              <ThisServerOnly>
                <VentilationPage />
              </ThisServerOnly>
            }
          />
          <Route
            path="/m/:module/:page"
            element={
              <ThisServerOnly>
                <ModulePage />
              </ThisServerOnly>
            }
          />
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
