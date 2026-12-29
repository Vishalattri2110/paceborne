// SPDX-License-Identifier: Apache-2.0
package io.github.ericcurtin.paceborne

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context

/** Reads new health records about once an hour, when somebody has allowed it. */
class HealthJob : JobService() {
    override fun onStartJob(params: JobParameters): Boolean {
        Health.read(applicationContext, false) {
            Widgets.refresh(applicationContext)
            jobFinished(params, false)
        }
        return true
    }

    override fun onStopJob(params: JobParameters): Boolean = true

    companion object {
        private const val ID = 7

        fun plan(context: Context, on: Boolean) {
            val scheduler = context.getSystemService(JobScheduler::class.java)
            if (!on) return scheduler.cancel(ID)
            if (scheduler.getPendingJob(ID) != null) return
            val job = JobInfo.Builder(ID, ComponentName(context, HealthJob::class.java))
                .setPeriodic(60 * 60 * 1000L)
                .setRequiresBatteryNotLow(true)
                .setPersisted(true)
                .build()
            scheduler.schedule(job)
        }
    }
}
