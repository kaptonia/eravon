package com.kaptonia.eravon.app

import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.io.File
import org.json.JSONArray
import org.json.JSONObject

private val SECTION_ICON = mapOf("security" to Sym.fingerprint, "network" to Sym.dns, "tokens" to Sym.toll, "notify" to Sym.notifications, "data" to Sym.database, "general" to Sym.translate, "look" to Sym.palette, "about" to Sym.info)

fun settingsWord(id: String): String = when (id) {
    "network" -> w("SetNetwork")
    "tokens" -> w("SetSecTokens")
    "notify" -> w("NavAlerts")
    "data" -> w("SetSecData")
    "general" -> w("SetSecGeneral")
    "look" -> w("SetAppearance")
    "about" -> w("PageAbout")
    else -> w("SetKeys")
}

private fun rows(ui: Ui): JSONObject = ui.settings?.obj("settings") ?: JSONObject()

private fun shownSet(ui: Ui): JSONObject = ui.settings?.obj("shown") ?: JSONObject()

private fun current(ui: Ui): JSONObject? = shownSet(ui).obj("identities")?.arr("rows")?.objects()?.firstOrNull { it.optBoolean("current") }

fun avatarFile(host: Host, id: String): File = File(host.dirs.avatars, id.replace(Regex("[^A-Za-z0-9_-]"), "_"))

@Composable
fun Avatar(host: Host, id: String, size: Int) {
    val f = avatarFile(host, id)
    val bmp = remember(id, f.lastModified(), host.ui.avatarGen) { if (f.isFile) BitmapFactory.decodeFile(f.path) else null }
    Box(Modifier.size(size.dp).clip(CircleShape).background(MaterialTheme.colorScheme.primaryContainer), contentAlignment = Alignment.Center) {
        if (bmp != null) Image(bmp.asImageBitmap(), contentDescription = null, contentScale = ContentScale.Crop, modifier = Modifier.size(size.dp))
        else Icon(Sym.key, contentDescription = null, modifier = Modifier.size((size * 0.47f).dp), tint = MaterialTheme.colorScheme.onPrimaryContainer)
    }
}

@Composable
fun SettingsPage(host: Host, act: MainActivity) {
    val ui = host.ui
    FaceOwns(ui, "settings")
    if (ui.licences) {
        Licences()
        return
    }
    if (ui.proxyPage) {
        ProxyPage(host)
        return
    }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        Trouble(ui.troubleOn("settings"))
        rows(ui).obj("said")?.let { SaidNote(it) }
        when (settingsAt(ui)) {
            "identity" -> IdentityPage(host, act)
            "network" -> NetworkPage(host)
            "tokens" -> TokensPage(host)
            "notify" -> NotifyPage(host, act)
            "data" -> DataPage(host, act)
            "general" -> GeneralPage(host)
            "look" -> LookPage(host)
            "about" -> AboutPage(host)
            else -> SettingsHome(host)
        }
        Gap(32)
    }
    Dialogs(host, act)
}

