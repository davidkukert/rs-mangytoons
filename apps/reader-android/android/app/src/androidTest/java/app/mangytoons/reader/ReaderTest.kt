package app.mangytoons.reader

import android.app.Notification
import android.app.NotificationManager
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.webkit.WebView
import androidx.lifecycle.Lifecycle
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** The app opens in a real device, without the API: what depends on Android. */
@RunWith(AndroidJUnit4::class)
class ReaderTest {
    private val tools = InstrumentationRegistry.getInstrumentation()
    private val context = tools.targetContext

    private fun ActivityScenario<MainActivity>.js(code: String): String {
        var result = ""
        val done = CountDownLatch(1)
        onActivity { a ->
            a.bridge.webView.evaluateJavascript(code) {
                result = it
                done.countDown()
            }
        }
        assertTrue("no answer to $code", done.await(20, TimeUnit.SECONDS))
        return result
    }

    private fun ActivityScenario<MainActivity>.waitFor(code: String) {
        val end = System.currentTimeMillis() + 90_000
        while (js(code) != "true") {
            assertTrue("never true: $code\n${js("document.body.innerText.slice(0, 500)")}", System.currentTimeMillis() < end)
            Thread.sleep(500)
        }
    }

    /** Runs a method of the plugin and gives its answer as JSON. */
    private fun ActivityScenario<MainActivity>.native(method: String, options: String = "{}"): String {
        js("window.answer = null; Capacitor.nativePromise('Mangytoons', '$method', $options)" +
            ".then(r => { window.answer = JSON.stringify(r ?? {}) }, e => { window.answer = 'no: ' + e.message }); 0")
        waitFor("window.answer !== null")
        return js("window.answer").replace("\\\"", "\"").trim('"')
    }

    private fun shell(command: String) {
        ParcelFileDescriptor.AutoCloseInputStream(tools.uiAutomation.executeShellCommand(command)).use { it.readBytes() }
    }

    @Test
    fun opensOfflineAndFollowsNotices() {
        shell("pm grant ${context.packageName} android.permission.POST_NOTIFICATIONS")
        val app = ActivityScenario.launch(MainActivity::class.java)
        app.waitFor("!!document.querySelector('header .brand')")
        assertEquals("\"https://localhost\"", app.js("location.origin"))
        // what the reader keeps for offline reading works here
        app.waitFor("!!window.indexedDB && !!crypto.randomUUID && window.isSecureContext")
        assertEquals("{\"allowed\":true}", app.native("pushAllowed"))
        // below the status bar, whoever makes the room for it
        app.waitFor("document.querySelector('header .brand').getBoundingClientRect().top >= 0")

        // a notice, as it comes by push
        NoticeService.show(context, """{"title":"Obra","body":"Capítulo 2 disponível","url":"/termos?a=1"}""")
        NoticeService.show(context, "not json")
        val notices = context.getSystemService(NotificationManager::class.java)
        var shown = notices.activeNotifications
        repeat(20) {
            if (shown.isEmpty()) Thread.sleep(250)
            shown = notices.activeNotifications
        }
        assertEquals(1, shown.size)
        assertEquals("/termos?a=1", shown[0].tag)

        // touching it opens the page
        shown[0].notification.contentIntent.send()
        app.waitFor("location.pathname === '/termos'")
        assertEquals("the notice is only followed once", "{}", app.native("openedAt"))

        // what was seen in the pages leaves the phone
        // Android groups several by itself, with a summary of its own
        val left = {
            notices.activeNotifications.filter { it.notification.flags and Notification.FLAG_GROUP_SUMMARY == 0 }.map { it.tag }.toSet()
        }
        fun leaves(tags: Set<String>) {
            repeat(20) { if (left() != tags) Thread.sleep(250) }
            assertEquals(tags, left())
        }
        for (page in listOf("/ler/a", "/ler/b", "/ler/c")) NoticeService.show(context, """{"title":"Obra","url":"$page"}""")
        leaves(setOf("/ler/a", "/ler/b", "/ler/c"))
        app.native("clearNotices", "{ paths: ['/ler/a', '/ler/none'] }")
        leaves(setOf("/ler/b", "/ler/c"))
        app.native("clearNotices")
        leaves(emptySet())

        // links to the site open here; where the app is downloaded, outside
        fun link(address: String) = Intent(Intent.ACTION_VIEW, Uri.parse(address)).addCategory(Intent.CATEGORY_BROWSABLE)
            .setPackage(context.packageName).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        assertEquals(null, context.packageManager.resolveActivity(link("http://localhost:3000/aplicativo"), 0))
        assertEquals(null, context.packageManager.resolveActivity(link("http://evil.example/obras/x"), 0))
        context.startActivity(link("http://localhost:3000/convite?a=1#abc"))
        app.waitFor("location.pathname + location.search + location.hash === '/convite?a=1#abc'")
        assertEquals("the link is only followed once", "{}", app.native("openedAt"))
        app.onActivity { it.onBackPressedDispatcher.onBackPressed() }
        app.waitFor("location.pathname === '/termos'")

        // back goes to the page before, then out of the app
        app.onActivity { it.onBackPressedDispatcher.onBackPressed() }
        app.waitFor("location.pathname === '/'")
        assertEquals(Lifecycle.State.RESUMED, app.state)
        app.onActivity { it.onBackPressedDispatcher.onBackPressed() }
        val end = System.currentTimeMillis() + 20_000
        // paused comes first (STARTED), then stopped (CREATED)
        while (app.state != Lifecycle.State.CREATED && System.currentTimeMillis() < end) Thread.sleep(250)
        assertEquals("left open behind", Lifecycle.State.CREATED, app.state)
        app.close()
    }

    /** The app was closed: Android delivers the page before the reader is there to hear it. */
    @Test
    fun aLinkOrANoticeStartsTheApp() {
        val main = Intent(context, MainActivity::class.java)
        for (start in listOf(
            Intent(main).setAction(Intent.ACTION_VIEW).setData(Uri.parse("http://localhost:3000/convite?a=1#abc")),
            Intent(main).putExtra(MangytoonsPlugin.EXTRA_PATH, "/convite?a=1#abc"),
        )) {
            ActivityScenario.launch<MainActivity>(start).use { app ->
                app.waitFor("location.pathname + location.search + location.hash === '/convite?a=1#abc'")
                assertEquals("followed once", "{}", app.native("openedAt"))
            }
        }
    }

    /** Without it everything seems to work, and no push message ever arrives. */
    @Test
    fun googleMayDeliverPushMessages() {
        val asked = context.packageManager
            .getPackageInfo(context.packageName, PackageManager.GET_PERMISSIONS).requestedPermissions.orEmpty()
        assertTrue("com.google.android.c2dm.permission.RECEIVE" in asked)
    }

    @Test
    fun nothingIsCopiedOutOfTheDevice() {
        val flags = context.applicationInfo.flags
        assertEquals(0, flags and android.content.pm.ApplicationInfo.FLAG_ALLOW_BACKUP)
        assertTrue(WebView.getCurrentWebViewPackage() != null)
    }
}
