package com.kaptonia.eravon.app

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONObject

object ShipLayout {
    private val HALF = setOf("postcode", "city", "district", "region")

    fun spans(fields: List<Pair<String, Boolean>>): List<Pair<String, Int>> {
        val out = ArrayList<Pair<String, Int>>()
        var i = 0
        while (i < fields.size) {
            val (f, listed) = fields[i]
            val next = fields.getOrNull(i + 1)
            if (f in HALF && next != null && next.first in HALF && !listed && !next.second) {
                out.add(f to 1)
                out.add(next.first to 1)
                i += 2
            } else {
                out.add(f to 2)
                i += 1
            }
        }
        return out
    }
}

class ShipUi {
    var tab by mutableStateOf(false)
    var form by mutableStateOf<Map<String, String>?>(null)
    var was by mutableStateOf<String?>(null)
    var default by mutableStateOf(false)
    var held by mutableStateOf(false)
    var tried by mutableStateOf(false)
    var taken by mutableStateOf("")
    var page by mutableStateOf("")
    var q by mutableStateOf("")
    var forOrder by mutableStateOf("")
    var deleting by mutableStateOf(false)

    fun open(fields: Map<String, String>, was: String?, default: Boolean, forOrder: String = "") {
        form = fields
        this.was = was
        this.default = default
        held = default
        tried = false
        taken = ""
        page = ""
        q = ""
        this.forOrder = forOrder
        deleting = false
    }

    fun close() {
        form = null
        page = ""
        deleting = false
    }

    fun clear() {
        close()
        tab = false
        forOrder = ""
    }
}

private fun bookOf(ui: Ui): JSONObject? = ui.addrbook?.obj("shown")?.obj("ship")

private fun fieldsOf(r: JSONObject): Map<String, String> = r.obj("fields")?.let { f -> f.keys().asSequence().associateWith { f.optString(it) } } ?: emptyMap()

fun shipBack(host: Host) {
    val s = host.ui.ship
    if (s.page.isNotEmpty()) {
        s.page = ""
        s.q = ""
        return
    }
    val order = s.forOrder
    s.close()
    if (order.isNotEmpty()) host.step("shipto-open", "instance" to order)
}

fun shipTitle(ui: Ui): String = when {
    ui.ship.page == "country" -> w("ShipFieldCountry")
    ui.ship.page == "region" -> shipFields(ui).firstOrNull { it.field == "region" }?.label ?: w("ShipRegion")
    ui.ship.was != null -> w("ShipEdit")
    else -> w("ShipAdd")
}

private fun shipFields(ui: Ui): List<uniffi.eravon_mobile.ShipField> = uniffi.eravon_mobile.shipForm(Words.lang, ui.ship.form?.get("country").orEmpty())

private fun fresh(ui: Ui, near: String, first: Boolean, forOrder: String = "") = ui.ship.open(uniffi.eravon_mobile.shipMoved(emptyMap(), near), null, first, forOrder)

@Composable
fun ShipBarActions(host: Host, page: String) {
    val ui = host.ui
    if (page == "addrbook" && ui.ship.tab) {
        val rows = bookOf(ui)?.takeIf { !it.has("refused") }?.arr("rows")?.objects() ?: return
        IconButton(onClick = { fresh(ui, rows.firstOrNull { it.optBoolean("default") }?.obj("fields")?.optString("country").orEmpty(), rows.isEmpty()) }) { Icon(Sym.add, contentDescription = w("ShipAdd")) }
    }
    if (page == "ship" && ui.ship.was != null && ui.ship.page.isEmpty()) IconButton(onClick = { ui.ship.deleting = true }) { Icon(Sym.delete, contentDescription = w("SetRemove")) }
}

@Composable
fun ShipBook(host: Host) {
    val ui = host.ui
    val b = bookOf(ui)
    if (b == null) {
        Loading()
        return
    }
    if (b.has("refused")) {
        Note(b.optString("said"), Sym.error, bad = true)
        return
    }
    val auto = b.optBoolean("auto")
    val flip = { host.step("shipto-auto", "on" to (!auto).toString(), face = "addrbook") }
    Item(w("ShipAuto"), sub = w("ShipAutoSub"), onClick = flip, trailing = { Switch(checked = auto, onCheckedChange = { flip() }) })
    val rows = b.arr("rows").objects()
    if (rows.isEmpty()) Empty(w("HomeNone")) else for (r in rows) {
        Item(r.optString("label"), sub = r.optString("name") + " · " + r.optString("town"), onClick = { ui.ship.open(fieldsOf(r), r.optString("label"), r.optBoolean("default")) }, trailing = {
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (r.optBoolean("default")) Tag(w("ShipDefault"), "grey")
                Chev()
            }
        })
    }
}