@Composable
private fun SettingsHome(host: Host) {
    val ui = host.ui
    val me = current(ui)
    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth().clickable { host.section("identity") }.padding(start = 16.dp, end = 24.dp, top = 12.dp, bottom = 12.dp)) {
        Avatar(host, me?.optString("id") ?: "", 56)
        Spacer(Modifier.width(16.dp))
        Column(Modifier.weight(1f)) {
            Text(me?.optString("name") ?: "", fontSize = 16.sp, lineHeight = 24.sp, fontWeight = FontWeight.Medium)
            Text(listOfNotNull(ui.vault?.text("anchor")?.let { short(it) }, me?.optString("sub")).joinToString(" · "), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Chev()
    }
    for (g in shownSet(ui).arr("sections").let { a -> (0 until a.length()).mapNotNull { a.optJSONArray(it) } }) {
        Gap(16)
        for (i in 0 until g.length()) {
            val s = g.optJSONObject(i)
            val id = s.optString("id")
            Item(s.optString("label"), lead = SECTION_ICON[id], onClick = { if (id == "security") ui.security = true else host.section(id) }, trailing = { Chev() })
        }
    }
    Gap(16)
    Item(w("NavLock"), lead = Sym.lock, onClick = { host.family(JSONObject().put("do", "Lock"), "settings") })
}

@Composable
private fun IdentityPage(host: Host, act: MainActivity) {
    val ui = host.ui
    val me = current(ui) ?: run { Loading(); return }
    val ids = shownSet(ui).obj("identities") ?: JSONObject()
    val anchor = ui.vault?.text("anchor")
    Column(Modifier.fillMaxWidth().padding(start = 24.dp, end = 24.dp, top = 8.dp, bottom = 4.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Box(Modifier.clip(CircleShape).clickable { ui.avatarSheet = true }) { Avatar(host, me.optString("id"), 72) }
        Text(me.optString("name"), fontSize = 22.sp, lineHeight = 28.sp, modifier = Modifier.padding(top = 12.dp))
        Text(me.optString("sub"), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 2.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(top = 16.dp, bottom = 8.dp)) {
            if (anchor != null) FilledTonalButton(onClick = { act.copy(anchor) }) { Text(w("IdDoCopy")) }
            OutlinedButton(onClick = { ui.dialog = "rename" }) { Text(w("IdDoRenameGo")) }
        }
    }
    Gap(16)
    anchor?.let { Kv(w("IdAddress"), short(it), mono = true, copy = it, act = act) }
    val gas = ids.arr("gas")
    Kv(w("IdGas"), (0 until gas.length()).joinToString("\n") { gas.optString(it) }.ifEmpty { w("SetNotRead") }, stacked = true)
    Gap(8)
    Kv(w("IdBackupState"), me.optString("backed"), quiet = !me.optBoolean("backedOk"))
    Head(w("IdExportGroup"))
    Item(w("IdWordsTitle"), sub = if (me.optBoolean("words")) "" else w("IdNoWordsHint"), lead = Sym.visibility, enabled = me.optBoolean("words"), onClick = { ui.dialog = "reveal" })
    Item(w("IdDoBackupGo"), lead = Sym.download, onClick = { ui.key.clear(); ui.key.open = true })
    Head(w("IdGroup"))
    Item(w("IdPrimaryTag"), lead = Sym.star, tv = if (me.optBoolean("primary")) w("IdPrimaryThis") else ids.optString("primaryName"))
    if (!me.optBoolean("primary")) Item(w("PrimaryTitle"), lead = Sym.star, onClick = { ui.dialog = "primary" })
    Item(w("IdSwitchTitle"), sub = ids.optString("countWord"), lead = Sym.swapHoriz, enabled = ids.optLong("count") > 1, onClick = { ui.dialog = "switch" })
    Item(w("IdNewTitle"), lead = Sym.personAdd, onClick = { host.family(JSONObject().put("do", "NewIdentity"), "settings"); ui.wiz.wordsOpen = true; ui.dialog = "new" })
    Item(w("IdImportTitle"), lead = Sym.uploadFile, onClick = { ui.wiz.importWords = List(12) { "" }; ui.dialog = "import" })
    Item(w("IdRotate"), lead = Sym.autorenew, enabled = !ui.flying("settings-rotate"), onClick = { ui.letExpire = emptySet(); ui.revoke = emptySet(); ui.keepOn = true; host.step("set-rotate", face = "settings") }, trailing = { if (ui.flying("settings-rotate")) Spin() })
    Gap(16)
    Fold(w("ToastDetail")) { KvList(ids.optJSONArray("details"), mono = true) }
    Gap(16)
    Item(w("IdDoDeleteGo"), lead = Sym.delete, danger = true, onClick = { ui.dialog = if (me.optBoolean("primary")) "primaryDelete" else "delete" })
    if (shownSet(ui).obj("rotate")?.optBoolean("open") == true) RotateSheet(host)
    if (ui.key.open) KeySheet(host)
    if (ui.avatarSheet) AvatarSheet(host, act, me.optString("id"))
}

@Composable
private fun AvatarSheet(host: Host, act: MainActivity, id: String) {
    val ui = host.ui
    val f = avatarFile(host, id)
    BottomSheet({ ui.avatarSheet = false }, w("PhoneAvatar")) {
        Item(w("PhoneScanAlbum"), lead = Sym.photoLibrary, onClick = {
            ui.avatarSheet = false
            act.pickPhoto { uri ->
                if (uri != null) {
                    val ok = runCatching { act.contentResolver.openInputStream(uri)?.use { input -> f.outputStream().use { input.copyTo(it) } } != null }.getOrDefault(false)
                    if (ok) ui.avatarGen++ else ui.say(w("LandIoSay"), bad = true)
                }
            }
        })
        if (f.isFile) Item(w("PhoneAvatarRemove"), lead = Sym.delete, danger = true, onClick = { f.delete(); ui.avatarGen++; ui.avatarSheet = false })
    }
}

@Composable
private fun PinField(pin: String, enabled: Boolean = true, set: (String) -> Unit) = Secret(w("IdPin"), pin, set, max = PIN_LEN, enabled = enabled)

@Composable
private fun Dialogs(host: Host, act: MainActivity) {
    val ui = host.ui
    val me = current(ui) ?: return
    val close = { ui.dialog = "" }
    val busy = ui.flying("vault")
    var pin by remember(ui.dialog) { mutableStateOf("") }
    var text by remember(ui.dialog) { mutableStateOf(if (ui.dialog == "rename") me.optString("name") else "") }
    val ids = shownSet(ui).obj("identities") ?: JSONObject()
    when (ui.dialog) {
        "rename" -> AlertDialog(onDismissRequest = close, modifier = Modifier.touches(), title = { Text(w("IdDoRenameGo")) }, text = { Line(w("IdLabel"), text, { text = it }) },
            confirmButton = { TextButton(onClick = { host.family(JSONObject().put("do", "NameIdentity").put("id", me.optString("id")).put("label", text.trim()), "settings"); close() }, enabled = text.trim().isNotEmpty() && text.trim() != me.optString("name")) { Text(w("ReadNetSave")) } },
            dismissButton = { TextButton(onClick = close) { Text(w("CfBack")) } })
        "reveal" -> {
            val shown = ui.vault?.optBoolean("wordsShown") == true
            LaunchedEffect(shown) { if (shown) ui.wiz.wordsOpen = true }
            val hide = { host.family(JSONObject().put("do", "HideWords"), "settings"); ui.wiz.wordsOpen = false; close() }
            AlertDialog(onDismissRequest = hide, modifier = Modifier.touches(), title = { Text(w("IdWordsTitle")) },
                text = {
                    Column {
                        if (shown && ui.wiz.shown.isNotEmpty()) {
                            Secure()
                            var open by remember { mutableStateOf(false) }
                            Banner(w("IdWordsWarn"), Sym.warning, modifier = Modifier.padding(bottom = 8.dp))
                            CoveredWords(ui.wiz.shown, open, { open = true }, { open = false })
                        } else {
                            PinField(pin, !busy) { pin = it }
                            Busy(busy)
                            Trouble(ui.troubleOn("settings"), inset = false)
                        }
                    }
                },
                confirmButton = { if (!shown) TextButton(onClick = { host.family(JSONObject().put("do", "RevealWords").put("pin", pin), "settings"); pin = "" }, enabled = pin.length == PIN_LEN && !busy) { Text(w("IdWordsTitle")) } else TextButton(onClick = hide) { Text(w("WizFinish")) } },
                dismissButton = { TextButton(onClick = hide) { Text(w("CfBack")) } })
        }
        "primary" -> {
            if (!me.optBoolean("words") && !me.optBoolean("backedFile")) {
                AlertDialog(onDismissRequest = close, modifier = Modifier.touches(), title = { Text(w("PrimaryTitle")) }, text = { Text(w("PrimaryExportFirst")) },
                    confirmButton = { TextButton(onClick = { close(); ui.key.clear(); ui.key.open = true }) { Text(w("IdDoBackupGo")) } },
                    dismissButton = { TextButton(onClick = close) { Text(w("CfBack")) } })
            } else {
                AlertDialog(onDismissRequest = { if (!busy) close() }, modifier = Modifier.touches(), title = { Text(w("PrimaryTitle")) },
                    text = { Column { PinField(pin, !busy) { pin = it }; Busy(busy); Trouble(ui.troubleOn("settings"), inset = false) } },
                    confirmButton = { TextButton(onClick = { host.family(JSONObject().put("do", "SetPrimary").put("id", me.optString("id")).put("pin", pin), "settings") { r -> if (r.optBoolean("ok")) close() } }, enabled = pin.length == PIN_LEN && !busy) { Text(w("PrimaryTitle")) } },
                    dismissButton = { TextButton(onClick = close, enabled = !busy) { Text(w("CfBack")) } })
            }
        }
        "delete" -> AlertDialog(onDismissRequest = { if (!busy) close() }, modifier = Modifier.touches(), title = { Text(w("IdDeleteTitle")) },
            text = {
                Column {
                    SheetKv(w("IdDeleteEffect"), w("IdDeleteGranteeEffect"))
                    SheetKv(w("IdDeleteLedgers"), ids.text("ledgerSay") ?: if (ids.isNull("ledgers")) w("IdDeleteLedgerNone") else ids.optString("ledgers"))
                    Gap(8)
                    PinField(pin, !busy) { pin = it }
                    Busy(busy)
                    Trouble(ui.troubleOn("settings"), inset = false)
                }
            },
            confirmButton = { TextButton(onClick = { host.family(JSONObject().put("do", "DeleteIdentity").put("id", me.optString("id")).put("pin", pin), "settings") { r -> if (r.optBoolean("ok")) close() } }, enabled = pin.length == PIN_LEN && !busy) { Text(w("IdDoDeleteGo"), color = MaterialTheme.colorScheme.error) } },
            dismissButton = { TextButton(onClick = close, enabled = !busy) { Text(w("CfBack")) } })
        "primaryDelete" -> AlertDialog(onDismissRequest = close, modifier = Modifier.touches(), title = { Text(w("PrimaryNoDeleteTitle")) },
            confirmButton = { TextButton(onClick = { ui.dialog = "switch" }, enabled = ids.optLong("count") > 1) { Text(w("IdSwitchTitle")) } },
            dismissButton = { TextButton(onClick = close) { Text(w("CfBack")) } })
        "switch" -> BottomSheet(close, w("IdSwitchTitle")) {
            for (r in ids.arr("rows").objects()) Item(r.optString("name"), sub = r.optString("sub"), onClick = { host.family(JSONObject().put("do", "SwitchIdentity").put("id", r.optString("id")), "settings"); close() }, trailing = { RadioButton(selected = r.optBoolean("current"), onClick = null) })
        }
        "new" -> {
            val fresh = ui.vault?.obj("fresh")
            val picks = fresh?.arr("picks")?.let { a -> (0 until a.length()).map { a.optInt(it) } }.orEmpty()
            var answers by remember { mutableStateOf(List(3) { "" }) }
            val drop = { host.family(JSONObject().put("do", "DropFresh"), "settings"); ui.wiz.wordsOpen = false; close() }
            AlertDialog(onDismissRequest = { if (!busy) drop() }, modifier = Modifier.touches(), title = { Text(w("IdNewTitle")) },
                text = {
                    Secure()
                    var open by remember { mutableStateOf(false) }
                    var peek by remember { mutableStateOf(false) }
                    Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        CoveredWords(ui.wiz.shown, open, { open = true }, { open = false })
                        WordsHead(w("FirstVerify"), peek) { peek = !peek }
                        picks.forEachIndexed { j, at -> WordField(Words.fill("IdWordN", "${at + 1}"), answers[j], { v -> answers = answers.toMutableList().also { it[j] = v.trim() } }, hidden = !peek, enabled = !busy) }
                        Line(w("IdLabel"), text, { text = it }, enabled = !busy)
                        Busy(busy)
                        Trouble(ui.troubleOn("settings"), inset = false)
                    }
                },
                confirmButton = { TextButton(onClick = { host.family(JSONObject().put("do", "ConfirmIdentity").put("answers", JSONArray(answers)).put("label", text.trim()), "settings") { r -> if (r.optBoolean("ok")) { ui.wiz.wordsOpen = false; close() } } }, enabled = picks.isNotEmpty() && answers.all { it.isNotEmpty() } && !busy) { Text(w("IdNewTitle")) } },
                dismissButton = { TextButton(onClick = drop, enabled = !busy) { Text(w("CfBack")) } })
        }
        "import" -> AlertDialog(onDismissRequest = { if (!busy) close() }, modifier = Modifier.touches(), title = { Text(w("IdImportTitle")) },
            text = {
                Secure()
                var peek by remember { mutableStateOf(false) }
                Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    WordsHead(w("IdTabWords"), peek) { peek = !peek }
                    WordsGrid(ui.wiz.importWords, !busy, hidden = !peek) { ui.wiz.importWords = it }
                    Line(w("IdLabel"), text, { text = it }, enabled = !busy)
                    Busy(busy)
                    Trouble(ui.troubleOn("settings"), inset = false)
                }
            },
            confirmButton = { TextButton(onClick = { host.family(JSONObject().put("do", "ImportIdentity").put("words", ui.wiz.importWords.joinToString(" ")).put("label", text.trim()), "settings") { r -> if (r.optBoolean("ok")) close() } }, enabled = ui.wiz.importWords.all { it.isNotBlank() } && !busy) { Text(w("IdImportTitle")) } },
            dismissButton = { TextButton(onClick = close, enabled = !busy) { Text(w("CfBack")) } })
    }
}

