package app.mangytoons.reader

import android.os.Bundle
import androidx.activity.addCallback
import com.getcapacitor.BridgeActivity

/** The reader of the site, whose files come inside the app. */
class MainActivity : BridgeActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        registerPlugin(MangytoonsPlugin::class.java)
        super.onCreate(savedInstanceState)
        // back goes through the pages, then leaves the app open behind
        onBackPressedDispatcher.addCallback(this) {
            val view = bridge.webView
            if (view.canGoBack()) view.goBack() else moveTaskToBack(true)
        }
    }
}
