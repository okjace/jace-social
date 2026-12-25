package dev.jacedeb.jacesocial.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dev.jacedeb.jacesocial.data.Api
import dev.jacedeb.jacesocial.data.Person
import dev.jacedeb.jacesocial.data.jo
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable

// Poly+ (Polyfrost's friends and chat, the one in OneClient and Jace OneClient) inside Jace Social:
// the server talks to Poly+ (server/lib/polyplus.ts). Linking happens once in the desktop app,
// which proves the Minecraft account to Mojang itself; phones only read and answer.

@Serializable data class PolyState(val linked: Boolean = false, val available: Boolean = false, val name: String? = null, val uuid: String? = null)
@Serializable data class PolyPerson(val uuid: String, val name: String = "", val avatar_url: String? = null)
@Serializable data class PolyFriend(val uuid: String, val name: String = "", val avatar_url: String? = null, val online: Boolean = false, val best: Boolean = false)
@Serializable data class PolyRequest(val id: Int, val uuid: String, val name: String = "", val avatar_url: String? = null)
@Serializable data class PolyFriends(val friends: List<PolyFriend> = emptyList(), val incoming: List<PolyRequest> = emptyList(), val outgoing: List<PolyRequest> = emptyList())
@Serializable data class PolyLast(val content: String = "", val sender: String = "", val sender_name: String = "", val sent_at: String = "")
@Serializable data class PolyChat(val id: Int, val kind: String = "dm", val name: String = "", val avatar_url: String? = null,
                                  val members: List<PolyPerson> = emptyList(), val unread: Boolean = false, val last_message: PolyLast? = null)
@Serializable data class PolyChats(val chats: List<PolyChat> = emptyList())
@Serializable data class PolyMessage(val id: Long, val uuid: String, val name: String = "", val avatar_url: String? = null,
                                     val content: String = "", val sent_at: String = "", val edited_at: String? = null)
@Serializable data class PolyMessages(val messages: List<PolyMessage> = emptyList(), val me: String = "")
@Serializable data class PolyId(val id: Int)

suspend fun Api.polyState(): PolyState = get("/polyplus")
suspend fun Api.polyChats(): PolyChats = get("/polyplus/chats")
suspend fun Api.polyFriends(): PolyFriends = get("/polyplus/friends")
suspend fun Api.polyMessages(id: Int, before: Long? = null): PolyMessages = get("/polyplus/chats/$id/messages" + (before?.let { "?before=$it" } ?: ""))
suspend fun Api.polySend(id: Int, text: String): PolyMessage = post("/polyplus/chats/$id/messages", jo("content" to text))
suspend fun Api.polyRead(id: Int, message: Long) { call("POST", "/polyplus/chats/$id/read", jo("message_id" to message).toString()) }
suspend fun Api.polyOpenDm(uuid: String): PolyId = post("/polyplus/dm/$uuid")
suspend fun Api.polyAnswer(request: Int, accept: Boolean) { call("POST", "/polyplus/requests/$request", jo("accept" to accept).toString()) }
suspend fun Api.polyUnlink() { call("DELETE", "/polyplus") }

private fun PolyPerson.asPerson() = Person(uuid = uuid, name = name, avatar_url = avatar_url)
private fun PolyFriend.asPerson() = Person(uuid = uuid, name = name, avatar_url = avatar_url, online = online, status = if (online) "online" else "offline")
private fun PolyRequest.asPerson() = Person(uuid = uuid, name = name, avatar_url = avatar_url)

