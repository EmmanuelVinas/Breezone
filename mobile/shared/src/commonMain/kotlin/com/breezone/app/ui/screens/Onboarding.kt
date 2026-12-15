package com.breezone.app.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.material3.SheetValue
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.breezone.app.APP_VERSION
import com.breezone.app.data.News
import com.breezone.app.data.NewsItem
import com.breezone.app.resources.Res
import com.breezone.app.resources.tips_next
import com.breezone.app.resources.news_got_it
import com.breezone.app.resources.news_more
import com.breezone.app.resources.news_server_app
import com.breezone.app.resources.news_since
import com.breezone.app.resources.news_this_version
import com.breezone.app.resources.news_title
import com.breezone.app.resources.tips_arrange_text
import com.breezone.app.resources.tips_arrange_title
import com.breezone.app.resources.tips_count
import com.breezone.app.resources.tips_done
import com.breezone.app.resources.tips_installation_text
import com.breezone.app.resources.tips_installation_title
import com.breezone.app.resources.tips_pages_text
import com.breezone.app.resources.tips_pages_title
import com.breezone.app.resources.welcome_connect
import com.breezone.app.resources.welcome_demo
import com.breezone.app.resources.welcome_energy_text
import com.breezone.app.resources.welcome_energy_title
import com.breezone.app.resources.welcome_home_text
import com.breezone.app.resources.welcome_home_title
import com.breezone.app.resources.welcome_local_text
import com.breezone.app.resources.welcome_local_title
import com.breezone.app.resources.welcome_qr
import com.breezone.app.resources.welcome_skip
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.theme.Fz
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.StringResource
import org.jetbrains.compose.resources.pluralStringResource
import org.jetbrains.compose.resources.stringResource

private class WelcomePage(val title: StringResource, val text: StringResource, val icon: ImageVector)

private val WELCOME = listOf(
    WelcomePage(Res.string.welcome_home_title, Res.string.welcome_home_text, FzIcons.House),
    WelcomePage(Res.string.welcome_energy_title, Res.string.welcome_energy_text, FzIcons.Zap),
    WelcomePage(Res.string.welcome_local_title, Res.string.welcome_local_text, FzIcons.Server),
)

