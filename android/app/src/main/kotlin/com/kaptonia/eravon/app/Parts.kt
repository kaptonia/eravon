package com.kaptonia.eravon.app

import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.material3.TextButton
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

const val PIN_LEN = 8

object Touch {
    @Volatile
    var hit: () -> Unit = {}
}

fun Modifier.touches(): Modifier = pointerInput(Unit) {
    awaitPointerEventScope {
        while (true) {
            val e = awaitPointerEvent(PointerEventPass.Initial)
            if (e.type == PointerEventType.Press) Touch.hit()
        }
    }
}

@Composable
fun Secret(label: String, value: String, onChange: (String) -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, isError: Boolean = false, max: Int = Int.MAX_VALUE, focus: FocusRequester? = null, supporting: String? = null) {
    var shown by remember { mutableStateOf(false) }
    OutlinedTextField(
        value = value,
        onValueChange = {
            Touch.hit()
            onChange(it.filter { c -> !c.isWhitespace() }.take(max))
        },
        label = { Text(label) },
        singleLine = true,
        enabled = enabled,
        isError = isError,
        visualTransformation = if (shown) VisualTransformation.None else PasswordVisualTransformation(),
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
        trailingIcon = { IconButton(onClick = { shown = !shown }) { Icon(Sym.visibility, contentDescription = null) } },
        supportingText = supporting?.let { s -> { Text(s, color = if (isError) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant) } },
        modifier = (focus?.let { modifier.focusRequester(it) } ?: modifier).fillMaxWidth(),
    )
}

@Composable
fun Line(label: String, value: String, onChange: (String) -> Unit, hint: String? = null, enabled: Boolean = true, modifier: Modifier = Modifier, singleLine: Boolean = true) {
    OutlinedTextField(
        value = value,
        onValueChange = {
            Touch.hit()
            onChange(it)
        },
        label = { Text(label) },
        placeholder = hint?.let { h -> { Text(h) } },
        singleLine = singleLine,
        enabled = enabled,
        modifier = modifier.fillMaxWidth(),
    )
}

@Composable
fun Group(title: String? = null, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.fillMaxWidth()) {
        if (title != null) Head(title)
        content()
    }
}

@Composable
fun Row2(title: String, sub: String? = null, enabled: Boolean = true, onClick: (() -> Unit)? = null, trailing: @Composable (() -> Unit)? = null, leading: @Composable (() -> Unit)? = null) {
    Item(title, sub = sub ?: "", enabled = enabled, onClick = onClick, trailing = trailing, leading = leading)
}

@Composable
fun Choice(title: String, on: Boolean, enabled: Boolean = true, sub: String = "", onClick: () -> Unit) {
    Item(title, sub = sub, enabled = enabled, onClick = onClick, leading = { RadioButton(selected = on, onClick = null, enabled = enabled) })
}