/** Poly+: your chats and friends there, or how to link it. */
@Composable
fun PolyPlusScreen() {
    val store = LocalStore.current
    val nav = LocalNav.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var state by remember { mutableStateOf<PolyState?>(null) }
    var chats by remember { mutableStateOf<List<PolyChat>?>(null) }
    var friends by remember { mutableStateOf<PolyFriends?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var tab by remember { mutableStateOf(0) }
    var unlinking by remember { mutableStateOf(false) }

    suspend fun load() {
        runCatching { store.api.polyChats() }.onSuccess { chats = it.chats; error = null }.onFailure { error = it.message }
        runCatching { store.api.polyFriends() }.onSuccess { friends = it }
        if (error?.contains("link Poly+ again") == true) state = PolyState(linked = false, available = true)
    }
    LaunchedEffect(Unit) {
        state = runCatching { store.api.polyState() }.getOrElse { error = it.message; PolyState() }
        while (state?.linked == true) { load(); delay(15_000) }
    }

    Page("Poly+", scroll = true, actions = {
        if (state?.linked == true) {
            IconButton(onClick = { scope.launch { load() } }) { Icon(Icons.Filled.Refresh, "Refresh") }
            TextButton(onClick = { unlinking = true }) { Text("Unlink", color = JaceColors.muted) }
        }
    }) {
        val s = state
        when {
            s == null -> Muted("Loading…")
            !s.linked -> {
                Heading("Link Poly+")
                Text("Poly+ is Polyfrost's friends and chat service, the one in OneClient and Jace OneClient. Link it to read your Poly+ chats here and answer them.")
                Muted("Poly+ signs in with your Minecraft account, and Jace Social never takes your Microsoft or Minecraft sign-in onto its server. " +
                    "So link Poly+ once in the Jace Social desktop app (Poly+ in the sidebar, then Link Poly+): your computer proves your account to Mojang itself. " +
                    "After that your Poly+ chats show up here too.")
                if (!s.available) Text("Poly+ isn't turned on for Jace Social yet.", color = JaceColors.red)
                OutlinedButton(onClick = { openUrl(context, "${store.api.base}/#download") }) { Text("Get the desktop app") }
                Muted("Poly+ is run by Polyfrost, not Jace Social: its terms and privacy policy cover what you send there.")
            }
            else -> {
                Muted("Signed in to Poly+ as ${s.name}")
                error?.let { Text(it, color = JaceColors.red) }
                val incoming = friends?.incoming.orEmpty()
                TabRow(selectedTabIndex = tab) {
                    Tab(selected = tab == 0, onClick = { tab = 0 }, text = { Text("Chats") })
                    Tab(selected = tab == 1, onClick = { tab = 1 }, text = { Text(if (incoming.isEmpty()) "Friends" else "Friends (${incoming.size})") })
                }
                if (tab == 0) {
                    val list = chats
                    if (list == null) Muted("Loading your Poly+ chats…")
                    else if (list.isEmpty()) Muted("No Poly+ chats yet. Message a friend from Friends.")
                    for (c in list.orEmpty()) Row(Modifier.fillMaxWidth().clickable { nav.go("polyplus-chat/${c.id}?title=${enc(c.name)}") }
                        .padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                        Avatar(Person(uuid = c.id.toString(), name = c.name, avatar_url = c.avatar_url), 44)
                        Spacer(Modifier.width(12.dp))
                        Column(Modifier.weight(1f)) {
                            Text(c.name, fontWeight = if (c.unread) FontWeight.Bold else FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            val last = c.last_message
                            Text(when {
                                last != null && c.kind == "group" && last.sender_name.isNotBlank() -> "${last.sender_name}: ${last.content}"
                                last != null -> last.content
                                c.kind == "group" -> "${c.members.size} members"
                                else -> "No messages yet"
                            }, color = if (c.unread) MaterialTheme.colorScheme.onBackground else JaceColors.muted,
                                maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodySmall)
                        }
                        if (c.unread) Text("●", color = JaceColors.green)
                    }
                } else {
                    val f = friends
                    if (f == null) Muted("Loading your Poly+ friends…")
                    if (incoming.isNotEmpty()) SectionTitle("Friend requests — ${incoming.size}")
                    for (r in incoming) Row(verticalAlignment = Alignment.CenterVertically) {
                        Avatar(r.asPerson(), 40); Spacer(Modifier.width(12.dp))
                        Text(r.name, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                        TextButton(onClick = { scope.launch { if (store.act { it.polyAnswer(r.id, true) }) load() } }) { Text("Accept") }
                        TextButton(onClick = { scope.launch { if (store.act { it.polyAnswer(r.id, false) }) load() } }) { Text("Decline", color = JaceColors.muted) }
                    }
                    if (f != null) SectionTitle("Friends — ${f.friends.count { it.online }} online of ${f.friends.size}")
                    if (f != null && f.friends.isEmpty()) Muted("No Poly+ friends yet. Add them in OneClient or Jace OneClient.")
                    for (p in f?.friends.orEmpty()) Row(verticalAlignment = Alignment.CenterVertically) {
                        Avatar(p.asPerson(), 40); Spacer(Modifier.width(12.dp))
                        Column(Modifier.weight(1f)) {
                            Text(p.name + if (p.best) " ★" else "", fontWeight = FontWeight.SemiBold)
                            Muted(if (p.online) "Online" else "Offline")
                        }
                        TextButton(onClick = {
                            scope.launch {
                                runCatching { store.api.polyOpenDm(p.uuid) }
                                    .onSuccess { nav.go("polyplus-chat/${it.id}?title=${enc(p.name)}") }
                                    .onFailure { store.toast(it.message ?: "Couldn't open the chat") }
                            }
                        }) { Text("Message") }
                    }
                    if (f != null && f.outgoing.isNotEmpty()) {
                        SectionTitle("Sent — ${f.outgoing.size}")
                        for (r in f.outgoing) PersonRow(r.asPerson(), "Waiting for them to accept")
                    }
                }
            }
        }
    }
    if (unlinking) Confirm("Unlink Poly+?", "Jace Social forgets your Poly+ sign-in. Your Poly+ friends and chats stay on Poly+.", yes = "Unlink", danger = true,
        onDismiss = { unlinking = false }) {
        scope.launch { if (store.act { it.polyUnlink() }) { state = PolyState(linked = false, available = true); chats = null; friends = null } }
    }
}

/** One Poly+ conversation: its messages (checked every few seconds) and a reply box. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PolyChatScreen(id: Int, title: String) {
    val store = LocalStore.current
    val nav = LocalNav.current
    val scope = rememberCoroutineScope()
    var messages by remember { mutableStateOf<List<PolyMessage>?>(null) }
    var mine by remember { mutableStateOf("") }
    var text by remember { mutableStateOf("") }
    var sending by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var lastRead by remember { mutableStateOf(0L) }
    val list = rememberLazyListState()

    suspend fun load() {
        runCatching { store.api.polyMessages(id) }.onSuccess { r ->
            mine = r.me
            val merged = (messages.orEmpty().associateBy { it.id } + r.messages.associateBy { it.id }).values.sortedBy { it.id }
            messages = merged
            error = null
            val last = r.messages.lastOrNull()
            if (last != null && last.id > lastRead) { lastRead = last.id; runCatching { store.api.polyRead(id, last.id) } }
        }.onFailure { error = it.message }
    }
    LaunchedEffect(id) { while (true) { load(); delay(6_000) } }
    val count = messages?.size ?: 0
    LaunchedEffect(count) { if (count > 0) list.animateScrollToItem(count - 1) }

    fun send() {
        val t = text.trim()
        if (t.isEmpty() || sending) return
        sending = true
        scope.launch {
            runCatching { store.api.polySend(id, t) }
                .onSuccess { m -> text = ""; messages = messages.orEmpty().filter { it.id != m.id } + m }
                .onFailure { store.toast(it.message ?: "Couldn't send") }
            sending = false
        }
    }

    Column(Modifier.fillMaxSize().imePadding()) {
        TopAppBar(colors = glassBarColors(), navigationIcon = { IconButton(onClick = { nav.back() }) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back") } },
            title = { Column { Text(title, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis); Muted("Poly+") } })
        error?.let { Text(it, color = JaceColors.red, modifier = Modifier.padding(horizontal = 16.dp)) }
        LazyColumn(Modifier.weight(1f).fillMaxWidth(), state = list, contentPadding = androidx.compose.foundation.layout.PaddingValues(vertical = 8.dp)) {
            val ms = messages
            if (ms == null) item { Muted("Loading…") }
            else if (ms.isEmpty()) item { Text("No messages yet. Say hi!", color = JaceColors.muted, modifier = Modifier.padding(16.dp)) }
            items(ms.orEmpty(), key = { it.id }) { m ->
                val i = ms!!.indexOf(m)
                val prev = ms.getOrNull(i - 1)
                val grouped = prev != null && prev.uuid == m.uuid && minutesBetween(prev.sent_at, m.sent_at) < 5
                Row(Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, top = if (grouped) 1.dp else 10.dp)) {
                    if (grouped) Spacer(Modifier.width(40.dp)) else Avatar(Person(uuid = m.uuid, name = m.name, avatar_url = m.avatar_url), 40)
                    Spacer(Modifier.width(10.dp))
                    Column(Modifier.weight(1f)) {
                        if (!grouped) Row(verticalAlignment = Alignment.Bottom) {
                            Text(m.name, fontWeight = FontWeight.SemiBold, color = if (m.uuid == mine) JaceColors.green else MaterialTheme.colorScheme.onBackground)
                            Text("  " + since(m.sent_at).let { if (it == "just now" || it.isEmpty()) it else "$it ago" }, color = JaceColors.muted, style = MaterialTheme.typography.labelSmall)
                        }
                        Text(m.content + if (m.edited_at != null) " (edited)" else "")
                    }
                }
            }
        }
        Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(text, { if (it.length <= 512) text = it }, Modifier.weight(1f), placeholder = { Text("Message $title on Poly+") }, maxLines = 5)
            Button(onClick = { send() }, enabled = !sending && text.isNotBlank()) { Icon(Icons.AutoMirrored.Filled.Send, "Send") }
        }
    }
}
