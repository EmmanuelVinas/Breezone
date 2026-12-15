package com.breezone.app.ui

import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.runComposeUiTest
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.toRoute
import com.breezone.app.data.CurrentInstallation
import com.breezone.app.data.ServerAccount
import com.breezone.app.data.ServerState
import com.breezone.app.ui.home.AppPage
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * Changing installation: the pages of the bar (whose state [switchTo] saves and restores) must show
 * the installation chosen, never the one left.
 */
@OptIn(ExperimentalTestApi::class)
class InstallationNavigationTest {
    private val servers = listOf(
        ServerState(ServerAccount("a", "http://192.168.1.2", "A", "admin")),
        ServerState(ServerAccount("b", "http://192.168.1.3", "B", "admin")),
    )
    private val house = CurrentInstallation("a", 1)
    private val office = CurrentInstallation("a", 2)
    private val workshop = CurrentInstallation("b", 1)

    @Test
    fun theAppOpensOnTheInstallationChosen() {
        assertEquals(HouseRoute("a", 2), startRoute(servers, office))
        assertEquals(HomeRoute, startRoute(servers, CurrentInstallation("gone", 1)))
        assertEquals(HomeRoute, startRoute(servers, null))
        assertEquals(AddServerRoute(), startRoute(emptyList(), house))
        assertEquals(WelcomeRoute, startRoute(emptyList(), null, welcomed = false))
        assertEquals(HomeRoute, startRoute(servers, null, welcomed = false))
    }

    @Test
    fun thePagesOfTheBarFollowTheInstallationChosen() = runComposeUiTest {
        var current by mutableStateOf<CurrentInstallation?>(house)
        lateinit var nav: NavHostController
        setContent {
            InstallationNavigation(current) { controller ->
                nav = controller
                NavHost(controller, startDestination = remember { startRoute(servers, current) }) {
                    composable<HomeRoute> { Text("installations") }
                    composable<HouseRoute> { Text("home ${it.toRoute<HouseRoute>().let { r -> "${r.serverId}/${r.installationId}" }}") }
                    composable<InstallationRoute> { Text("climate ${it.toRoute<InstallationRoute>().let { r -> "${r.serverId}/${r.installationId}" }}") }
                    composable<RoutinesRoute> { Text("routines ${it.toRoute<RoutinesRoute>().let { r -> "${r.serverId}/${r.installationId}" }}") }
                    composable<LightsRoute> { Text("lights ${it.toRoute<LightsRoute>().serverId}") }
                }
            }
        }

        fun visit(c: CurrentInstallation) {
            onNodeWithText("home ${c.serverId}/${c.installationId}").assertExists()
            for ((page, text) in listOf(AppPage.Climate to "climate", AppPage.Routines to "routines")) {
                runOnIdle { switchTo(nav, page.route(c)) }
                onNodeWithText("$text ${c.serverId}/${c.installationId}").assertExists()
            }
            runOnIdle { switchTo(nav, AppPage.Lights.route(c)) }
            onNodeWithText("lights ${c.serverId}").assertExists()
            runOnIdle { switchTo(nav, AppPage.Home.route(c)) }
        }

        fun choose(c: CurrentInstallation) {
            // As from the house: the list of the installations, then the one chosen.
            runOnIdle { nav.navigate(HomeRoute) }
            onNodeWithText("installations").assertExists()
            runOnIdle { current = c }
        }

        visit(house)
        for (next in listOf(office, house, workshop, office)) {
            choose(next)
            visit(next)
        }
    }
}
