package com.kaptonia.eravon.app

import android.graphics.BitmapFactory
import androidx.activity.compose.BackHandler
import androidx.camera.core.Camera
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.ClipOp
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.LuminanceSource
import com.google.zxing.MultiFormatReader
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.RGBLuminanceSource
import com.google.zxing.common.HybridBinarizer
import java.util.concurrent.Executors

fun startScan(host: Host, act: MainActivity) {
    host.ui.scanBad = false
    host.ui.torch = false
    act.askCamera { ok -> host.ui.scan = if (ok) "live" else "denied" }
}

private fun reader(): MultiFormatReader = MultiFormatReader().apply { setHints(mapOf(DecodeHintType.POSSIBLE_FORMATS to listOf(BarcodeFormat.QR_CODE))) }

private fun decode(r: MultiFormatReader, src: LuminanceSource): String? = try {
    r.decodeWithState(BinaryBitmap(HybridBinarizer(src))).text
} catch (e: Exception) {
    null
} finally {
    r.reset()
}

private fun frame(r: MultiFormatReader, img: ImageProxy): String? {
    val plane = img.planes[0]
    val buf = plane.buffer
    val bytes = ByteArray(buf.remaining())
    buf.get(bytes)
    return decode(r, PlanarYUVLuminanceSource(bytes, plane.rowStride, img.height, 0, 0, img.width, img.height, false))
}

private fun found(host: Host, text: String) {
    val ui = host.ui
    if (uniffi.eravon_mobile.isPayLink(text)) {
        ui.scan = ""
        ui.scanBad = false
        ui.torch = false
        host.step("pl-tab", "v" to "pay")
        host.step("pl-open", "link" to text.trim(), face = "paylink")
    } else {
        ui.scanBad = true
    }
}

private fun fromPhoto(host: Host, act: MainActivity) {
    act.pickPhoto { uri ->
        if (uri == null) return@pickPhoto
        val text = runCatching {
            val opts = BitmapFactory.Options().apply { inSampleSize = 1 }
            val bmp = act.contentResolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, opts) } ?: return@runCatching null
            val px = IntArray(bmp.width * bmp.height)
            bmp.getPixels(px, 0, bmp.width, 0, 0, bmp.width, bmp.height)
            decode(reader(), RGBLuminanceSource(bmp.width, bmp.height, px))
        }.getOrNull()
        if (text == null) host.ui.scanBad = true else found(host, text)
    }
}

@Composable
fun ScanPage(host: Host, act: MainActivity) {
    val ui = host.ui
    BackHandler { ui.scan = ""; ui.torch = false }
    Box(Modifier.fillMaxSize().background(Color.Black)) {
        if (ui.scan == "live") {
            Viewfinder(ui.torch) { found(host, it) }
            Canvas(Modifier.fillMaxSize()) {
                val side = 264.dp.toPx()
                val top = Offset((size.width - side) / 2f, 136.dp.toPx())
                val hole = Path().apply { addRoundRect(androidx.compose.ui.geometry.RoundRect(top.x, top.y, top.x + side, top.y + side, CornerRadius(28.dp.toPx()))) }
                clipPath(hole, ClipOp.Difference) { drawRect(Color.Black.copy(alpha = 0.52f)) }
                drawRoundRect(Color.White, top, Size(side, side), CornerRadius(28.dp.toPx()), style = Stroke(4.dp.toPx()))
            }
        }
        Column(Modifier.fillMaxSize().safeDrawingPadding()) {
            Row(Modifier.fillMaxWidth().height(64.dp).padding(horizontal = 4.dp), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                IconButton(onClick = { ui.scan = ""; ui.torch = false }) { Icon(Sym.close, contentDescription = w("ToastClose"), tint = Color.White) }
                if (ui.scan == "live") IconButton(onClick = { ui.torch = !ui.torch }) { Icon(if (ui.torch) Sym.flashlightOn else Sym.flashlightOff, contentDescription = w("PhoneScanTorch"), tint = Color.White) }
            }
            if (ui.scan == "live") {
                Spacer(Modifier.height(72.dp + 264.dp + 28.dp))
                Row(Modifier.fillMaxWidth().padding(horizontal = 32.dp), horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically) {
                    if (ui.scanBad) {
                        Icon(Sym.error, contentDescription = null, tint = Color(0xFFFFB4AB), modifier = Modifier.size(20.dp))
                        Spacer(Modifier.width(8.dp))
                    }
                    Text(w(if (ui.scanBad) "PhoneScanNotLink" else "PhoneScanHint"), color = if (ui.scanBad) Color(0xFFFFB4AB) else Color.White, textAlign = TextAlign.Center)
                }
            } else {
                Column(Modifier.fillMaxWidth().padding(top = 150.dp, start = 40.dp, end = 40.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    Icon(Sym.noPhotography, contentDescription = null, tint = Color.White.copy(alpha = 0.8f), modifier = Modifier.size(56.dp))
                    Spacer(Modifier.height(12.dp))
                    Text(w("PhoneScanNoCamera"), color = Color.White, style = androidx.compose.material3.MaterialTheme.typography.headlineSmall, textAlign = TextAlign.Center)
                    if (ui.scanBad) Text(w("PhoneScanNotLink"), color = Color(0xFFFFB4AB), textAlign = TextAlign.Center, modifier = Modifier.padding(top = 12.dp))
                }
            }
            Spacer(Modifier.weight(1f))
            Column(Modifier.fillMaxWidth().padding(bottom = 56.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp)) {
                if (ui.scan == "denied") Button(onClick = { act.appSettings() }, colors = ButtonDefaults.buttonColors(containerColor = Color.White, contentColor = Color(0xFF111111))) { Text(w("PhoneScanSettings")) }
                FilledTonalButton(onClick = { fromPhoto(host, act) }, colors = ButtonDefaults.filledTonalButtonColors(containerColor = Color.White.copy(alpha = 0.16f), contentColor = Color.White)) {
                    Icon(Sym.photoLibrary, contentDescription = null)
                    Spacer(Modifier.width(8.dp))
                    Text(w("PhoneScanAlbum"))
                }
            }
        }
    }
}

@Composable
private fun Viewfinder(torch: Boolean, onText: (String) -> Unit) {
    val owner = LocalLifecycleOwner.current
    val context = LocalContext.current
    var camera by remember { mutableStateOf<Camera?>(null) }
    val worker = remember { Executors.newSingleThreadExecutor() }
    val r = remember { reader() }
    DisposableEffect(Unit) {
        onDispose {
            runCatching { ProcessCameraProvider.getInstance(context).get().unbindAll() }
            worker.shutdown()
        }
    }
    LaunchedEffect(torch, camera) { camera?.cameraControl?.enableTorch(torch) }
    AndroidView(factory = { c ->
        PreviewView(c).also { view ->
            val future = ProcessCameraProvider.getInstance(c)
            future.addListener({
                val provider = future.get()
                val preview = Preview.Builder().build().also { it.surfaceProvider = view.surfaceProvider }
                val analysis = ImageAnalysis.Builder().setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST).build()
                analysis.setAnalyzer(worker) { img ->
                    val text = runCatching { frame(r, img) }.getOrNull()
                    img.close()
                    if (text != null) view.post { onText(text) }
                }
                provider.unbindAll()
                camera = runCatching { provider.bindToLifecycle(owner, CameraSelector.DEFAULT_BACK_CAMERA, preview, analysis) }.getOrNull()
            }, ContextCompat.getMainExecutor(c))
        }
    }, modifier = Modifier.fillMaxSize())
}
