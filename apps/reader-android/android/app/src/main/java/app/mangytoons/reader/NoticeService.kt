package app.mangytoons.reader

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import org.json.JSONException
import org.json.JSONObject
import org.unifiedpush.android.connector.FailedReason
import org.unifiedpush.android.connector.PushService
import org.unifiedpush.android.connector.data.PushEndpoint
import org.unifiedpush.android.connector.data.PushMessage

/** Push messages, also with the app closed. They come encrypted for this device. */
class NoticeService : PushService() {
    // a new address out of time is registered when the app opens again
    override fun onNewEndpoint(endpoint: PushEndpoint, instance: String) =
        MangytoonsPlugin.answer { it.first(endpoint) }

    override fun onRegistrationFailed(reason: FailedReason, instance: String) =
        MangytoonsPlugin.answer { it.second(if (reason == FailedReason.ACTION_REQUIRED) "unsupported" else "failed") }

    override fun onUnregistered(instance: String) = Unit

    override fun onMessage(message: PushMessage, instance: String) {
        if (message.decrypted) show(this, message.content.decodeToString())
    }

    companion object {
        private const val CHANNEL = "notices"

        /** `{ title, body, url }`, as the service worker of the site gets it. */
        fun show(context: Context, payload: String) {
            val notice = try {
                JSONObject(payload)
            } catch (_: JSONException) {
                return
            }
            // only pages of the reader
            val path = notice.optString("url").takeIf { it.startsWith("/") && !it.startsWith("//") } ?: "/notificacoes"
            val open = Intent(context, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                .putExtra(MangytoonsPlugin.EXTRA_PATH, path)
            val manager = context.getSystemService(NotificationManager::class.java)
            manager.createNotificationChannel(
                NotificationChannel(CHANNEL, context.getString(R.string.notices), NotificationManager.IMPORTANCE_DEFAULT)
                    .apply { description = context.getString(R.string.notices_about) },
            )
            manager.notify(
                path,
                0,
                NotificationCompat.Builder(context, CHANNEL)
                    .setSmallIcon(R.drawable.ic_notice)
                    .setColor(context.getColor(R.color.accent))
                    .setContentTitle(notice.optString("title").ifEmpty { context.getString(R.string.app_name) })
                    .setContentText(notice.optString("body"))
                    .setAutoCancel(true)
                    .setContentIntent(
                        PendingIntent.getActivity(
                            context,
                            path.hashCode(),
                            open,
                            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                        ),
                    )
                    .build(),
            )
        }
    }
}
