package dev.jacedeb.jacesocial.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.jacedeb.jacesocial.data.ChatTarget
import dev.jacedeb.jacesocial.data.Person
import dev.jacedeb.jacesocial.data.jo
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** Find people (like the website's Find people): search by @handle, display name, Jace or Minecraft name. */
@Composable
fun FindPeopleScreen() {
    val store = LocalStore.current
    val nav = LocalNav.current
    val scope = rememberCoroutineScope()
    var q by remember { mutableStateOf("") }
    var results by remember { mutableStateOf<List<Pair<Person, Boolean>>>(emptyList()) }
    var note by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(q) {
        val term = q.trim().removePrefix("@").removePrefix("#")
        if (term.length < 2) { results = emptyList(); return@LaunchedEffect }
        delay(300)
        results = runCatching {
            val arr = store.api.json.parseToJsonElement(store.api.call("GET", "/users?q=${enc(term)}")).jsonObject["users"]?.jsonArray.orEmpty()
            arr.map { e -> store.api.json.decodeFromJsonElement(Person.serializer(), e) to (e.jsonObject["is_friend"]?.jsonPrimitive?.booleanOrNull == true) }
        }.getOrElse { note = it.message; emptyList() }
    }
    Page("Find people") {
        OutlinedTextField(q, { q = it; note = null }, Modifier.fillMaxWidth(), singleLine = true,
            placeholder = { Text("@handle, name or Minecraft name") })
        Muted("Only people who let anyone find them, your friends, and an exact @handle show up.")
        note?.let { Text(it, color = JaceColors.green) }
        if (q.trim().length >= 2 && results.isEmpty()) Muted("Nobody found yet.")
        for ((p, friend) in results) Box(Modifier.fillMaxWidth().clickable { nav.profile(p.uuid) }) {
            PersonRow(p, when { p.handle != null -> "@${p.handle}"; friend -> "Your friend"; else -> p.name }) {
                if (friend) TextButton(onClick = { nav.chat(ChatTarget.Direct(p.uuid), p.shownName) }) { Text("Message") }
                else TextButton(onClick = {
                    scope.launch {
                        runCatching { store.api.call("POST", "/friends", jo("uuid" to p.uuid).toString()) }
                            .onSuccess { note = "Friend request sent to ${p.shownName}"; store.refreshFriends() }
                            .onFailure { note = it.message }
                    }
                }) { Text("Add") }
            }
        }
    }
}

private val REASONS = listOf("spam" to "Spam", "harassment" to "Bullying or harassment", "hate" to "Hate", "sexual" to "Sexual content",
    "violence" to "Violence or threats", "scam" to "Scam or phishing", "other" to "Something else")

/** Report a message or a person to Jace Social's staff (the website's Report). target: {scope, message_id} or {uuid}. */
@Composable
fun ReportDialog(what: String, target: JsonObject, onDone: () -> Unit) {
    val store = LocalStore.current
    val scope = rememberCoroutineScope()
    var reason by remember { mutableStateOf<String?>(null) }
    var details by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    AlertDialog(onDismissRequest = onDone, title = { Text("Report $what") },
        text = {
            Column {
                Muted("Jace Social's staff will look at it. They won't tell anyone it was you.")
                for ((id, label) in REASONS) Row(Modifier.fillMaxWidth().clickable { reason = id }, verticalAlignment = Alignment.CenterVertically) {
                    RadioButton(selected = reason == id, onClick = { reason = id }); Text(label)
                }
                OutlinedTextField(details, { if (it.length <= 1000) details = it }, Modifier.fillMaxWidth().padding(top = 8.dp),
                    placeholder = { Text("Anything else they should know (optional)") }, maxLines = 4)
            }
        },
        confirmButton = {
            TextButton(enabled = reason != null && !busy, onClick = {
                busy = true
                scope.launch {
                    val body = JsonObject(target + jo("reason" to reason, "details" to details.trim().ifEmpty { null }))
                    if (store.act { it.call("POST", "/reports", body.toString()) }) { store.toast("Thanks - it's reported"); onDone() }
                    busy = false
                }
            }) { Text("Report", color = JaceColors.red) }
        },
        dismissButton = { TextButton(onClick = onDone) { Text("Cancel") } })
}
