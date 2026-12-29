// SPDX-License-Identifier: Apache-2.0
package io.github.ericcurtin.paceborne

import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.Color
import android.os.Bundle
import android.os.Process
import android.webkit.WebView
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import dev.dioxus.main.WryActivity
import org.json.JSONArray
import org.json.JSONObject

class MainActivity : WryActivity() {
    // The page keeps its own history and is told about the Back button.
    override val handleBackNavigation = true

    private val permissions = registerForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { result ->
        val granted = JSONArray(result.filterValues { it }.keys)
        val refused = JSONArray(result.filterValues { !it }.keys)
        Native.event(JSONObject().put("permissions", JSONObject().put("granted", granted).put("refused", refused)).toString())
    }

    private val picker = registerForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        Bridge.picked(this, uris)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        App.unpackVoices(this)
        Bridge.activity = this
        Native.attach(filesDir.path, Bridge::class.java)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        super.onCreate(savedInstanceState)
        open(intent)
    }

    override fun onWebViewCreate(webView: WebView) {
        webView.setBackgroundColor(Color.TRANSPARENT)
        webView.isVerticalScrollBarEnabled = false
        webView.overScrollMode = WebView.OVER_SCROLL_NEVER
        // The page draws below the bars. Not every web view tells it how much, so the app does.
        ViewCompat.setOnApplyWindowInsetsListener(webView) { _, insets ->
            val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
            val keys = insets.getInsets(WindowInsetsCompat.Type.ime())
            val scale = resources.displayMetrics.density
            val json = JSONObject()
                .put("top", (bars.top / scale).toDouble())
                .put("bottom", (bars.bottom / scale).toDouble())
                .put("keyboard", ((keys.bottom - bars.bottom).coerceAtLeast(0) / scale).toDouble())
            Native.event(JSONObject().put("insets", json).toString())
            WindowInsetsCompat.CONSUMED
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        open(intent)
    }

    private fun open(intent: Intent?) {
        val screen = intent?.getStringExtra("open") ?: when (intent?.action) {
            "androidx.health.ACTION_SHOW_PERMISSIONS_RATIONALE", Intent.ACTION_VIEW_PERMISSION_USAGE -> "health-privacy"
            else -> return
        }
        Native.event(JSONObject().put("open", screen).toString())
    }

    override fun onResume() {
        super.onResume()
        Native.event("{\"resumed\":true}")
    }

    override fun onPause() {
        super.onPause()
        Native.event("{\"resumed\":false}")
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        val dark = newConfig.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
        Bridge.bars(dark)
    }

    override fun onDestroy() {
        super.onDestroy()
        Bridge.activity = null
        // The web view cannot start twice in one process. The recording has a process of its own.
        if (isFinishing) Process.killProcess(Process.myPid())
    }

    fun ask(names: Array<String>) = permissions.launch(names)

    fun pick(types: Array<String>) = picker.launch(types)

    fun has(name: String) = checkSelfPermission(name) == PackageManager.PERMISSION_GRANTED
}