@Composable
fun Title(text: String, sub: String? = null) {
    Column(Modifier.padding(bottom = 16.dp)) {
        Text(text, fontSize = 30.sp, lineHeight = 38.sp, fontWeight = FontWeight.Normal, color = MaterialTheme.colorScheme.onSurface)
        if (!sub.isNullOrEmpty()) {
            Spacer(Modifier.height(8.dp))
            Text(sub, fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
fun Trouble(text: String?, inset: Boolean = true) {
    if (text.isNullOrEmpty()) return
    Banner(text, Sym.error, "bad", modifier = if (inset) Modifier.padding(horizontal = 16.dp, vertical = 8.dp) else Modifier.padding(vertical = 8.dp))
}

@Composable
fun Busy(on: Boolean, word: String = "VaultBusy") {
    if (!on) return
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.Center, modifier = Modifier.fillMaxWidth().padding(vertical = 12.dp)) {
        androidx.compose.material3.CircularProgressIndicator(Modifier.height(18.dp).width(18.dp), strokeWidth = 2.dp)
        Spacer(Modifier.width(8.dp))
        Text(w(word), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

fun wordsTyped(words: List<String>, at: Int, typed: String): Pair<List<String>, Int?> {
    val next = words.toMutableList()
    val parts = typed.split(Regex("\\s+")).filter { it.isNotEmpty() }.map { it.lowercase() }
    val ended = typed.isNotEmpty() && typed.last().isWhitespace()
    if (parts.size > 1) {
        val placed = parts.take(12 - at)
        placed.forEachIndexed { k, p -> next[at + k] = p }
        val last = at + placed.size - 1
        return next to minOf(if (ended) last + 1 else last, 11)
    }
    next[at] = parts.firstOrNull() ?: ""
    return next to (if (ended && next[at].isNotEmpty() && at < 11) at + 1 else null)
}

@Composable
fun WordsGrid(words: List<String>, enabled: Boolean, hidden: Boolean = false, onChange: (List<String>) -> Unit) {
    val marked = remember(words) { uniffi.eravon_mobile.strangers(words) }
    val focus = remember { List(12) { FocusRequester() } }
    val keyboard = androidx.compose.ui.platform.LocalSoftwareKeyboardController.current
    var moveTo by remember { mutableStateOf<Int?>(null) }
    var left by remember { mutableStateOf<Int?>(null) }
    LaunchedEffect(moveTo) {
        moveTo?.let { runCatching { focus[it].requestFocus() } }
        moveTo = null
    }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for (row in 0 until 6) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for (col in 0 until 2) {
                    val i = row * 2 + col
                    OutlinedTextField(
                        value = words[i],
                        onValueChange = { typed ->
                            Touch.hit()
                            val late = left == i && i < 11 && words[i].isNotEmpty() && typed.length > words[i].length && typed.startsWith(words[i]) && !typed.contains(' ')
                            val (next, go) = if (late) wordsTyped(words, i + 1, words[i + 1] + typed.substring(words[i].length)).let { (n, g) -> n.toMutableList().also { it[i] = words[i] } to (g ?: (i + 1)) } else wordsTyped(words, i, typed)
                            onChange(next)
                            left = if (go != null && go != i) i else null
                            if (go != null && go != i) moveTo = go
                        },
                        label = { Text("${i + 1}") },
                        singleLine = true,
                        enabled = enabled,
                        isError = marked.getOrElse(i) { false },
                        visualTransformation = if (hidden) PasswordVisualTransformation() else VisualTransformation.None,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, autoCorrectEnabled = false, imeAction = if (i < 11) androidx.compose.ui.text.input.ImeAction.Next else androidx.compose.ui.text.input.ImeAction.Done),
                        keyboardActions = androidx.compose.foundation.text.KeyboardActions(onNext = { left = i; moveTo = i + 1 }, onDone = { keyboard?.hide() }),
                        modifier = Modifier.weight(1f).focusRequester(focus[i]).onFocusChanged { f -> if (f.isFocused && moveTo == null && left == i) left = null },
                    )
                }
            }
        }
    }
}

@Composable
fun EyeIcon(shown: Boolean, tint: androidx.compose.ui.graphics.Color = MaterialTheme.colorScheme.onSurfaceVariant) {
    Box(Modifier.size(24.dp), contentAlignment = Alignment.Center) {
        Icon(Sym.visibility, contentDescription = null, tint = tint)
        if (shown) androidx.compose.foundation.Canvas(Modifier.size(24.dp)) {
            val k = size.width / 24f
            drawLine(androidx.compose.ui.graphics.Color.Transparent, androidx.compose.ui.geometry.Offset(3.5f * k, 2.5f * k), androidx.compose.ui.geometry.Offset(20.5f * k, 19.5f * k), strokeWidth = 4.5f * k, blendMode = androidx.compose.ui.graphics.BlendMode.Clear)
            drawLine(tint, androidx.compose.ui.geometry.Offset(4f * k, 3f * k), androidx.compose.ui.geometry.Offset(20f * k, 19f * k), strokeWidth = 2f * k, cap = androidx.compose.ui.graphics.StrokeCap.Round)
        }
    }
}

private var secureHeld = 0

@Composable
fun Secure() {
    val ctx = androidx.compose.ui.platform.LocalContext.current
    androidx.compose.runtime.DisposableEffect(Unit) {
        val win = (ctx as? android.app.Activity)?.window
        secureHeld++
        win?.addFlags(android.view.WindowManager.LayoutParams.FLAG_SECURE)
        onDispose {
            secureHeld--
            if (secureHeld <= 0) {
                secureHeld = 0
                win?.clearFlags(android.view.WindowManager.LayoutParams.FLAG_SECURE)
            }
        }
    }
}

@Composable
fun WordField(label: String, value: String, onChange: (String) -> Unit, hidden: Boolean, enabled: Boolean = true) {
    OutlinedTextField(
        value = value,
        onValueChange = { Touch.hit(); onChange(it.filter { c -> !c.isWhitespace() }) },
        label = { Text(label) },
        singleLine = true,
        enabled = enabled,
        visualTransformation = if (hidden) PasswordVisualTransformation() else VisualTransformation.None,
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, autoCorrectEnabled = false),
        modifier = Modifier.fillMaxWidth(),
    )
}

@Composable
fun CoveredWords(words: List<String>, open: Boolean, onShow: () -> Unit, onHide: () -> Unit) {
    if (!open || words.isEmpty()) {
        Column(Modifier.fillMaxWidth().heightIn(min = 120.dp).border(1.dp, MaterialTheme.colorScheme.outlineVariant, RoundedCornerShape(12.dp)).clickable(onClick = onShow).padding(horizontal = 24.dp, vertical = 32.dp), verticalArrangement = Arrangement.Center, horizontalAlignment = Alignment.CenterHorizontally) {
            Text(w("IdShowNewWords"), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
        }
        return
    }
    Text(words.mapIndexed { i, x -> "${i + 1}. $x" }.joinToString("\n"), fontFamily = androidx.compose.ui.text.font.FontFamily.Monospace, fontSize = 14.sp, lineHeight = 22.sp, modifier = Modifier.padding(vertical = 8.dp))
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
        TextButton(onClick = onHide) {
            EyeIcon(true, MaterialTheme.colorScheme.primary)
            Spacer(Modifier.width(8.dp))
            Text(w("IdHideNewWords"))
        }
    }
}