/** Before the first server: what Breezone is, then connect one or try the demo. */
@Composable
fun WelcomeScreen(onConnect: () -> Unit, onDemo: () -> Unit) {
    val pager = rememberPagerState { WELCOME.size }
    val scope = rememberCoroutineScope()
    Column(
        Modifier.fillMaxSize().statusBarsPadding().navigationBarsPadding().padding(horizontal = 20.dp, vertical = 12.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
            TextButton(onClick = onConnect) { Text(stringResource(Res.string.welcome_skip), color = Fz.colors.muted) }
        }
        HorizontalPager(pager, Modifier.weight(1f).fillMaxWidth()) { i ->
            val page = WELCOME[i]
            Column(
                Modifier.fillMaxSize().verticalScroll(rememberScrollState()),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                Box(
                    Modifier.size(220.dp).background(
                        Brush.radialGradient(listOf(MaterialTheme.colorScheme.primary.copy(alpha = 0.28f), Color.Transparent)),
                        CircleShape,
                    ),
                    contentAlignment = Alignment.Center,
                ) {
                    Box(
                        Modifier.size(112.dp).clip(CircleShape).background(
                            Brush.sweepGradient(listOf(Fz.colors.cool, MaterialTheme.colorScheme.primary, Fz.colors.heat, Fz.colors.cool)),
                        ),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(page.icon, null, Modifier.size(40.dp), tint = Color.White)
                    }
                }
                Spacer(Modifier.height(24.dp))
                Text(
                    stringResource(page.title),
                    style = MaterialTheme.typography.headlineMedium,
                    fontWeight = FontWeight.SemiBold,
                    textAlign = TextAlign.Center,
                )
                Spacer(Modifier.height(12.dp))
                Text(
                    stringResource(page.text),
                    style = MaterialTheme.typography.bodyLarge,
                    color = Fz.colors.muted,
                    textAlign = TextAlign.Center,
                    modifier = Modifier.widthIn(max = 320.dp),
                )
            }
        }
        Row(Modifier.padding(vertical = 16.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            repeat(WELCOME.size) { i ->
                val on = pager.currentPage == i
                Box(
                    Modifier
                        .height(7.dp)
                        .width(if (on) 22.dp else 7.dp)
                        .clip(CircleShape)
                        .background(if (on) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.secondaryContainer)
                        .clickable(role = Role.Tab) { scope.launch { pager.animateScrollToPage(i) } },
                )
            }
        }
        Button(onClick = onConnect, modifier = Modifier.fillMaxWidth().height(54.dp), shape = Fz.shapes.field) {
            Text(stringResource(Res.string.welcome_connect))
        }
        Spacer(Modifier.height(10.dp))
        OutlinedButton(onClick = onDemo, modifier = Modifier.fillMaxWidth().height(54.dp), shape = Fz.shapes.field) {
            Text(stringResource(Res.string.welcome_demo))
        }
        Caption(stringResource(Res.string.welcome_qr), Modifier.padding(top = 12.dp, bottom = 4.dp))
    }
}

private fun newsIcon(name: String): ImageVector = when (name) {
    "palette" -> FzIcons.Palette
    "music" -> FzIcons.Music
    "energy" -> FzIcons.Zap
    "routine" -> FzIcons.Clock
    "server" -> FzIcons.Server
    "history" -> FzIcons.History
    else -> FzIcons.Sparkles
}

@Composable
private fun newsColor(name: String): Color = when (name) {
    "palette", "music" -> Fz.colors.fan
    "energy" -> Fz.colors.warning
    "server" -> Fz.colors.cool
    "history" -> Fz.colors.dry
    else -> MaterialTheme.colorScheme.primary
}

/** At most this many points at first; the others on demand. */
private const val SHOWN = 3

/** « Quoi de neuf » of a server: the news of the versions installed since the account last looked. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun WhatsNewSheet(news: News, onDismiss: () -> Unit) {
    val items = news.releases.flatMap { it.items }
    var more by remember { mutableStateOf(false) }
    val shown = if (more) items else items.take(SHOWN)
    val oldest = news.releases.lastOrNull()?.version
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = rememberBottomSheetState(SheetValue.Hidden, setOf(SheetValue.Hidden, SheetValue.Expanded))) {
        Column(
            Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 20.dp).padding(bottom = 24.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    stringResource(Res.string.news_server_app, news.version, APP_VERSION),
                    fontSize = 12.sp,
                    color = MaterialTheme.colorScheme.primary,
                    modifier = Modifier.clip(RoundedCornerShape(10.dp)).background(MaterialTheme.colorScheme.secondaryContainer).padding(horizontal = 10.dp, vertical = 4.dp),
                )
            }
            Text(stringResource(Res.string.news_title), style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(top = 10.dp))
            Muted(if (oldest != null && oldest != news.version) stringResource(Res.string.news_since, oldest) else stringResource(Res.string.news_this_version))
            Spacer(Modifier.height(4.dp))
            shown.forEachIndexed { i, item ->
                if (i > 0) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                NewsRow(item)
            }
            if (items.size > shown.size) {
                TextButton(onClick = { more = true }) {
                    Text(pluralStringResource(Res.plurals.news_more, items.size - shown.size, items.size - shown.size))
                    Icon(FzIcons.ChevronRight, null, Modifier.size(14.dp))
                }
            }
            Button(onClick = onDismiss, modifier = Modifier.fillMaxWidth().padding(top = 8.dp).height(50.dp), shape = Fz.shapes.field) {
                Text(stringResource(Res.string.news_got_it))
            }
        }
    }
}

@Composable
private fun NewsRow(item: NewsItem) {
    val color = newsColor(item.icon)
    Row(Modifier.fillMaxWidth().padding(vertical = 12.dp), verticalAlignment = Alignment.Top) {
        Box(Modifier.size(40.dp).clip(RoundedCornerShape(14.dp)).background(color.copy(alpha = 0.2f)), contentAlignment = Alignment.Center) {
            Icon(newsIcon(item.icon), null, Modifier.size(20.dp), tint = color)
        }
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(item.title, style = MaterialTheme.typography.titleSmall)
            Text(item.text, style = MaterialTheme.typography.bodyMedium, color = Fz.colors.muted, modifier = Modifier.padding(top = 2.dp))
        }
    }
}

private enum class Tip(val title: StringResource, val text: StringResource, val align: Alignment, val arrowEnd: Boolean, val arrowUp: Boolean) {
    Arrange(Res.string.tips_arrange_title, Res.string.tips_arrange_text, Alignment.TopEnd, arrowEnd = true, arrowUp = true),
    Installation(Res.string.tips_installation_title, Res.string.tips_installation_text, Alignment.TopStart, arrowEnd = false, arrowUp = true),
    Pages(Res.string.tips_pages_title, Res.string.tips_pages_text, Alignment.BottomCenter, arrowEnd = false, arrowUp = false),
}

/**
 * The tips of the home, the first time: one bubble at a time, near what it tells of (the pencil,
 * the name of the installation, the bar of the pages).
 */
@Composable
fun BoxScope.HomeTips(onDone: () -> Unit) {
    var index by remember { mutableIntStateOf(0) }
    val tip = Tip.entries[index]
    val last = index == Tip.entries.lastIndex
    Box(Modifier.matchParentSize().background(Color.Black.copy(alpha = 0.55f)).clickable(onClick = {}, indication = null, interactionSource = null))
    Column(
        Modifier.align(tip.align).statusBarsPadding().padding(horizontal = 16.dp, vertical = 64.dp).widthIn(max = 320.dp),
        horizontalAlignment = if (tip.arrowEnd) Alignment.End else Alignment.Start,
    ) {
        if (tip.arrowUp) Arrow(Modifier.padding(horizontal = 18.dp))
        Column(
            Modifier.clip(RoundedCornerShape(18.dp)).background(MaterialTheme.colorScheme.primary).padding(14.dp),
        ) {
            val on = MaterialTheme.colorScheme.onPrimary
            Text(stringResource(tip.title), color = on, fontWeight = FontWeight.SemiBold)
            Text(stringResource(tip.text), color = on, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(top = 2.dp))
            Row(Modifier.fillMaxWidth().padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(stringResource(Res.string.tips_count, index + 1, Tip.entries.size), color = on.copy(alpha = 0.75f), fontSize = 13.sp, modifier = Modifier.weight(1f))
                TextButton(onClick = { if (last) onDone() else index++ }) {
                    Text(stringResource(if (last) Res.string.tips_done else Res.string.tips_next), color = on, fontWeight = FontWeight.SemiBold)
                }
            }
        }
        if (!tip.arrowUp) Arrow(Modifier.padding(horizontal = 18.dp), up = false)
    }
}

@Composable
private fun Arrow(modifier: Modifier, up: Boolean = true) {
    val color = MaterialTheme.colorScheme.primary
    androidx.compose.foundation.Canvas(modifier.size(width = 16.dp, height = 8.dp)) {
        val path = androidx.compose.ui.graphics.Path().apply {
            if (up) {
                moveTo(0f, size.height); lineTo(size.width / 2, 0f); lineTo(size.width, size.height)
            } else {
                moveTo(0f, 0f); lineTo(size.width / 2, size.height); lineTo(size.width, 0f)
            }
            close()
        }
        drawPath(path, color)
    }
}
