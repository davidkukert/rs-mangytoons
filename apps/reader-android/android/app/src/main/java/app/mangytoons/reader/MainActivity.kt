package app.mangytoons.reader

import android.os.Bundle
import androidx.activity.addCallback
import com.getcapacitor.BridgeActivity

/** The reader of the site, whose files come inside the app. */
class MainActivity : BridgeActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        registerPlugin(MangytoonsPlugin::class.java)
        super.onCreate(savedInstanceState)
        bridge.setWebViewClient(FrameClient(bridge))
        bridge.webView.webChromeClient = WindowClient(bridge)
        bridge.webView.settings.setSupportMultipleWindows(true)
        bridge.webView.settings.javaScriptCanOpenWindowsAutomatically = false
        // back goes through the pages, then leaves the app open behind
        onBackPressedDispatcher.addCallback(this) {
            bridge.webView.evaluateJavascript(GO_BACK) { if (it != "true") moveTaskToBack(true) }
        }
    }

    private companion object {
        // the page knows its history (Vue Router keeps it in the state).
        // WebView.goBack() skips pages opened without a touch, as by a notice.
        const val GO_BACK = "history.state?.back ? (history.back(), true) : false"
    }
}