@Composable
private fun KeySheet(host: Host) {
    val ui = host.ui
    val k = ui.key
    BottomSheet({ if (!k.waiting) k.clear() }, w("IdDoBackupGo"), lock = k.waiting) {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Secret(w("IdFilePassword"), k.password, { k.password = it }, enabled = !k.waiting)
            Secret(w("BackupPasswordAgain"), k.again, { k.again = it }, enabled = !k.waiting)
            Secret(w("IdPin"), k.pin, { k.pin = it }, max = PIN_LEN, enabled = !k.waiting)
        }
        Trouble(ui.troubleOn("settings"), inset = false)
        SheetKeys(w("IdDoBackupGo"), {
            val dir = host.dirs.fresh(host.dirs.outbox)
            k.waiting = true
            host.family(JSONObject().put("do", "BackupKey").put("pin", k.pin).put("password", k.password).put("again", k.again).put("dir", dir.path), "settings") { r -> if (!r.optBoolean("ok")) k.waiting = false }
        }, enabled = k.password.isNotEmpty() && k.again.isNotEmpty() && k.pin.length == PIN_LEN, busy = k.waiting)
    }
}

@Composable
private fun RotateSheet(host: Host) {
    val ui = host.ui
    val r = shownSet(ui).obj("rotate") ?: return
    val busy = r.optBoolean("busy") || ui.flying("settings-rotate-go")
    BottomSheet({ if (!busy) { host.closeCard(); ui.wiz.wordsOpen = false } }, w("IdRotate"), lock = busy) {
        r.text("refused")?.let { Banner(it, Sym.error, "bad", modifier = Modifier.padding(vertical = 8.dp)) }
        if (r.optBoolean("busy") && !r.has("chains")) Loading()
        val newKey = r.text("new")
        if (newKey == null && r.has("txs")) SheetKv(w("IdRotateTxs"), "${r.optLong("txs")}")
        SheetKvList(r.optJSONArray("chains"))
        for (x in r.arr("refused").let { a -> (0 until a.length()).map { a.optString(it) } }) Banner(x, Sym.warning, modifier = Modifier.padding(top = 12.dp))
        if (newKey == null) {
            if (r.optBoolean("awaiting")) Banner(w("IdRotateUnfinished"), Sym.info, "info", modifier = Modifier.padding(top = 12.dp))
            Item(w("IdRotateKeep"), enabled = !busy, onClick = { ui.keepOn = !ui.keepOn }, trailing = { Switch(checked = ui.keepOn, onCheckedChange = { ui.keepOn = it }, enabled = !busy) })
            val orders = r.arr("orderIds").let { a -> (0 until a.length()).map { a.optString(it) } }
            if (orders.isNotEmpty()) Text(w("IdRotateLetExpire"), fontSize = 14.sp, fontWeight = FontWeight.Medium, color = MaterialTheme.colorScheme.primary, modifier = Modifier.padding(top = 16.dp, bottom = 4.dp))
            for (o in orders) Item(short(o), enabled = !busy, trailing = { Switch(checked = o in ui.letExpire, enabled = !busy, onCheckedChange = { on -> ui.letExpire = if (on) ui.letExpire + o else ui.letExpire - o }) })
            val items = r.arr("productIds").let { a -> (0 until a.length()).map { a.optString(it) } }
            if (items.isNotEmpty()) Text(w("IdRotateRevoke"), fontSize = 14.sp, fontWeight = FontWeight.Medium, color = MaterialTheme.colorScheme.primary, modifier = Modifier.padding(top = 16.dp, bottom = 4.dp))
            for (o in items) Item(o, enabled = !busy, trailing = { Switch(checked = o in ui.revoke, enabled = !busy, onCheckedChange = { on -> ui.revoke = if (on) ui.revoke + o else ui.revoke - o }) })
            Trouble(ui.troubleOn("settings"), inset = false)
            val go = { leave: Boolean ->
                val args = mutableListOf("v" to if (ui.keepOn) "on" else "off", "letExpire" to ui.letExpire.joinToString(","), "revoke" to ui.revoke.joinToString(","))
                if (leave) args += "leave" to "on"
                host.step("set-rotate-go", *args.toTypedArray(), face = "settings")
            }
            SheetKeys(w(if (r.optBoolean("awaiting")) "IdRotateResume" else "IdRotate"), { go(false) }, busy = busy)
            if (r.arr("refused").length() > 0 || ui.troubleOn("settings")?.contains("E_ROTATE_HELD") == true) OutlinedButton(onClick = { go(true) }, enabled = !busy, modifier = Modifier.fillMaxWidth().padding(top = 8.dp).height(56.dp)) { Text(w("IdRotateAnyway"), fontSize = 16.sp) }
        } else {
            SheetKv(w("IdAddress"), short(newKey), mono = true)
            for (x in r.arr("left").let { a -> (0 until a.length()).map { a.optString(it) } }) Banner(x, Sym.warning, modifier = Modifier.padding(top = 12.dp))
            if (r.optBoolean("phrase")) {
                Secure()
                var open by remember { mutableStateOf(false) }
                Text(w("IdRotateWords"), fontSize = 14.sp, fontWeight = FontWeight.Medium, color = MaterialTheme.colorScheme.primary, modifier = Modifier.padding(top = 16.dp, bottom = 4.dp))
                CoveredWords(ui.wiz.shown, open && ui.wiz.shown.isNotEmpty(), { if (ui.wiz.shown.isEmpty()) { ui.wiz.wordsOpen = true; host.shownWords() }; open = true }, { open = false })
            }
            Column(Modifier.fillMaxWidth().padding(top = 20.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = { host.closeCard(); ui.wiz.wordsOpen = false }, modifier = Modifier.fillMaxWidth().height(56.dp)) { Text(w("WizFinish"), fontSize = 16.sp) }
            }
        }
    }
}

