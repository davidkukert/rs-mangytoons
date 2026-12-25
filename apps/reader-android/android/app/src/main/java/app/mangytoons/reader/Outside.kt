package app.mangytoons.reader

import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.os.Message
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import com.getcapacitor.Bridge
import com.getcapacitor.BridgeWebChromeClient
import com.getcapacitor.BridgeWebViewClient

private fun Uri.isWeb() = scheme == "https" || scheme == "http"

/** Frames (a payment, an ad) stay where they are: only a touch in them may open another app. */
class FrameClient(bridge: Bridge) : BridgeWebViewClient(bridge) {
    override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean = when {
        request.isForMainFrame -> super.shouldOverrideUrlLoading(view, request)
        request.url.isWeb() -> false
        else -> !request.hasGesture() || super.shouldOverrideUrlLoading(view, request)
    }
}

/** What opens another window goes to the browser, and only with a touch: an ad opens nothing by itself. */
class WindowClient(private val bridge: Bridge) : BridgeWebChromeClient(bridge) {
    override fun onCreateWindow(view: WebView, isDialog: Boolean, isUserGesture: Boolean, resultMsg: Message): Boolean {
        if (!isUserGesture) return false
        // Android only tells the address to a new WebView: this one is never shown
        val window = WebView(view.context)
        window.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(v: WebView, request: WebResourceRequest): Boolean {
                open(request.url)
                v.post { v.destroy() }
                return true
            }
        }
        (resultMsg.obj as WebView.WebViewTransport).webView = window
        resultMsg.sendToTarget()
        return true
    }

    private fun open(url: Uri) {
        if (!url.isWeb()) return
        if (url.host == bridge.host) return bridge.webView.loadUrl(url.toString())
        try {
            bridge.activity.startActivity(Intent(Intent.ACTION_VIEW, url))
        } catch (_: ActivityNotFoundException) {
            // no browser in this phone
        }
    }
}
