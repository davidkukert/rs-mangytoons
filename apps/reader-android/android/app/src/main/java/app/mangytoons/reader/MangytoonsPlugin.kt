package app.mangytoons.reader

import android.Manifest
import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import androidx.activity.result.ActivityResult
import androidx.core.app.NotificationManagerCompat
import com.getcapacitor.JSObject
import com.getcapacitor.PermissionState
import com.getcapacitor.Plugin
import com.getcapacitor.PluginCall
import com.getcapacitor.PluginMethod
import com.getcapacitor.annotation.ActivityCallback
import com.getcapacitor.annotation.CapacitorPlugin
import com.getcapacitor.annotation.Permission
import com.getcapacitor.annotation.PermissionCallback
import org.unifiedpush.android.connector.UnifiedPush
import org.unifiedpush.android.connector.data.PushEndpoint

private const val NOTICES = "notices"
private const val PUSH_WAIT_MS = 30_000L

/** What the reader needs and a web page inside an app can't do (app/utils/native.ts). */
@CapacitorPlugin(
    name = "Mangytoons",
    permissions = [Permission(alias = NOTICES, strings = [Manifest.permission.POST_NOTIFICATIONS])],
)
class MangytoonsPlugin : Plugin() {
    private val main = Handler(Looper.getMainLooper())

    /**
     * The page to pay a donation opens in a frame of ours; without this, it would go to the browser. It is not an
     * address of `allowNavigation`, so it can't call the app. Other links stay as they are (null).
     */
    override fun shouldOverrideLoad(url: Uri): Boolean? {
        val toPay = url.scheme == "https" && url.host == "checkout.livepix.gg"
        return if (toPay || url.path?.startsWith("/donations/") == true) false else null
    }

    // ----- push ---------------------------------------------------------------

    /** Whether the person lets this app show notices. */
    @PluginMethod
    fun pushAllowed(call: PluginCall) = call.resolve(JSObject().put("allowed", allowed()))

    /** Asks the person if needed. Answers like `PushSubscription.toJSON()`, or rejects with a reason. */
    @PluginMethod
    fun pushOn(call: PluginCall) {
        if (!allowed() && Build.VERSION.SDK_INT >= 33 && getPermissionState(NOTICES) != PermissionState.GRANTED) {
            requestPermissionForAlias(NOTICES, call, "answered")
        } else {
            register(call)
        }
    }

    @PermissionCallback
    private fun answered(call: PluginCall) = register(call)

    @PluginMethod
    fun pushOff(call: PluginCall) {
        UnifiedPush.unregister(context)
        call.resolve()
    }

    private fun allowed() = NotificationManagerCompat.from(context).areNotificationsEnabled()

    private fun register(call: PluginCall) {
        val key = call.getString("key")
        if (!allowed()) return call.reject("denied", "denied")
        if (key == null) return call.reject("failed", "failed")
        waiting?.second?.invoke("failed")
        val mine = Pair<(PushEndpoint) -> Unit, (String) -> Unit>(
            { e ->
                val keys = e.pubKeySet
                if (keys == null) {
                    call.reject("failed", "failed")
                } else {
                    call.resolve(JSObject().put("endpoint", e.url).put("p256dh", keys.pubKey).put("auth", keys.auth))
                }
            },
            { reason -> call.reject(reason, reason) },
        )
        waiting = mine
        main.postDelayed({ if (waiting === mine) answer { it.second("failed") } }, PUSH_WAIT_MS)
        try {
            // always the services of Google: the API knows no other one
            UnifiedPush.saveDistributor(context, context.packageName)
            UnifiedPush.register(context, vapid = key)
        } catch (_: UnifiedPush.VapidNotValidException) {
            answer { it.second("failed") }
        }
    }

    /** Takes away the notices of these pages, or all of them. */
    @PluginMethod
    fun clearNotices(call: PluginCall) {
        val manager = NotificationManagerCompat.from(context)
        val paths = call.getArray("paths")
        if (paths == null) manager.cancelAll() else paths.toList<String>().forEach { manager.cancel(it, 0) }
        call.resolve()
    }

    // ----- opened by a notice or a link -------------------------------------------

    /** The page of the notice or link that opened the app, once. */
    @PluginMethod
    fun openedAt(call: PluginCall) {
        pageAsked = true
        call.resolve(JSObject().put("path", waitingPath ?: takePath(activity.intent)))
        waitingPath = null
    }

    /** Came before the page could hear it: Capacitor delivers the first intent while it starts. */
    @Volatile
    private var waitingPath: String? = null

    @Volatile
    private var pageAsked = false

    override fun handleOnNewIntent(intent: Intent) {
        super.handleOnNewIntent(intent)
        val path = takePath(intent) ?: return
        if (!pageAsked) {
            waitingPath = path
            return
        }
        bridge.triggerWindowJSEvent("mtOpen", JSObject().put("path", path).toString())
    }

    private fun takePath(intent: Intent?): String? {
        // opened again from the recent apps: Android repeats the first intent
        if (intent == null || intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return null
        // each one is followed once
        if (intent.getBooleanExtra(EXTRA_FOLLOWED, false)) return null
        intent.putExtra(EXTRA_FOLLOWED, true)
        val link = intent.data?.takeIf { intent.action == Intent.ACTION_VIEW }?.let {
            // an invitation has its code after the #
            listOfNotNull(it.encodedPath, it.encodedQuery?.let { q -> "?$q" }, it.encodedFragment?.let { f -> "#$f" }).joinToString("")
        }
        return intent.getStringExtra(EXTRA_PATH) ?: link
    }

    // ----- sharing and files ----------------------------------------------------------

    @PluginMethod
    fun share(call: PluginCall) {
        val send = Intent(Intent.ACTION_SEND).setType("text/plain")
            .putExtra(Intent.EXTRA_TEXT, call.getString("url"))
            .putExtra(Intent.EXTRA_SUBJECT, call.getString("title"))
        activity.startActivity(Intent.createChooser(send, null))
        call.resolve()
    }

    @PluginMethod
    fun copy(call: PluginCall) {
        val board = context.getSystemService(ClipboardManager::class.java)
        board.setPrimaryClip(ClipData.newPlainText("Mangytoons", call.getString("text")))
        call.resolve()
    }

    /** The person picks where. Answers `saved: false` when they give up. */
    @PluginMethod
    fun saveFile(call: PluginCall) {
        val pick = Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
            .setType(call.getString("type", "application/octet-stream"))
            .putExtra(Intent.EXTRA_TITLE, call.getString("name"))
        startActivityForResult(call, pick, "picked")
    }

    @ActivityCallback
    private fun picked(call: PluginCall?, result: ActivityResult) {
        call ?: return
        val place = result.data?.data
        if (result.resultCode != Activity.RESULT_OK || place == null) {
            return call.resolve(JSObject().put("saved", false))
        }
        try {
            context.contentResolver.openOutputStream(place, "wt")!!.use {
                it.write(call.getString("text", "")!!.toByteArray())
            }
            call.resolve(JSObject().put("saved", true))
        } catch (e: Exception) {
            call.reject("could not write the file", e)
        }
    }

    companion object {
        const val EXTRA_PATH = "path"
        private const val EXTRA_FOLLOWED = "followed"

        /** Who waits for the address: (done, failed). */
        @Volatile
        private var waiting: Pair<(PushEndpoint) -> Unit, (String) -> Unit>? = null

        internal fun answer(give: (Pair<(PushEndpoint) -> Unit, (String) -> Unit>) -> Unit) {
            val w = waiting ?: return
            waiting = null
            give(w)
        }
    }
}