@Composable
private fun NetworkPage(host: Host) {
    val ui = host.ui
    val st = rows(ui)
    val sh = shownSet(ui)
    val homes = ui.settings?.arr("homeChains")?.objects().orEmpty()
    val net = sh.arr("net").objects()
    var removing by remember { mutableStateOf<JSONObject?>(null) }
    var kept by remember { mutableStateOf(mapOf<Long, String>()) }
    var restFor by remember { mutableStateOf<JSONObject?>(null) }
    val busy = ui.flying("vault")
    Gap(8)
    Item(w("LeftRefresh"), lead = Sym.refresh, enabled = !ui.reading("settings"), onClick = { host.step("refresh") }, trailing = { if (ui.reading("settings")) Spin() })
    for (c in homes) {
        val id = c.optLong("chainId")
        val live = net.firstOrNull { it.optLong("chainId") == id }
        Head(c.optString("name")) { live?.let { Pill(it.optString("say"), it.optString("shade")) } }
        val nodes = c.arr("nodes").texts()
        for (n in nodes) Item(n, maxLines = 1, trailing = { IconButton(onClick = { host.family(JSONObject().put("do", "SetEndpoints").put("specs", (nodes - n).joinToString(" ") { "$id=$it" }), "settings") }, enabled = !busy) { Icon(Sym.close, contentDescription = w("KitRemove"), tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(20.dp)) } })
        var adding by remember(id) { mutableStateOf("") }
        Box(Modifier.padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 8.dp)) { Line(w("NetRpcTitle"), adding, { adding = it.trim() }, hint = "https://…") }
        AddRow(w("NetRpcAdd"), enabled = adding.isNotEmpty() && !busy) { host.family(JSONObject().put("do", "SetEndpoints").put("specs", (nodes + adding).joinToString(" ") { "$id=$it" }), "settings"); adding = "" }
        kept[id]?.let { Item(it, wrap = true, subTint = null) }
        when (c.opt("removable")) {
            true -> if (kept[id] == null) Item(w("CandsRemoveDots"), danger = true, enabled = !busy, onClick = { removing = c })
            else -> {}
        }
        if (st.optBoolean("restOn")) {
            Head(w("NetRestTitle"))
            for (r in c.arr("rest").objects()) Item(r.optString("base"), maxLines = 1, sub = if (r.optBoolean("keyHere")) "•••• " else "", trailing = { IconButton(onClick = { host.family(JSONObject().put("do", "RemoveRest").put("chain", "$id").put("base", r.optString("base")), "settings") }, enabled = !busy) { Icon(Sym.close, contentDescription = w("KitRemove"), tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(20.dp)) } })
            AddRow(w("ReadNetAdd"), enabled = !busy) { restFor = c }
        }
    }
    Gap(16)
    AddRow(w("ChainAddNetwork"), enabled = !busy) { ui.addChain = 0L }
    Item(w("SetProxy"), sub = when (sh.obj("proxy")?.optString("choice")) { "none" -> w("ProxyOff"); "custom" -> sh.obj("proxy")!!.optString("host"); else -> w("ProxySystem") }, onClick = { ui.proxyPage = true }, trailing = { Chev() })
    Item(w("NetRestMode"), enabled = !busy, onClick = { host.family(JSONObject().put("do", "SetRestMode").put("on", !st.optBoolean("restOn")), "settings") }, trailing = { Switch(checked = st.optBoolean("restOn"), enabled = !busy, onCheckedChange = { on -> host.family(JSONObject().put("do", "SetRestMode").put("on", on), "settings") }) })
    if (sh.optBoolean("pastShown")) Item(w("SetPastCases"), onClick = { host.step("set-past-cases", "v" to if (st.optBoolean("pastCases")) "off" else "on") }, trailing = { Switch(checked = st.optBoolean("pastCases"), onCheckedChange = { on -> host.step("set-past-cases", "v" to if (on) "on" else "off") }) })
    var asks by remember(sh.optLong("logAsks")) { mutableStateOf("${sh.optLong("logAsks")}") }
    Column(Modifier.padding(start = 16.dp, end = 16.dp, top = 16.dp)) {
        Line(w("SetLogAsks"), asks, { asks = it.filter(Char::isDigit) })
        Row(Modifier.fillMaxWidth().padding(vertical = 8.dp), horizontalArrangement = Arrangement.End) {
            TextButton(onClick = { host.family(JSONObject().put("do", "SetLogAsks").put("n", asks.toLongOrNull() ?: 0), "settings") }, enabled = asks.isNotEmpty() && asks != "${sh.optLong("logAsks")}" && !busy) { Text(w("ReadNetSave")) }
        }
    }
    ui.addChain?.let { if (it == 0L) AddChainDialog(host, 0L) }
    removing?.let { c ->
        val id = c.optLong("chainId")
        AlertDialog(onDismissRequest = { if (!busy) removing = null }, modifier = Modifier.touches(), title = { Text(Words.fill("PhoneChainRemoveQ", c.optString("name"))) },
            text = { Trouble(ui.troubleOn("settings:rm"), inset = false) },
            confirmButton = { TextButton(onClick = {
                host.family(JSONObject().put("do", "RemoveChain").put("chain", "$id"), "settings:rm") { r ->
                    removing = null
                    val said = r.optString("said")
                    if (r.optString("applied").isEmpty() && said.isNotEmpty()) kept = kept + (id to said)
                }
            }, enabled = !busy) { Text(w("CandsRemoveDots"), color = MaterialTheme.colorScheme.error) } },
            dismissButton = { TextButton(onClick = { removing = null }, enabled = !busy) { Text(w("CfBack")) } })
    }
    restFor?.let { c ->
        var base by remember { mutableStateOf("") }
        var key by remember { mutableStateOf("") }
        AlertDialog(onDismissRequest = { if (!busy) restFor = null }, modifier = Modifier.touches(), title = { Text(w("NetRestTitle")) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text(c.optString("name"), fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Line(w("NetRestBase"), base, { base = it.trim() }, hint = "https://…")
                    Secret(w("NetRestKey"), key, { key = it })
                    Trouble(ui.troubleOn("settings:rest"), inset = false)
                }
            },
            confirmButton = { TextButton(onClick = { host.family(JSONObject().put("do", "AddRest").put("chain", "${c.optLong("chainId")}").put("base", base).put("key", key), "settings:rest") { r -> if (r.optString("applied").isNotEmpty()) restFor = null } }, enabled = base.isNotEmpty() && !busy) { Text(w("ReadNetAdd")) } },
            dismissButton = { TextButton(onClick = { restFor = null }, enabled = !busy) { Text(w("CfBack")) } })
        FaceOwns(ui, "settings:rest")
    }
}

