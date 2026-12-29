// SPDX-License-Identifier: Apache-2.0
package io.github.ericcurtin.paceborne

import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import java.io.File
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject

/**
 * Shows the reminders that the app has planned. They are kept by the clock on the wall, so a flight
 * or a change of the clock does not move them.
 */
object Remind {
    /** Later than this it says nothing more, for example after the phone was off. */
    private const val LATE_MINUTES = 30L

    private fun file(context: Context) = File(context.filesDir, "reminders.json")

    @Synchronized
    fun set(context: Context, list: JSONArray) {
        val part = File(context.filesDir, "reminders.part")
        part.writeText(list.toString())
        part.renameTo(file(context))
        next(context)
    }

    private fun all(context: Context): List<Pair<LocalDateTime, JSONObject>> = try {
        val list = JSONArray(file(context).takeIf { it.isFile }?.readText() ?: "[]")
        (0 until list.length()).map { list.getJSONObject(it) }.map {
            LocalDate.parse(it.getString("day")).atTime(LocalTime.ofSecondOfDay(it.getLong("minute") * 60)) to it
        }
    } catch (_: JSONException) {
        emptyList()
    }

    /** Asks the system to wake the app for the next one. */
    fun next(context: Context) {
        val alarms = context.getSystemService(AlarmManager::class.java)
        val wake = PendingIntent.getBroadcast(
            context, 0, Intent(context, RemindReceiver::class.java),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val now = LocalDateTime.now()
        val at = all(context).map { it.first }.filter { it > now }.minOrNull() ?: return alarms.cancel(wake)
        val ms = at.atZone(ZoneId.systemDefault()).toInstant().toEpochMilli()
        alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, ms, wake)
    }

    /** Shows what is due and was not shown before. */
    @Synchronized
    fun show(context: Context) {
        val kept = context.getSharedPreferences("remind", Context.MODE_PRIVATE)
        val now = LocalDateTime.now()
        val since = kept.getString("shown", null)?.let { LocalDateTime.parse(it) }
        val manager = context.getSystemService(NotificationManager::class.java)
        for ((at, one) in all(context)) {
            if (at > now || at < now.minusMinutes(LATE_MINUTES) || (since != null && at <= since)) continue
            val open = PendingIntent.getActivity(
                context, one.getString("open").hashCode(),
                Intent(context, MainActivity::class.java).putExtra("open", one.getString("open")),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            // The name of a medicine is nobody else's business, so a locked screen does not show it.
            val outside = Notification.Builder(context, App.REMIND)
                .setSmallIcon(R.drawable.ic_track)
                .setContentTitle("A reminder")
                .build()
            val note = Notification.Builder(context, App.REMIND)
                .setSmallIcon(R.drawable.ic_track)
                .setContentTitle(one.getString("title"))
                .setContentText(one.getString("text"))
                .setStyle(Notification.BigTextStyle().bigText(one.getString("text")))
                .setCategory(Notification.CATEGORY_REMINDER)
                .setVisibility(Notification.VISIBILITY_PRIVATE)
                .setPublicVersion(outside)
                .setContentIntent(open)
                .setAutoCancel(true)
                .build()
            manager.notify(one.getString("text"), 20, note)
        }
        kept.edit().putString("shown", now.toString()).apply()
        next(context)
    }
}

class RemindReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == null) Remind.show(context) else Remind.next(context)
    }
}
