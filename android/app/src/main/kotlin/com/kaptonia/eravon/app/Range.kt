package com.kaptonia.eravon.app

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.DateRangePicker
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.InputChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberDateRangePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties

private val calendarFilled: ImageVector by lazy {
    ImageVector.Builder("calendar_today_filled", 24.dp, 24.dp, 960f, 960f)
        .addGroup(translationY = 960f)
        .addPath(addPathNodes("M200-80q-33 0-56.5-23.5T120-160v-560q0-33 23.5-56.5T200-800h40v-40q0-17 11.5-28.5T280-880q17 0 28.5 11.5T320-840v40h320v-40q0-17 11.5-28.5T680-880q17 0 28.5 11.5T720-840v40h40q33 0 56.5 23.5T840-720v560q0 33-23.5 56.5T760-80H200Z"), fill = SolidColor(Color.Black))
        .clearGroup()
        .build()
}

private fun dayOf(ms: Long?): String = ms?.let { java.time.Instant.ofEpochMilli(it).atZone(java.time.ZoneOffset.UTC).toLocalDate().toString() } ?: ""

private fun rangeWords(from: String, to: String): String = runCatching { uniffi.eravon_mobile.dayRange(Words.lang, from, to) }.getOrDefault("$from – $to")

@Composable
fun RangeKey(from: String, to: String, set: (String, String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    val on = from.isNotEmpty() || to.isNotEmpty()
    IconButton(onClick = { open = true }) {
        Icon(if (on) calendarFilled else Sym.calendarToday, contentDescription = w("DateRangeKey"), tint = if (on) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant)
    }
    if (open) RangePicker(from, to, close = { open = false }, save = { f, t -> open = false; set(f, t) })
}

@Composable
fun RangeChip(from: String, to: String, range: String, clear: () -> Unit) {
    if (from.isEmpty() && to.isEmpty()) return
    InputChip(
        selected = true,
        onClick = {},
        label = { Text(range) },
        leadingIcon = { Icon(Sym.calendarToday, contentDescription = null, modifier = Modifier.size(18.dp)) },
        trailingIcon = { Icon(Sym.close, contentDescription = w("DateRangeClear"), modifier = Modifier.size(18.dp).clickable(onClick = clear)) },
        modifier = Modifier.padding(vertical = 4.dp),
    )
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun RangePicker(from: String, to: String, close: () -> Unit, save: (String, String) -> Unit) {
    val ms = { d: String -> runCatching { java.time.LocalDate.parse(d).atStartOfDay(java.time.ZoneOffset.UTC).toInstant().toEpochMilli() }.getOrNull() }
    val st = rememberDateRangePickerState(initialSelectedStartDateMillis = ms(from), initialSelectedEndDateMillis = ms(to))
    Dialog(onDismissRequest = close, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Surface(modifier = Modifier.fillMaxSize().touches()) {
            Column {
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(horizontal = 4.dp, vertical = 4.dp)) {
                    IconButton(onClick = close) { Icon(Sym.close, contentDescription = w("ToastClose")) }
                    Spacer(Modifier.weight(1f))
                    TextButton(onClick = { save(dayOf(st.selectedStartDateMillis), dayOf(st.selectedEndDateMillis)) }, enabled = st.selectedStartDateMillis != null) { Text(w("ReadNetSave")) }
                }
                DateRangePicker(
                    state = st,
                    title = { Text(w("DateRangeTitle"), modifier = Modifier.padding(start = 24.dp, top = 8.dp)) },
                    headline = { Text(rangeWords(dayOf(st.selectedStartDateMillis), dayOf(st.selectedEndDateMillis)), style = MaterialTheme.typography.headlineSmall, modifier = Modifier.padding(start = 24.dp, bottom = 12.dp)) },
                    showModeToggle = false,
                    modifier = Modifier.weight(1f),
                )
            }
        }
    }
}
