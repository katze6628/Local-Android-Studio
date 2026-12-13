package {{PKG}}.util

import java.text.NumberFormat
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale

object Formatters {
    fun date(millis: Long): String = SimpleDateFormat("d MMM yyyy", Locale.getDefault()).format(Date(millis))
    fun dateTime(millis: Long): String = SimpleDateFormat("d MMM yyyy, HH:mm", Locale.getDefault()).format(Date(millis))
    fun shortDay(millis: Long): String = SimpleDateFormat("EEE", Locale.getDefault()).format(Date(millis))
    fun number(value: Double): String = if (value == Math.floor(value) && !value.isInfinite()) value.toLong().toString() else String.format(Locale.getDefault(), "%.2f", value)
    fun money(value: Double): String = NumberFormat.getCurrencyInstance().format(value)

    /** Start of the day (00:00) for the given time. */
    fun startOfDay(millis: Long): Long = Calendar.getInstance().apply {
        timeInMillis = millis
        set(Calendar.HOUR_OF_DAY, 0)
        set(Calendar.MINUTE, 0)
        set(Calendar.SECOND, 0)
        set(Calendar.MILLISECOND, 0)
    }.timeInMillis

    fun isToday(millis: Long): Boolean = startOfDay(millis) == startOfDay(System.currentTimeMillis())

    /** The start of each of the last [days] days, oldest first. */
    fun lastDays(days: Int): List<Long> {
        val today = startOfDay(System.currentTimeMillis())
        return (days - 1 downTo 0).map { today - it * 24L * 60 * 60 * 1000 }
    }
}