@Composable
private fun ProxyPage(host: Host) {
    val ui = host.ui
    val p = shownSet(ui).obj("proxy") ?: JSONObject()
    var choice by remember(p.toString()) { mutableStateOf(p.optString("choice", "system")) }
    var kind by remember(p.toString()) { mutableStateOf(p.optString("kind", "HTTP")) }
    var hostName by remember(p.toString()) { mutableStateOf(p.optString("host")) }
    var port by remember(p.toString()) { mutableStateOf(p.optString("port")) }
    var user by remember(p.toString()) { mutableStateOf(p.optString("user")) }
    var pass by remember(p.toString()) { mutableStateOf("") }
    val busy = ui.flying("vault")
    FaceOwns(ui, "settings:proxy")
    Column(Modifier.fillMaxSize()) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
            Gap(8)
            for ((v, k) in listOf("system" to "ProxySystem", "none" to "ProxyOff", "custom" to "ProxyManual")) Item(w(k), onClick = { choice = v }, trailing = { RadioButton(selected = choice == v, onClick = null) })
            if (choice == "custom") {
                Gap(16)
                for (k in listOf("HTTP", "HTTPS", "SOCKS5", "SOCKS4")) Item(k, onClick = { kind = k }, trailing = { RadioButton(selected = kind == k, onClick = null) })
                Pad(top = 8) {
                    Line(w("ProxyCellHost"), hostName, { hostName = it.trim() })
                    Line(w("ProxyCellPort"), port, { port = it.filter(Char::isDigit) })
                    if (kind != "SOCKS4") {
                        Line(w("ProxyCellUser"), user, { user = it })
                        Secret(w("IdPassword"), pass, { pass = it })
                    }
                }
            }
            Trouble(ui.troubleOn("settings:proxy"))
        }
        BotBar {
            MainKey(w("ReadNetSave"), {
                val spelled = when (choice) {
                    "custom" -> {
                        val auth = if (user.isNotEmpty()) user + (if (pass.isNotEmpty()) ":$pass" else "") + "@" else ""
                        "${kind.lowercase()}://$auth$hostName:$port"
                    }
                    else -> choice
                }
                host.family(JSONObject().put("do", "SetProxy").put("choice", spelled), "settings:proxy") { r -> if (r.optBoolean("ok")) ui.proxyPage = false }
            }, enabled = choice != "custom" || (hostName.isNotEmpty() && port.isNotEmpty()), busy = busy)
        }
    }
}