@Composable
fun ShipFormPage(host: Host) {
    val ui = host.ui
    val s = ui.ship
    val form = s.form ?: return
    when (s.page) {
        "country" -> {
            Countries(host, form)
            return
        }
        "region" -> {
            Regions(host, form)
            return
        }
    }
    val c = MaterialTheme.colorScheme
    val fields = shipFields(ui)
    val bad = if (s.tried) uniffi.eravon_mobile.shipTrouble(Words.lang, form) else emptyMap()
    val spans = ShipLayout.spans(fields.map { it.field to it.regions.isNotEmpty() }).toMap()
    val busy = ui.flying("addrbook")
    val set = { k: String, v: String -> Touch.hit(); v.take(uniffi.eravon_mobile.shipTextMax().toInt()).let { t -> s.form = if (k == "phone") uniffi.eravon_mobile.shipPhone(form, t) else form + (k to t) }; if (k == "label") s.taken = "" }
    val move = if (reduced()) null else androidx.compose.animation.core.tween<androidx.compose.ui.unit.IntOffset>(200)
    val fade = if (reduced()) null else androidx.compose.animation.core.tween<Float>(200)
    Column(Modifier.fillMaxSize().imePadding()) {
        LazyVerticalGrid(columns = GridCells.Fixed(2), modifier = Modifier.weight(1f), contentPadding = PaddingValues(horizontal = 16.dp, vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            items(fields, key = { it.field }, span = { GridItemSpan(spans[it.field] ?: 2) }) { f ->
                Box(Modifier.animateItem(fadeInSpec = fade, placementSpec = move, fadeOutSpec = null)) {
                    ShipCell(f, form, if (f.field == "label" && s.taken.isNotEmpty()) s.taken else bad[f.field], set) { s.page = f.field; s.q = "" }
                }
            }
            item(key = "default", span = { GridItemSpan(2) }) {
                Box(Modifier.animateItem(fadeInSpec = null, placementSpec = move, fadeOutSpec = null)) {
                    Item(w("ShipSetDefault"), enabled = !s.held, onClick = { s.default = !s.default }, trailing = { Switch(checked = s.default, enabled = !s.held, onCheckedChange = { s.default = it }) })
                }
            }
        }
        Column(Modifier.fillMaxWidth().background(c.background).navigationBarsPadding().padding(horizontal = 16.dp, vertical = 12.dp)) {
            Row(Modifier.padding(bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon(Sym.lock, contentDescription = null, tint = c.onSurfaceVariant, modifier = Modifier.size(14.dp))
                Text(w("ShipOnlyHere"), fontSize = 12.sp, lineHeight = 16.sp, color = c.onSurfaceVariant, modifier = Modifier.padding(start = 6.dp))
            }
            BusyButton(busy, {
                s.tried = true
                s.taken = ""
                if (uniffi.eravon_mobile.shipTrouble(Words.lang, form).isEmpty()) {
                    val args = uniffi.eravon_mobile.shipArgs(form, s.was, s.default)
                    host.step(if (s.was == null) "shipto-add" else "shipto-edit", *args.map { it.key to it.value }.toTypedArray(), face = "ship") { r ->
                        if (r.optBoolean("ok")) {
                            val order = s.forOrder
                            s.close()
                            if (order.isNotEmpty()) host.step("shipto-open", "instance" to order, "label" to form["label"].orEmpty().trim())
                        } else if (r.optString("said").startsWith("E_SHIPTO_NAMED")) s.taken = w("ErrESHIPTONAMED") else ui.say(r.optString("said"), bad = true)
                    }
                }
            }, modifier = Modifier.fillMaxWidth().height(56.dp)) { Text(w("ReadNetSave"), fontSize = 16.sp) }
        }
    }
    if (s.deleting) Ask(
        onDismissRequest = { s.deleting = false },
        title = { Text(w("ShipDeleteTitle")) },
        text = { Text(w("GoodsDeleteSub")) },
        confirmButton = { TextButton(onClick = { host.step("shipto-remove", "label" to s.was.orEmpty(), face = "ship") { r -> if (r.optBoolean("ok")) s.close() else ui.say(r.optString("said"), bad = true) } }) { Text(w("SetRemove")) } },
        dismissButton = { TextButton(onClick = { s.deleting = false }) { Text(w("CfBack")) } },
    )
}

@Composable
private fun ShipCell(f: uniffi.eravon_mobile.ShipField, form: Map<String, String>, bad: String?, set: (String, String) -> Unit, pick: () -> Unit) {
    val listed = f.field == "country" || f.regions.isNotEmpty()
    val shown = when {
        f.field == "country" -> form["country"].orEmpty().let { if (it.isEmpty()) "" else uniffi.eravon_mobile.shipCountry(Words.lang, it) }
        else -> form[f.field].orEmpty()
    }
    val label = if (f.required) f.label else f.label + " · " + w("DeliverOptional")
    val taps = remember { MutableInteractionSource() }
    if (listed) LaunchedEffect(taps) { taps.interactions.collect { if (it is PressInteraction.Release) pick() } }
    OutlinedTextField(
        value = shown,
        onValueChange = { set(f.field, it) },
        readOnly = listed,
        interactionSource = taps,
        label = { Text(label, maxLines = 1) },
        placeholder = if (listed) ({ Text(w("ShipPick")) }) else if (f.eg.isNotEmpty()) ({ Text(f.eg) }) else null,
        prefix = if (f.field == "phone") ({ Text("+" + form["dial"].orEmpty() + " ") }) else null,
        singleLine = true,
        isError = bad != null,
        supportingText = if (bad != null) ({ Text(bad) }) else null,
        trailingIcon = if (listed) ({ Icon(Sym.expandMore, contentDescription = null) }) else null,
        keyboardOptions = if (f.field == "phone") androidx.compose.foundation.text.KeyboardOptions(keyboardType = androidx.compose.ui.text.input.KeyboardType.Phone) else androidx.compose.foundation.text.KeyboardOptions.Default,
        modifier = Modifier.fillMaxWidth(),
    )
}

@Composable
private fun Countries(host: Host, form: Map<String, String>) {
    val s = host.ui.ship
    val rows = remember(s.q, Words.lang) { uniffi.eravon_mobile.shipCountries(Words.lang, s.q) }
    Column(Modifier.fillMaxSize()) {
        SearchPill(s.q, { s.q = it }, w("ShipSearchCountry"))
        Gap(8)
        if (rows.isEmpty()) Empty(w("OrdersNoHit"))
        LazyColumn(Modifier.fillMaxSize()) {
            items(rows, key = { it.code }) { r ->
                Item(r.name, tv = "+" + r.dial, onClick = { s.form = uniffi.eravon_mobile.shipMoved(form, r.code); s.page = ""; s.q = "" }, trailing = if (r.code == form["country"]) ({ Icon(Sym.check, contentDescription = null, tint = MaterialTheme.colorScheme.primary) }) else null)
            }
        }
    }
}

@Composable
private fun Regions(host: Host, form: Map<String, String>) {
    val s = host.ui.ship
    val rows = shipFields(host.ui).firstOrNull { it.field == "region" }?.regions ?: emptyList()
    LazyColumn(Modifier.fillMaxSize()) {
        items(rows, key = { it }) { r ->
            Item(r, onClick = { s.form = form + ("region" to r); s.page = "" }, trailing = if (r == form["region"]) ({ Icon(Sym.check, contentDescription = null, tint = MaterialTheme.colorScheme.primary) }) else null)
        }
    }
}

@Composable
fun ShipSheet(host: Host, shown: JSONObject?) {
    val ui = host.ui
    val sheet = shown?.obj("shipSheet") ?: return
    if (ui.ship.form != null) return
    val c = MaterialTheme.colorScheme
    val instance = sheet.optString("instance")
    val rows = sheet.arr("rows").objects()
    val close = { host.step("shipto-close") }
    var at by remember(instance, sheet.optInt("pick"), rows.size) { mutableStateOf(sheet.optInt("pick")) }
    val add = { fresh(ui, rows.getOrNull(at)?.optString("country").orEmpty(), rows.isEmpty(), instance) }
    BottomSheet(close, title = w("ShipSend"), sub = sheet.text("replaces")) {
        if (rows.isEmpty()) {
            Empty(w("HomeNone"))
            SheetKeys(w("ShipAdd"), add)
            return@BottomSheet
        }
        rows.forEachIndexed { i, r ->
            Item(r.optString("label"), sub = r.optString("name") + " · " + r.optString("town"), onClick = { at = i }, trailing = { RadioButton(selected = i == at, onClick = null) })
        }
        AddRow(w("ShipAdd")) { add() }
        Text(w("DataContent"), fontSize = 14.sp, lineHeight = 20.sp, color = c.onSurfaceVariant, modifier = Modifier.padding(top = 12.dp, bottom = 6.dp))
        Box(Modifier.fillMaxWidth().height(244.dp).background(c.surfaceContainerHighest, RoundedCornerShape(12.dp))) {
            Selectable(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(14.dp)) { Text(rows.getOrNull(at)?.optString("text").orEmpty(), fontSize = 14.sp, lineHeight = 22.sp) }
        }
        Text(w("MsgAgentTo"), fontSize = 14.sp, lineHeight = 20.sp, color = c.onSurfaceVariant, modifier = Modifier.padding(top = 12.dp))
        SheetKv(w("IdSeatAuthor"), listOf(sheet.optString("seller"), if (sheet.optBoolean("sellerOpen", true)) "" else w("MsgStateNone")).filter { it.isNotEmpty() }.joinToString(" · "))
        SheetKv(w("PlCands"), w("ShipNoRead"))
        SheetKeys(w("MsgSend"), {
            host.step("shipto-send", "instance" to instance, "label" to rows[at].optString("label"), "send" to "true", face = "chat") { r -> if (!r.optBoolean("ok")) ui.say(r.optString("said"), bad = true) }
            close()
        }, enabled = sheet.optBoolean("ready", true))
    }
}

@Composable
fun ShipRow(host: Host, o: JSONObject) {
    val ui = host.ui
    val s = o.obj("ship") ?: return
    val words = s.optString("words")
    val instance = o.obj("basics")?.optString("instance").orEmpty()
    val state = s.optString("state")
    val warn = state == "hold" || (state == "notSent" && s.optBoolean("asked"))
    val go: (() -> Unit)? = when (s.optString("go")) {
        "send" -> ({ host.step("shipto-open", "instance" to instance) })
        "book" -> ({ ui.ship.tab = true; host.go("addrbook") })
        "messages" -> ({ ui.chatFrom = "overview"; host.step("bo-tab", "v" to "messages", face = "chat") })
        else -> null
    }
    val c = MaterialTheme.colorScheme
    val tint = if (warn) LocalTones.current.warn else if (state == "failed") c.error else if (state == "sent") c.onSurface else c.onSurfaceVariant
    Row(Modifier.fillMaxWidth().let { if (go != null) it.clickable(onClick = go) else it }.padding(horizontal = 16.dp, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(w("ShipOne"), fontSize = 14.sp, lineHeight = 20.sp, color = c.onSurfaceVariant)
        Spacer(Modifier.weight(1f))
        if (state == "sending") Spin(14, 2)
        if (warn || state == "failed") Icon(Sym.error, contentDescription = null, tint = tint, modifier = Modifier.size(16.dp))
        Text(words, fontSize = 14.sp, lineHeight = 20.sp, color = tint, modifier = Modifier.padding(start = 6.dp))
        if (go != null) Chev()
    }
}

@Composable
fun ShipCard(act: MainActivity, s: JSONObject, mine: Boolean) {
    val c = MaterialTheme.colorScheme
    val now = s.optBoolean("current")
    val rows = s.arr("rows").objects()
    Column(Modifier.widthIn(max = 280.dp).padding(start = 14.dp, end = 14.dp, top = 10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(32.dp).background(if (now) c.primary.copy(alpha = 0.12f) else c.surfaceContainerHighest, RoundedCornerShape(10.dp)), contentAlignment = Alignment.Center) { Icon(Sym.locationOn, contentDescription = null, tint = if (now) c.primary else c.onSurfaceVariant, modifier = Modifier.size(18.dp)) }
            Text(w("ShipOne"), fontSize = 15.sp, lineHeight = 20.sp, fontWeight = FontWeight.Medium, modifier = Modifier.weight(1f, fill = false).padding(start = 10.dp))
            if (!now) Box(Modifier.padding(start = 8.dp)) { Tag(w("ShipOld"), "grey") }
            if (now && !mine) TextButton(onClick = { act.copy(s.optString("formatted")) }) { Text(w("ShipCopyAll")) }
        }
        if (!now) {
            Text(rows.filter { it.optString("field") in listOf("name", "city", "line1") }.joinToString(" · ") { it.optString("value") }, fontSize = 13.sp, lineHeight = 18.sp, color = c.onSurfaceVariant, modifier = Modifier.padding(top = 4.dp))
            return@Column
        }
        for (r in rows) Row(Modifier.fillMaxWidth().padding(top = 6.dp).let { if (mine) it else it.clickable { act.copy(r.optString("value")) } }) {
            Text(r.optString("label"), fontSize = 14.sp, lineHeight = 20.sp, color = c.onSurfaceVariant, modifier = Modifier.widthIn(min = 72.dp, max = 104.dp))
            Text(r.optString("value"), fontSize = 14.sp, lineHeight = 20.sp, modifier = Modifier.weight(1f).padding(start = 12.dp))
            if (!mine) Icon(Sym.contentCopy, contentDescription = w("OrdersCopy"), tint = c.onSurfaceVariant, modifier = Modifier.size(16.dp))
        }
    }
}
