package com.kaptonia.eravon.app

import androidx.compose.foundation.Canvas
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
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
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONObject

fun short(a: String): String = if (a.length > 12) a.take(6) + "…" + a.takeLast(4) else a

private val MARKED = setOf("USDC", "EURC", "USDT", "WETH", "WBTC", "ETH")

private fun path(d: String) = PathParser().parsePathString(d).toPath()

@Composable
fun TokenIcon(sym: String, size: Int) {
    val c = MaterialTheme.colorScheme
    val bg = c.primaryContainer
    val fg = c.onPrimaryContainer
    if (sym !in MARKED) {
        Box(Modifier.size(size.dp).clip(CircleShape).background(bg), contentAlignment = Alignment.Center) {
            Text(sym.take(4), fontSize = 11.sp, fontWeight = FontWeight.SemiBold, color = fg, maxLines = 1)
        }
        return
    }
    Box(Modifier.size(size.dp), contentAlignment = Alignment.Center) {
        Canvas(Modifier.size(size.dp)) {
            val k = this.size.width / 32f
            scale(k, k, pivot = Offset.Zero) {
                drawCircle(bg, 16f, Offset(16f, 16f))
                when (sym) {
                    "USDC", "EURC" -> drawPath(path("M11.6 7.6a9.6 9.6 0 0 0 0 16.8M20.4 7.6a9.6 9.6 0 0 1 0 16.8"), fg, style = Stroke(1.8f, cap = androidx.compose.ui.graphics.StrokeCap.Round))
                    "USDT" -> {
                        drawPath(path("M9 8.2h14v3.4h-5.3V24h-3.4V11.6H9z"), fg)
                        drawOval(fg, Offset(7.6f, 12.7f), Size(16.8f, 5.4f), style = Stroke(1.5f))
                    }
                    "WETH" -> {
                        drawCircle(fg.copy(alpha = 0.55f), 14.2f, Offset(16f, 16f), style = Stroke(1.6f))
                        drawPath(path("M16 6.2l5.9 9.8L16 19.5 10.1 16z"), fg)
                        drawPath(path("M16 20.9l5.9-3.6L16 25.8l-5.9-8.5z"), fg.copy(alpha = 0.8f))
                    }
                    "WBTC" -> {
                        drawCircle(fg, 14.6f, Offset(16f, 16f), style = Stroke(2f))
                        drawCircle(fg.copy(alpha = 0.55f), 11.6f, Offset(16f, 16f), style = Stroke(0.8f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(3f, 2.2f))))
                    }
                    "ETH" -> {
                        drawPath(path("M16 6.2l5.9 9.8L16 19.5 10.1 16z"), fg)
                        drawPath(path("M16 20.9l5.9-3.6L16 25.8l-5.9-8.5z"), fg.copy(alpha = 0.8f))
                    }
                }
            }
        }
        val glyph = when (sym) { "USDC" -> "$"; "EURC" -> "€"; "WBTC" -> "₿"; else -> null }
        if (glyph != null) Text(glyph, fontSize = (size * 0.44f).sp, fontWeight = FontWeight.Bold, color = fg, modifier = Modifier.padding(top = 1.dp))
    }
}

private fun symOf(name: String): String = name.substringBefore(" ").trim()