@Composable
private fun TokensPage(host: Host) {
    val ui = host.ui
    val t = rows(ui).obj("tokens") ?: JSONObject()
    val chains = ui.settings?.arr("homeChains")?.objects().orEmpty()
    val all = t.arr("rows").objects()
    var adding by remember { mutableStateOf<Long?>(null) }
    var removing by remember { mutableStateOf<JSONObject?>(null) }
    for (c in chains) {
        val id = c.optLong("chainId")
        Head(c.optString("name"))
        for (r in all.filter { it.optLong("chainId") == id }) Item(r.optString("label"), sub = if (r.optBoolean("builtin")) w("SetTokensBuiltin") else w("SetTokensCustom"), onClick = { host.step("set-token", "c" to "$id", "a" to r.optString("address")) }, trailing = { Chev() })
        AddRow(w("SetTokensAddNav")) { adding = id }
    }
    t.obj("sheet")?.let { s ->
        val row = all.firstOrNull { it.optString("address").equals(s.optString("address"), ignoreCase = true) }
        val chain = row?.optLong("chainId") ?: 0L
        var dec by remember(s.optString("address")) { mutableStateOf("") }
        BottomSheet({ host.step("set-token-close") }, row?.optString("label")?.takeIf { it.isNotEmpty() } ?: short(s.optString("address"))) {
            SheetKv(w("ContractToken"), s.optString("address"), mono = true)
            s.text("read")?.takeIf { it.isNotEmpty() }?.let { SheetKv(w("SetTokensRead"), it) }
            val used = s.optJSONArray("used")
            SheetKv(w("SetTokensUsed"), when {
                used == null -> s.obj("used")?.optString("detail") ?: w("SetNotRead")
                used.length() == 0 -> w("SetTokensUnused")
                else -> used.objects().joinToString("\n") { "${it.optString("identity")} · ${it.optString("product")}" }
            })
            Line(w("SetTokensDecimals"), dec, { dec = it.filter(Char::isDigit) }, modifier = Modifier.padding(top = 12.dp))
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                TextButton(onClick = { host.step("set-token-decimals", "c" to "$chain", "a" to s.optString("address"), "d" to dec, face = "settings") }, enabled = dec.isNotEmpty() && chain != 0L) { Text(w("ReadNetSave")) }
            }
            Trouble(ui.troubleOn("settings"), inset = false)
            Item(w("KitRemove"), lead = Sym.delete, danger = true, enabled = chain != 0L, onClick = { removing = JSONObject().put("c", chain).put("a", s.optString("address")).put("label", row?.optString("label") ?: "") })
        }
    }
    removing?.let { r ->
        AlertDialog(onDismissRequest = { removing = null }, modifier = Modifier.touches(), title = { Text(Words.fill("SetTokensRemoveTitle", r.optString("label"))) },
            text = { SheetKv(w("IdDeleteEffect"), w("SetTokensEffectSays")) },
            confirmButton = { TextButton(onClick = { host.step("set-token-remove", "c" to "${r.optLong("c")}", "a" to r.optString("a"), face = "settings"); removing = null }) { Text(w("KitRemove"), color = MaterialTheme.colorScheme.error) } },
            dismissButton = { TextButton(onClick = { removing = null }) { Text(w("CfBack")) } })
    }
    adding?.let { chain ->
        var addr by remember { mutableStateOf("") }
        var label by remember { mutableStateOf("") }
        var dec by remember { mutableStateOf("") }
        val busy = ui.flying("settings-token-add")
        AlertDialog(onDismissRequest = { if (!busy) adding = null }, modifier = Modifier.touches(), title = { Text(w("SetTokensAddNav")) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Line(w("ContractToken"), addr, { addr = it.trim() }, hint = "0x…", enabled = !busy)
                    Line(w("GoodsName"), label, { label = it }, enabled = !busy)
                    if (t.obj("form")?.optBoolean("manual") == true) Line(w("SetTokensDecimals"), dec, { dec = it.filter(Char::isDigit) }, enabled = !busy)
                    rows(ui).obj("said")?.let { SaidNote(it) }
                }
            },
            confirmButton = { BusyText(w("SetTokensAddNav"), busy, addr.isNotEmpty() && label.isNotBlank()) { host.step("set-token-add", "c" to "$chain", "a" to addr, "label" to label, "d" to dec, face = "settings") } },
            dismissButton = { TextButton(onClick = { adding = null }, enabled = !busy) { Text(w("CfBack")) } })
    }
}

