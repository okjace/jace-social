package dev.jacedeb.jacesocial.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import coil.compose.AsyncImage
import dev.jacedeb.jacesocial.data.Store

/** Your servers as a grid of glass cards; tap one to open it. The badge leaves out muted channels. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ServersScreen(store: Store, open: (id: String, name: String) -> Unit) {
    val servers by store.servers.collectAsState()
    val me by store.me.collectAsState()
    val muted = me?.settings?.muted ?: emptyList()
    Column(Modifier.fillMaxSize()) {
        val nav = LocalNav.current
        TopAppBar(colors = glassBarColors(), title = { Text("Servers", fontWeight = FontWeight.Bold) },
            actions = { androidx.compose.material3.TextButton(onClick = { nav.go("add-server") }) { Text("＋ Add") } })
        LazyVerticalGrid(GridCells.Adaptive(150.dp), Modifier.fillMaxSize(), contentPadding = PaddingValues(12.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            if (servers.isEmpty()) item(span = { GridItemSpan(maxLineSpan) }) {
                Text("You're not in any servers yet. Tap ＋ Add to make one or join one with an invite.", color = JaceColors.muted, modifier = Modifier.padding(8.dp))
            }
            items(servers, key = { it.id }) { s ->
                val unread = s.unreadSkipping(muted)
                Column(Modifier.fillMaxWidth().glass(RoundedCornerShape(24.dp)).clickable { open(s.id, s.name) }.padding(14.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Row(verticalAlignment = Alignment.Top) {
                        IconPic(s.name, s.icon_url, 52, RoundedCornerShape(16.dp))
                        Spacer(Modifier.weight(1f))
                        if (muted.contains(s.id)) Text("🔕")
                        else if (unread > 0) UnreadBadge(unread)
                    }
                    Text(s.name, fontWeight = FontWeight.Bold, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    Text(if (s.role == "owner") "Yours" else if (unread > 0) "$unread new" else "Up to date",
                        color = JaceColors.muted, style = MaterialTheme.typography.bodySmall)
                }
            }
            item(key = "add") {
                Column(Modifier.fillMaxWidth().glass(RoundedCornerShape(24.dp), GlassLevel.Soft).clickable { nav.go("add-server") }.padding(14.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Box(Modifier.size(52.dp).glass(RoundedCornerShape(16.dp), tint = JaceColors.green.copy(alpha = 0.5f)), contentAlignment = Alignment.Center) {
                        Text("＋", fontWeight = FontWeight.Bold, style = MaterialTheme.typography.titleLarge)
                    }
                    Text("Add a server", fontWeight = FontWeight.Bold)
                    Text("Make one or join with an invite", color = JaceColors.muted, style = MaterialTheme.typography.bodySmall)
                }
            }
        }
    }
}