@Composable
fun WalletPage(host: Host, act: MainActivity) {
    val ui = host.ui
    val s = ui.wallet?.obj("shown")
    FaceOwns(ui, "wallet")
    Pull(ui.reading("wallet") || ui.reading("sync"), { host.step("refresh") }) {
        if (s == null || s.optString("state") != "ok") {
            Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) { Loading() }
            return@Pull
        }
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
            s.text("write")?.let { Gap(8); Note(it, Sym.warning) }
            s.obj("fillSaid")?.let { Gap(8); SaidNote(it) }
            val b = s.obj("balance") ?: JSONObject()
            Column(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 20.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text(b.optString("title"), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        Text(b.optString("sub"), fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    FilledTonalButton(onClick = { ui.receive = true }, modifier = Modifier.height(32.dp), contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 14.dp)) {
                        Icon(Sym.qrCode2, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(w("WlReceive"), fontSize = 13.sp)
                    }
                }
                Box(Modifier.padding(top = 4.dp)) { BigAmount("${b.optString("total")} USD", 36) }
                b.text("unpriced")?.let { Text(it, fontSize = 14.sp, lineHeight = 20.sp, color = LocalTones.current.warn) }
            }
            s.obj("purses")?.let { Section(it) {} }
            val facts = b.arr("facts")
            for (c in s.arr("chains").objects()) {
                val fact = (0 until facts.length()).mapNotNull { facts.optJSONArray(it) }.firstOrNull { it.optString(0) == c.optString("name") }
                Head(c.optString("name")) { fact?.let { Text("${it.optString(1)} USD", fontSize = 12.sp, lineHeight = 16.sp, fontWeight = FontWeight.Medium, color = MaterialTheme.colorScheme.onSurfaceVariant) } }
                c.obj("section")?.let { Section(it) {} }
                val coins = c.arr("coins").objects()
                for (k in coins) {
                    val worth = k.obj("worth") ?: JSONObject()
                    CoinRow(k.optString("name"), worth.optString("text"), worth.optBoolean("unpriced"), k.optString("have"), !k.optBoolean("builtin", true), if (c.optBoolean("sendable")) ({ openSend(host, c.optLong("chainId"), k.optString("token")) }) else null)
                }
                c.obj("native")?.let { n ->
                    if (coins.isNotEmpty()) Gap(8)
                    if (n.has("unread")) Item(c.optString("nativeName"), sub = n.optString("unread"), lead = Sym.warning)
                    else CoinRow(c.optString("nativeName"), "", false, n.optString("have"), false, if (n.optBoolean("sendable")) ({ openSend(host, c.optLong("chainId"), "") }) else null)
                    c.text("unread")?.let { Item(it, lead = Sym.warning) }
                }
            }
            val formers = s.arr("formers").objects()
            if (formers.isNotEmpty()) {
                Head(w("WlFormerHead"))
                for (f in formers) {
                    Item(f.optString("head"), sub = f.optString("held"), lead = Sym.key, wrap = true, trailing = {
                        SmallKey(w("WlFormerMove"), s.optBoolean("formerBusy"), enabled = f.optBoolean("sendable")) { host.step("wl-former-move", "a" to f.optString("address"), "chain" to "${f.optLong("chainId")}", face = "wallet") }
                    })
                }
            }
            s.obj("said")?.takeIf { s.obj("sheet") == null }?.let { Gap(16); SaidNote(it) }
            Head(w("ExRows"))
            val txs = s.optJSONArray("txs")
            if (txs == null) s.obj("txsSection")?.let { Section(it) {} }
            else if (txs.length() == 0) Empty(w("HomeNone"))
            else for (i in 0 until txs.length()) {
                val t = txs.optJSONObject(i)
                Item(t.optString("title"), sub = t.optString("sub"), lead = Sym.northEast, maxLines = 1, onClick = { host.step("wl-tx", "hash" to t.optString("hash")) }, trailing = { Text(t.optString("amount"), fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurface) })
            }
            Gap(32)
        }
    }
    s?.obj("openTx")?.let { TxSheet(host, act, it) }
    s?.obj("sheet")?.let { SendSheet(host, act, it) }
    if (ui.receive) s?.obj("receive")?.let { ReceiveSheet(host, act, it, s.arr("chains").length()) }
}

@Composable
private fun CoinRow(name: String, worth: String, unpriced: Boolean, have: String, custom: Boolean, onClick: (() -> Unit)?) {
    val c = MaterialTheme.colorScheme
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier.fillMaxWidth().height(if (worth.isNotEmpty()) 72.dp else 64.dp).let { m -> if (onClick != null) m.then(Modifier.clickableRow(onClick)) else m }.padding(start = 16.dp, end = 24.dp),
    ) {
        TokenIcon(symOf(name), 40)
        Spacer(Modifier.width(16.dp))
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(name, fontSize = 16.sp, lineHeight = 24.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
                if (custom) {
                    Spacer(Modifier.width(8.dp))
                    Pill(w("SetTokensCustom"), "grey")
                }
            }
            if (worth.isNotEmpty()) Text(worth, fontSize = 14.sp, lineHeight = 20.sp, color = if (unpriced) LocalTones.current.warn else c.onSurfaceVariant)
        }
        Selectable(Modifier.padding(start = 12.dp)) { Text(have, fontSize = 16.sp, lineHeight = 24.sp, fontFamily = FontFamily.Monospace) }
    }
}

private fun Modifier.clickableRow(f: () -> Unit): Modifier = this.clickable(onClick = f)

private fun openSend(host: Host, chain: Long, token: String) {
    host.ui.send.clear()
    host.step("wl-sheet", "open" to "true", "chain" to "$chain", "token" to token, face = "wallet:send")
    if (token.isEmpty()) host.step("wl-all", "token" to "", "to" to "", "chain" to "$chain", "fill" to "false")
}