@Composable
fun BusyText(label: String, busy: Boolean, enabled: Boolean, onClick: () -> Unit) {
    TextButton(onClick = onClick, enabled = enabled && !busy) {
        if (busy) { Spin(16); Spacer(Modifier.width(6.dp)) }
        Text(label)
    }
}

@Composable
private fun NotifyPage(host: Host, act: MainActivity) {
    val ui = host.ui
    val st = rows(ui)
    var every by remember(st.optLong("refreshEvery")) { mutableStateOf("${st.optLong("refreshEvery")}") }
    Column(Modifier.padding(start = 16.dp, end = 16.dp, top = 16.dp)) {
        Line(w("SetRefresh"), every, { every = it.filter(Char::isDigit) })
        Row(Modifier.fillMaxWidth().padding(vertical = 8.dp), horizontalArrangement = Arrangement.End) {
            TextButton(onClick = { host.family(JSONObject().put("do", "SetRefreshEvery").put("typed", every), "settings") }, enabled = every.isNotEmpty() && every != "${st.optLong("refreshEvery")}") { Text(w("ReadNetSave")) }
        }
    }
    Item(w("PhoneNotifySystem"), sub = w(if (act.notifyAllowed()) "On" else "Off"), onClick = { act.notifySettings() }, trailing = { Icon(Sym.openInNew, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant) })
}

