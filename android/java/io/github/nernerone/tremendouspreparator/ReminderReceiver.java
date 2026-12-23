package io.github.nernerone.tremendouspreparator;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/** Allarmi e pulsanti degli avvisi, pulizia di mezzanotte, riavvio del telefono, aggiornamento dell'app. */
public class ReminderReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        if (intent == null) return;
        String a = intent.getAction();
        if (Reminders.ACTION.equals(a)) {
            Reminders.show(context);
            // anche la notifica degli obiettivi si aggiorna (la sera prende «Domani»)
            Reminders.showGoals(context);
        } else if (Reminders.ACTION_HOUR.equals(a)) {
            Reminders.inAnHour(context);
            return;
        } else if (Reminders.ACTION_AGAIN.equals(a)) {
            Reminders.again(context);
            return;
        } else if (Reminders.ACTION_OFF.equals(a) || Reminders.ACTION_ON.equals(a)) {
            Reminders.turn(context, Reminders.ACTION_ON.equals(a));
        } else if (Reminders.ACTION_LATER.equals(a)) {
            Reminders.goalsLater(context);
            return;
        } else if (Reminders.ACTION_CLEAR.equals(a)) {
            Reminders.clearGoals(context);
        } else if (Intent.ACTION_BOOT_COMPLETED.equals(a) || Intent.ACTION_MY_PACKAGE_REPLACED.equals(a)) {
            Reminders.showGoals(context); // riavvio o aggiornamento dell'app
            FocusService.afterBoot(context); // un blocco a tempo non ancora scaduto riparte
            TollService.ensure(context);
        } else {
            return;
        }
        Reminders.schedule(context);
    }
}