@Composable
private fun TxSheet(host: Host, act: MainActivity, t: JSONObject) {
    BottomSheet({ host.step("wl-tx", "open" to "false") }, t.optString("title"), t.optString("at")) {
        val rows = t.arr("rows")
        for (i in 0 until rows.length()) {
            val p = rows.optJSONArray(i) ?: continue
            if (i == rows.length() - 1 && t.optString("shade").isNotEmpty()) {
                Row(Modifier.fillMaxWidth().padding(vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(p.optString(0), fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.weight(1f))
                    Pill(p.optString(1), t.optString("shade"))
                }
            } else SheetKv(p.optString(0), p.optString(1))
        }
        t.text("chain")?.let { SheetKv(w("SetChain"), it) }
        val mono = t.arr("mono")
        for (i in 0 until mono.length()) mono.optJSONArray(i)?.let { SheetKv(it.optString(0), it.optString(1), mono = true) }
        DetailFold(t.arr("detail"))
        Box(Modifier.padding(top = 20.dp)) {
            FilledTonalButton(onClick = { act.copy(t.optString("hash")) }, modifier = Modifier.fillMaxWidth().height(56.dp)) { Text(w("WlCopyHash"), fontSize = 16.sp) }
        }
    }
}

@Composable
private fun ReceiveSheet(host: Host, act: MainActivity, r: JSONObject, chains: Int) {
    BottomSheet({ host.ui.receive = false }, w("WlReceive")) {
        Qr(r.optString("code"), 208)
        Selectable(Modifier.fillMaxWidth().padding(horizontal = 24.dp)) { Text(r.optString("address"), fontSize = 14.sp, lineHeight = 22.sp, fontFamily = FontFamily.Monospace, textAlign = androidx.compose.ui.text.style.TextAlign.Center, modifier = Modifier.fillMaxWidth()) }
        if (chains > 0) Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.Center, modifier = Modifier.fillMaxWidth().padding(top = 10.dp)) {
            Icon(Sym.info, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(16.dp))
            Spacer(Modifier.width(6.dp))
            Text(Words.fill("PhoneSameAddress", "$chains"), fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        SheetKeys(w("IdDoCopy"), {
            act.copy(r.optString("address"))
            host.step("wl-copy", "item" to "address")
        })
    }
}

private fun fieldOf(said: JSONObject?): String {
    if (said == null || !said.optBoolean("bad")) return ""
    val code = said.optString("detail").substringBefore(" ")
    return when {
        code.startsWith("E_P7_AMOUNT") || code.startsWith("E_P7_OVER") || code.startsWith("E_P7_DECIMALS") || code.startsWith("amount-") -> "amount"
        code.startsWith("E_VAULT_ADDRESS") -> "to"
        else -> ""
    }
}

@Composable
private fun SendSheet(host: Host, act: MainActivity, sh: JSONObject) {
    val ui = host.ui
    val f = ui.send
    val chain = "${sh.optLong("chainId")}"
    val token = sh.optString("token")
    val all = sh.obj("all")
    val busy = sh.optBoolean("busy")
    val said = ui.wallet?.obj("shown")?.obj("said")?.takeIf { it.optBoolean("bad") }
    var cleared by remember(said?.optString("detail")) { mutableStateOf("") }
    val field = fieldOf(said).takeIf { it != cleared } ?: ""
    LaunchedEffect(all?.optString("text")) {
        val t = all?.text("text") ?: return@LaunchedEffect
        if (all.optBoolean("fill") && t != f.filled) {
            f.amount = t
            f.filled = t
        }
    }
    FaceOwns(ui, "wallet:send")
    val coin = sh.optString("coin")
    BottomSheet({ if (!busy) host.step("wl-sheet", "open" to "false") }, lock = busy) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            TokenIcon(symOf(coin), 24)
            Spacer(Modifier.width(8.dp))
            Text(sh.optString("title"), fontSize = 24.sp, lineHeight = 32.sp)
        }
        Text(sh.optString("sub"), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 2.dp, bottom = 16.dp))
        OutlinedTextField(
            value = f.amount,
            onValueChange = { Touch.hit(); f.amount = it.trim(); if (field == "amount") cleared = "amount" },
            label = { Text(w("OrdersAmount")) },
            singleLine = true,
            isError = field == "amount",
            supportingText = if (field == "amount") ({ Text(said?.optString("head") ?: "") }) else null,
            textStyle = MaterialTheme.typography.bodyLarge.copy(fontFamily = FontFamily.Monospace),
            suffix = { Text(coin) },
            trailingIcon = {
                TextButton(onClick = { host.step("wl-all", "token" to token, "to" to f.to.trim(), "chain" to chain) }, enabled = !sh.optBoolean("allBusy") && !busy) {
                    if (sh.optBoolean("allBusy")) { Spin(16); Spacer(Modifier.width(4.dp)) }
                    Text(w("WlMax"))
                }
            },
            modifier = Modifier.fillMaxWidth(),
        )
        OutlinedTextField(
            value = f.to,
            onValueChange = { Touch.hit(); f.to = it.trim(); if (field == "to") cleared = "to" },
            label = { Text(w("WlTo")) },
            singleLine = true,
            isError = field == "to",
            supportingText = if (field == "to") ({ Text(said?.optString("head") ?: "") }) else null,
            textStyle = MaterialTheme.typography.bodyLarge.copy(fontFamily = FontFamily.Monospace),
            trailingIcon = { TextButton(onClick = { act.pasted()?.let { f.to = it } }) { Text(w("OrdersPaste")) } },
            modifier = Modifier.fillMaxWidth().padding(top = 12.dp),
        )
        SheetKvList(sh.arr("rows"))
        all?.text("said")?.let { Banner(it, Sym.info, "note", modifier = Modifier.padding(top = 12.dp)) }
        if (said != null && fieldOf(said).isEmpty()) Banner("", Sym.error, "bad", head = said.optString("head"), modifier = Modifier.padding(top = 12.dp))
        Trouble(ui.troubleOn("wallet:send"), inset = false)
        val ready = !busy && !sh.optBoolean("empty") && f.amount.isNotBlank() && f.to.isNotBlank()
        SheetKeys(w("WlSend"), { host.step("wl-send", "token" to token, "amount" to f.amount, "to" to f.to, "chain" to chain, face = "wallet:send") }, enabled = ready, busy = busy)
        if (busy) Busy(true, "DoingSend")
    }
}