@Composable
private fun DataPage(host: Host, act: MainActivity) {
    val ui = host.ui
    val st = rows(ui)
    val sh = shownSet(ui)
    LaunchedEffect(Unit) { host.family(JSONObject().put("do", "Measure"), "settings") }
    Gap(8)
    sh.obj("archive")?.let { a -> Kv(w("SetUsage"), a.optString("size")) }
    Kv(w("PhoneDataPlace"), w("PhoneDataPrivate"))
    Kv(w("DataBackupLast"), st.text("lastBackupShown")?.takeIf { it.isNotEmpty() } ?: w("DataBackupNever"))
    Gap(16)
    val exporting = ui.export.waiting || ui.export.storing != null
    Item(w("BackupExportTitle"), lead = Sym.backup, enabled = !exporting, onClick = { ui.dialog = "backup" }, trailing = { if (exporting) Spin() })
    Item(w("BackupPeekTitle"), lead = Sym.visibility, onClick = { act.pick { p -> if (p != null) { ui.picked = p; ui.dialog = "peek" } } })
    Item(w("BackupRestoreTitle"), lead = Sym.download, onClick = { act.pick { p -> if (p != null) { ui.picked = p; ui.dialog = "restore" } } })
    ui.vault?.obj("backupPeek")?.let { p -> Gap(16); Kv(w("IdGroup"), "${p.optLong("identities")}"); Kv(w("CandsTabRecords"), "${p.optLong("records")}") }
    var password by remember(ui.dialog) { mutableStateOf("") }
    var again by remember(ui.dialog) { mutableStateOf("") }
    var pin by remember(ui.dialog) { mutableStateOf("") }
    var sure by remember(ui.dialog) { mutableStateOf(false) }
    val busy = ui.flying("vault") || ui.flying("backup")
    val close = { ui.dialog = "" }
    when (ui.dialog) {
        "backup" -> AlertDialog(onDismissRequest = { if (!busy) close() }, modifier = Modifier.touches(), title = { Text(w("BackupExportTitle")) },
            text = { Column(verticalArrangement = Arrangement.spacedBy(12.dp)) { Secret(w("BackupPassword"), password, { password = it }, enabled = !busy); Secret(w("BackupPasswordAgain"), again, { again = it }, enabled = !busy); Secret(w("IdPin"), pin, { pin = it }, max = PIN_LEN, enabled = !busy); Trouble(ui.troubleOn("settings"), inset = false) } },
            confirmButton = { BusyText(w("BackupExportTitle"), busy, password.isNotEmpty() && again.isNotEmpty() && pin.length == PIN_LEN) {
                val dir = host.dirs.fresh(host.dirs.outbox)
                ui.export.settings = true
                ui.export.waiting = true
                host.family(JSONObject().put("do", "ExportBackup").put("pin", pin).put("password", password).put("again", again).put("dir", dir.path), "settings") { r -> if (r.optBoolean("ok")) close() else { ui.export.waiting = false; ui.export.settings = false } }
            } },
            dismissButton = { TextButton(onClick = close, enabled = !busy) { Text(w("CfBack")) } })
        "peek" -> AlertDialog(onDismissRequest = { if (!busy) close() }, modifier = Modifier.touches(), title = { Text(w("BackupPeekTitle")) },
            text = { Column(verticalArrangement = Arrangement.spacedBy(12.dp)) { Text(ui.picked?.name ?: "", fontSize = 14.sp); Secret(w("BackupPassword"), password, { password = it }, enabled = !busy); Trouble(ui.troubleOn("settings"), inset = false) } },
            confirmButton = { BusyText(w("BackupPeekTitle"), busy, password.isNotEmpty()) { host.family(JSONObject().put("do", "PeekBackup").put("path", ui.picked?.file?.path ?: "").put("password", password), "settings") { r -> if (r.optBoolean("ok")) close() } } },
            dismissButton = { TextButton(onClick = close, enabled = !busy) { Text(w("CfBack")) } })
        "restore" -> if (!sure) AlertDialog(onDismissRequest = close, modifier = Modifier.touches(), title = { Text(w("BackupRestoreTitle")) },
            text = { Column(verticalArrangement = Arrangement.spacedBy(12.dp)) { Text(ui.picked?.name ?: "", fontSize = 14.sp); Banner(w("BackupReplaceNote"), Sym.warning, "bad", modifier = Modifier); Secret(w("BackupPassword"), password, { password = it }); Secret(w("IdPin"), pin, { pin = it }, max = PIN_LEN); Trouble(ui.troubleOn("settings"), inset = false) } },
            confirmButton = { TextButton(onClick = { sure = true }, enabled = password.isNotEmpty() && pin.length == PIN_LEN) { Text(w("BackupRestoreTitle")) } },
            dismissButton = { TextButton(onClick = close) { Text(w("CfBack")) } })
        else AlertDialog(onDismissRequest = { if (!busy) close() }, modifier = Modifier.touches(), icon = { Icon(Sym.download, contentDescription = null) }, title = { Text(w("BackupConfirmTitle")) },
            text = { Column { SheetKv(w("BackupConfirmFile"), ui.picked?.name ?: ""); Text(w("BackupConfirmNote"), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant); Trouble(ui.troubleOn("settings"), inset = false) } },
            confirmButton = { BusyText(w("BackupRestoreTitle"), busy, true) {
                val j = JSONObject().put("do", "RestoreBackup").put("path", ui.picked?.file?.path ?: "").put("password", password).put("how", "settings").put("pin", pin)
                host.family(j, "settings") { r -> if (r.optBoolean("ok")) close() else sure = false }
            } },
            dismissButton = { TextButton(onClick = close, enabled = !busy) { Text(w("CfBack")) } })
    }
}

@Composable
private fun GeneralPage(host: Host) {
    val ui = host.ui
    val st = rows(ui)
    Head(w("Language"))
    for ((v, label) in listOf("zh" to "中文", "en" to "English")) Item(label, onClick = { host.family(JSONObject().put("do", "SetLang").put("lang", v), "settings") }, trailing = { RadioButton(selected = (ui.vault?.optString("lang") ?: "zh") == v, onClick = null) })
    Head(w("SetZoneTitle"))
    for ((v, k) in listOf("system" to "ZoneSystem", "utc" to "ZoneUtc")) Item(w(k), onClick = { host.family(JSONObject().put("do", "SetZone").put("zone", v), "settings") }, trailing = { RadioButton(selected = st.optString("zone") == v, onClick = null) })
    Text(Words.fill("ZoneExample", shownSet(ui).optString("now")), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp))
}

@Composable
private fun LookPage(host: Host) {
    val now = host.ui.vault?.optString("look")?.ifEmpty { "system" } ?: "system"
    Gap(8)
    for ((v, k) in listOf("system" to "ZoneSystem", "light" to "AppearanceLight", "dark" to "AppearanceDark")) Item(w(k), onClick = { host.family(JSONObject().put("do", "SetAppearance").put("appearance", v), "settings") }, trailing = { RadioButton(selected = now == v, onClick = null) })
}

@Composable
private fun AboutPage(host: Host) {
    val ui = host.ui
    val sh = shownSet(ui)
    val v = ui.vault ?: JSONObject()
    Gap(8)
    Kv(w("Version"), sh.optString("version"))
    Kv(w("PhoneLicence"), "MIT")
    Kv(w("SetBaseLock"), sh.optString("base"), mono = true)
    Head(w("SetMissing"))
    Kv(w("IdAddress"), if (v.text("anchor") != null) w("PlPass") else w("SetNoKey"), quiet = v.text("anchor") == null)
    Kv(w("IdPin"), if (v.optString("vault") == "open") w("PlPass") else w("IdPinNone"))
    val st = rows(ui)
    Item(w("BackupExportTitle"), sub = if (st.optLong("lastBackupAt") > 0) w("PlPass") else w("GapBackupNever"), onClick = if (st.optLong("lastBackupAt") > 0) null else ({ host.section("data") }))
    Gap(16)
    Item(w("DoWizardAgain"), onClick = { host.step("set-resetup") })
    Item(w("TaskSelfCheck"), sub = sh.optString("selfCheck"), enabled = !ui.flying("selfcheck"), onClick = { host.family(JSONObject().put("do", "SelfCheck"), "settings") }, trailing = { if (ui.flying("selfcheck")) Spin() })
    Item(w("SetNotices"), onClick = { ui.licences = true }, trailing = { Chev() })
}

@Composable
private fun Licences() {
    val text = remember { uniffi.eravon_mobile.thirdParty() }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        Prose(text, mono = true)
    }
}