@Composable
fun QueuePage(host: Host, act: MainActivity) {
    val ui = host.ui
    val s = ui.queue?.obj("shown")
    FaceOwns(ui, "queue")
    if (s == null || s.optString("state") != "ok") {
        Loading()
        return
    }
    val open = s.obj("open")
    if (open != null) {
        QueueDirect(host, act, open)
        return
    }
    var q by remember { mutableStateOf("") }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        SearchPill(q, { q = it }, s.optString("search"))
        for (b in s.arr("boxes").objects()) { Gap(8); Box2(b) }
        Gap(16)
        val rows = s.arr("rows").objects().filter { q.isBlank() || it.optString("find").lowercase().contains(q.trim().lowercase()) }
        if (rows.isEmpty()) Empty(if (s.optLong("count") == 0L) s.optString("empty") else s.optString("noMatch"))
        else for (r in rows) {
            Item(r.optString("title"), sub = r.optString("sub"), lead = Sym.hourglassTop, maxLines = 1, onClick = {
                if (r.optString("kind") == "direct") host.step("queue-direct-open", "tx" to r.optString("tx")) else host.step("home-order", "i" to r.optString("instance"))
            }, trailing = { Pill(r.optString("tag"), "grey") })
        }
        Gap(32)
    }
}

@Composable
private fun QueueDirect(host: Host, act: MainActivity, d: JSONObject) {
    val ui = host.ui
    FaceOwns(ui, "queue:direct")
    val checking = ui.flying("wallet-direct")
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        PageHead(d.optString("title"), d.optString("chain"))
        Head(w("GoodsBasics"))
        val rows = d.arr("rows")
        for (i in 0 until rows.length()) {
            val p = rows.optJSONArray(i)
            val v = p.optString(1)
            Kv(p.optString(0), if (v.startsWith("0x")) short(v) else v, mono = v.startsWith("0x"), copy = v.takeIf { it.startsWith("0x") }, act = act)
        }
        d.optJSONArray("txs")?.takeIf { it.length() > 1 }?.let { t -> Fold(w("SetEvidence")) { for (i in 0 until t.length()) Kv("", t.optString(i), mono = true) } }
        Gap(16)
        Item(d.optString("waiting"), sub = d.optString("waitingSub"), lead = Sym.hourglassTop, wrap = true, trailing = {
            SmallKey(w("QueueDirectCheck"), checking, enabled = d.optBoolean("checkable")) { host.step("queue-direct-check", "tx" to d.optString("tx"), face = "queue:direct") }
        })
        d.obj("said")?.let { x -> Banner(x.optString("text"), if (x.optString("tone") == "bad") Sym.error else if (x.optString("tone") == "wait") Sym.hourglassTop else Sym.checkCircle, when (x.optString("tone")) { "bad" -> "bad"; "wait" -> "note"; else -> "ok" }) }
        Trouble(ui.troubleOn("queue:direct"))
        Gap(16)
        Item(w("OrdersVoidKey"), lead = Sym.block, enabled = d.optBoolean("checkable") && !checking, onClick = { host.step("queue-direct-give-up", "tx" to d.optString("tx"), face = "queue:direct") })
        Gap(32)
    }
}
