package io.github.nernerone.tremendouspreparator;

import android.app.AlarmManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.ZoneId;
import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Avvisi di studio e notifica fissa col piano di oggi. L'app (Rust) scrive files/reminder.json con
 * la lista degli avvisi già pronta (crates/prep-core/src/recall.rs) e la rifà ogni volta che si
 * studia: qui si programma l'allarme del prossimo e lo si mostra. Finita la lista, silenzio.
 */
final class Reminders {
    static final String ACTION = "io.github.nernerone.tremendouspreparator.PROMEMORIA";
    static final String ACTION_CLEAR = "io.github.nernerone.tremendouspreparator.MEZZANOTTE";
    static final int NOTIFICATION_ID = 1;
    static final int GOALS_ID = 2;
    // l'importanza di un canale non si cambia più dopo averlo creato: a un comportamento nuovo un
    // nome nuovo (e quelli vecchi si tolgono in dropOldChannels)
    private static final String CHANNEL = "richiamo";
    private static final String CHANNEL_HIGH = "richiamo-evidenza";
    private static final String CHANNEL_DATES = "date-esame";
    private static final String CHANNEL_GOALS = "obiettivi-alta";
    /** «Tra un'ora», «Spegni», «Riaccendi» sugli avvisi: si risolvono qui, senza aprire l'app. */
    static final String ACTION_HOUR = "io.github.nernerone.tremendouspreparator.TRA_UN_ORA";
    static final String ACTION_AGAIN = "io.github.nernerone.tremendouspreparator.DI_NUOVO";
    static final String ACTION_OFF = "io.github.nernerone.tremendouspreparator.SPEGNI";
    static final String ACTION_ON = "io.github.nernerone.tremendouspreparator.RIACCENDI";
    private static final String CALL_PREFS = "richiamo";

    private Reminders() {}

    private static File file(Context c) {
        return new File(c.getFilesDir(), "reminder.json");
    }

    private static JSONObject config(Context c) {
        try {
            return new JSONObject(new String(Files.readAllBytes(file(c).toPath()), StandardCharsets.UTF_8));
        } catch (Exception e) {
            return null; // app mai aperta o file illeggibile: nessun avviso
        }
    }

    private static PendingIntent alarmIntent(Context c, String action, int code) {
        Intent i = new Intent(c, ReminderReceiver.class).setAction(action);
        return PendingIntent.getBroadcast(c, code, i, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    /** Gli avvisi ancora accesi. */
    private static JSONObject[] calls(JSONObject j) {
        java.util.List<JSONObject> out = new java.util.ArrayList<>();
        JSONArray a = j == null ? null : j.optJSONArray("calls");
        for (int i = 0; a != null && i < a.length(); i++) {
            JSONObject x = a.optJSONObject(i);
            if (x != null && !isOff(j, family(x))) out.add(x);
        }
        return out.toArray(new JSONObject[0]);
    }

    /** «data» o «richiamo»: quello che «Spegni» spegne. */
    private static String family(JSONObject call) {
        return "data".equals(call.optString("kind")) ? "data" : "richiamo";
    }

    private static boolean isOff(JSONObject j, String family) {
        JSONArray off = j.optJSONArray("off");
        for (int i = 0; off != null && i < off.length(); i++) {
            if (family.equals(off.optString(i))) return true;
        }
        return false;
    }

    /** Orari in minuti dall'epoca (ora locale), per RecallPolicy. */
    private static long[] minutes(JSONObject[] calls) {
        long[] out = new long[calls.length];
        for (int i = 0; i < out.length; i++) {
            try {
                out[i] = minutes(LocalDate.parse(calls[i].optString("date"))
                    .atTime(calls[i].optInt("hour"), calls[i].optInt("minute")));
            } catch (Exception e) {
                out[i] = Long.MIN_VALUE / 2;
            }
        }
        return out;
    }

    private static long minutes(LocalDateTime t) {
        return t.toLocalDate().toEpochDay() * 1440 + t.getHour() * 60 + t.getMinute();
    }

    private static long at(LocalDateTime t) {
        return t.atZone(ZoneId.systemDefault()).toInstant().toEpochMilli();
    }

    /** Da quest'ora la notifica del piano offre «Domani». */
    private static int evening(JSONObject j) {
        return j == null ? 21 * 60 + 30 : j.optInt("evening_hour", 21) * 60 + j.optInt("evening_minute", 30);
    }

    /** Programma l'allarme del prossimo avviso (e quelli della notifica del piano). */
    static void schedule(Context c) {
        AlarmManager am = c.getSystemService(AlarmManager.class);
        if (am == null) return;
        PendingIntent pi = alarmIntent(c, ACTION, 0);
        PendingIntent clear = alarmIntent(c, ACTION_CLEAR, 3);
        am.cancel(pi);
        am.cancel(clear);
        JSONObject j = config(c);
        LocalDateTime now = LocalDateTime.now();
        long next = RecallPolicy.next(minutes(calls(j)), minutes(now));
        if (openGoals(j) != null) {
            am.set(AlarmManager.RTC, at(now.toLocalDate().plusDays(1).atTime(0, 1)), clear);
            int e = evening(j);
            long t = minutes(now.toLocalDate().atTime(e / 60, e % 60));
            if (t > minutes(now) && (next < 0 || t < next)) next = t;
        }
        if (next < 0) return;
        LocalDateTime when = LocalDate.ofEpochDay(next / 1440).atTime((int) (next % 1440) / 60, (int) (next % 60));
        // inesatto ma consentito anche in Doze, e non richiede il permesso per gli allarmi esatti
        am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at(when), pi);
    }

    /** Obiettivi di oggi ancora aperti, oppure null. */
    private static JSONObject openGoals(JSONObject j) {
        if (j == null || !j.optBoolean("enabled", true)) return null;
        JSONObject g = j.optJSONObject("goals");
        if (g == null || !LocalDate.now().toString().equals(g.optString("date"))) return null;
        JSONArray items = g.optJSONArray("items");
        if (items == null || items.length() == 0) return null;
        for (int i = 0; i < items.length(); i++) {
            JSONObject it = items.optJSONObject(i);
            if (it != null && it.optInt("done") < it.optInt("target")) return g;
        }
        return null;
    }

    private static PendingIntent openApp(Context c) {
        Intent open = c.getPackageManager().getLaunchIntentForPackage(c.getPackageName());
        if (open == null) open = new Intent(c, MainActivity.class);
        open.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED);
        return PendingIntent.getActivity(c, 1, open, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    private static int smallIcon(Context c) {
        int icon = c.getResources().getIdentifier("ic_notify", "drawable", c.getPackageName());
        return icon != 0 ? icon : c.getApplicationInfo().icon;
    }

    /** Toglie i canali vecchi (a bassa importanza), sostituiti da quelli nuovi. */
    static void dropOldChannels(Context c) {
        NotificationManager nm = c.getSystemService(NotificationManager.class);
        if (nm == null) return;
        for (String old : new String[] {"promemoria", "promemoria-alta", "obiettivi", "concentrazione"}) {
            try {
                nm.deleteNotificationChannel(old);
            } catch (Exception e) {
                // non c'era
            }
        }
    }

    private static android.content.SharedPreferences prefs(Context c) {
        return c.getSharedPreferences(CALL_PREFS, Context.MODE_PRIVATE);
    }

    /** L'avviso scattato adesso, una volta sola. */
    static void show(Context c) {
        JSONObject[] calls = calls(config(c));
        LocalDateTime now = LocalDateTime.now();
        long[] at = minutes(calls);
        int k = RecallPolicy.due(at, minutes(now), now.getHour() * 60 + now.getMinute());
        if (k < 0 || prefs(c).getLong("shown", 0) == at[k]) return;
        prefs(c).edit().putLong("shown", at[k]).apply();
        post(c, calls[k]);
    }

    private static Notification.Action action(String label, PendingIntent pi) {
        return new Notification.Action.Builder(null, label, pi).build();
    }

    private static String channel(NotificationManager nm, String kind) {
        String id = kind.equals("data") ? CHANNEL_DATES : kind.equals("evidenza") ? CHANNEL_HIGH : CHANNEL;
        String name = kind.equals("data") ? "Date d'esame" : kind.equals("evidenza") ? "Promemoria in evidenza" : "Promemoria";
        int importance = kind.equals("evidenza") ? NotificationManager.IMPORTANCE_HIGH : NotificationManager.IMPORTANCE_DEFAULT;
        NotificationChannel ch = new NotificationChannel(id, name, importance);
        if (kind.equals("data")) {
            ch.setSound(null, null);
            ch.enableVibration(false);
        }
        nm.createNotificationChannel(ch);
        return id;
    }

    /** «Inizia» (e il tocco) porta alla prima domanda; le date aprono l'app e basta. */
    private static void post(Context c, JSONObject call) {
        NotificationManager nm = c.getSystemService(NotificationManager.class);
        if (nm == null) return;
        String open = call.optString("open");
        String text = call.optString("text");
        PendingIntent start = open.isEmpty() ? openApp(c) : StudyNotify.button(c, open, 12);
        Notification.Builder b = new Notification.Builder(c, channel(nm, call.optString("kind")))
            .setSmallIcon(smallIcon(c))
            .setContentTitle(call.optString("title"))
            .setContentText(text)
            .setStyle(new Notification.BigTextStyle().bigText(text))
            .setContentIntent(start)
            .setAutoCancel(true);
        if (!open.isEmpty()) {
            b.addAction(action("Inizia", start));
            b.addAction(action("Tra un'ora", alarmIntent(c, ACTION_HOUR, 33)));
        }
        b.addAction(action("Spegni", alarmIntent(c, ACTION_OFF, 34)));
        prefs(c).edit().putString("last", call.toString()).apply();
        nm.notify(NOTIFICATION_ID, b.build());
    }

    private static JSONObject last(Context c) {
        try {
            return new JSONObject(prefs(c).getString("last", ""));
        } catch (Exception e) {
            return null;
        }
    }

    private static void dismiss(Context c) {
        NotificationManager nm = c.getSystemService(NotificationManager.class);
        if (nm != null) nm.cancel(NOTIFICATION_ID);
    }

    /** «Tra un'ora»: sparisce, e torna solo se non si cade nel silenzio. */
    static void inAnHour(Context c) {
        dismiss(c);
        LocalDateTime t = LocalDateTime.now().plusHours(1);
        AlarmManager am = c.getSystemService(AlarmManager.class);
        if (am == null || RecallPolicy.quiet(t.getHour() * 60 + t.getMinute())) return;
        am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at(t), alarmIntent(c, ACTION_AGAIN, 35));
    }

    /** L'ora è passata: di nuovo lo stesso avviso, se oggi non si è studiato e non è notte. */
    static void again(Context c) {
        JSONObject call = last(c);
        JSONObject j = config(c);
        LocalDateTime now = LocalDateTime.now();
        if (call == null || j == null || isOff(j, family(call))) return;
        if (now.toLocalDate().toString().equals(j.optString("last_study"))) return;
        if (!RecallPolicy.quiet(now.getHour() * 60 + now.getMinute())) post(c, call);
    }

    /** «Spegni» e «Riaccendi»: si segna in reminder.json, e l'app lo porta nelle Impostazioni. */
    static void turn(Context c, boolean on) {
        JSONObject call = last(c);
        JSONObject j = config(c);
        dismiss(c);
        if (call == null || j == null) return;
        String family = family(call);
        JSONArray off = new JSONArray();
        JSONArray old = j.optJSONArray("off");
        for (int i = 0; old != null && i < old.length(); i++) {
            if (!family.equals(old.optString(i))) off.put(old.optString(i));
        }
        if (!on) off.put(family);
        try {
            j.put("off", off);
            File tmp = new File(c.getFilesDir(), "reminder.json.tmp");
            Files.write(tmp.toPath(), j.toString().getBytes(StandardCharsets.UTF_8));
            if (!tmp.renameTo(file(c))) tmp.delete();
        } catch (Exception e) {
            return;
        }
        NotificationManager nm = c.getSystemService(NotificationManager.class);
        if (on || nm == null) return;
        nm.notify(NOTIFICATION_ID, new Notification.Builder(c, channel(nm, "data"))
            .setSmallIcon(smallIcon(c))
            .setContentTitle(family.equals("data") ? "Date d'esame spente" : "Promemoria spenti")
            .setAutoCancel(true)
            .setTimeoutAfter(60_000)
            .setContentIntent(openApp(c))
            .addAction(action("Riaccendi", alarmIntent(c, ACTION_ON, 36)))
            .build());
    }

    private static final String CHANNEL_GROUP = "gruppo";
    private static final int GROUP_ID = 4310;

    /** Avviso del gruppo di studio («vieni a studiare»), subito; nelle ore di silenzio mai. */
    static void notifyNow(Context c, String title, String text) {
        LocalDateTime now = LocalDateTime.now();
        if (RecallPolicy.quiet(now.getHour() * 60 + now.getMinute())) return;
        NotificationManager nm = c.getSystemService(NotificationManager.class);
        if (nm == null) return;
        nm.createNotificationChannel(
            new NotificationChannel(CHANNEL_GROUP, "Compagni", NotificationManager.IMPORTANCE_HIGH));
        Notification n = new Notification.Builder(c, CHANNEL_GROUP)
            .setSmallIcon(smallIcon(c))
            .setContentTitle(title)
            .setContentText(text)
            .setStyle(new Notification.BigTextStyle().bigText(text))
            .setContentIntent(openApp(c))
            .setAutoCancel(true)
            .build();
        nm.notify(GROUP_ID, n);
    }

    /** «Domani» dalla notifica degli obiettivi: per oggi non si mostra più. */
    static final String ACTION_LATER = "io.github.nernerone.tremendouspreparator.OBIETTIVI_DOMANI";
    private static final String GOALS_PREFS = "obiettivi";

    /** Obiettivi di oggi (aperti o completati), oppure null. */
    private static JSONObject todayGoals(JSONObject j) {
        if (j == null || !j.optBoolean("enabled", true)) return null;
        JSONObject g = j.optJSONObject("goals");
        if (g == null || !LocalDate.now().toString().equals(g.optString("date"))) return null;
        JSONArray items = g.optJSONArray("items");
        return items == null || items.length() == 0 ? null : g;
    }

    /** Righe dell'elenco: ✓ fatto, › il prossimo, ○ da fare; poi il ripasso. */
    static String goalsLines(JSONObject g) {
        JSONArray items = g.optJSONArray("items");
        StringBuilder sb = new StringBuilder();
        boolean next = true;
        for (int i = 0; items != null && i < items.length(); i++) {
            JSONObject it = items.optJSONObject(i);
            if (it == null) continue;
            int target = it.optInt("target");
            int done = Math.min(it.optInt("done"), target);
            String mark = done >= target ? "✓" : next ? "›" : "○";
            if (done < target) next = false;
            if (sb.length() > 0) sb.append("\n");
            sb.append(mark).append(' ').append(it.optString("name")).append(" · ").append(done).append(" di ").append(target);
        }
        JSONArray rev = g.optJSONArray("review");
        if (rev != null && rev.length() > 0) {
            StringBuilder names = new StringBuilder();
            int done = 0;
            int target = 0;
            for (int i = 0; i < rev.length(); i++) {
                JSONObject it = rev.optJSONObject(i);
                if (it == null) continue;
                if (names.length() > 0) names.append(", ");
                names.append(it.optString("name"));
                target += it.optInt("target");
                done += Math.min(it.optInt("done"), it.optInt("target"));
            }
            sb.append("\nRipasso: ").append(names).append(" · ").append(done).append(" di ").append(target);
        }
        return sb.toString();
    }

    /**
     * Notifica fissa del piano di oggi: barra a spicchi (uno per obiettivo, grande quanto le sue
     * domande, nel colore della materia) col proprio mezzo, l'elenco e «Studia: …». La sera anche
     * «Domani» (per oggi basta). A piano completato un riepilogo che si può togliere, una volta.
     * Silenziosa: suona solo il promemoria della sera.
     */
    static void showGoals(Context c) {
        NotificationManager nm = c.getSystemService(NotificationManager.class);
        if (nm == null) return;
        JSONObject j = config(c);
        JSONObject g = todayGoals(j);
        String today = LocalDate.now().toString();
        android.content.SharedPreferences p = c.getSharedPreferences(GOALS_PREFS, Context.MODE_PRIVATE);
        if (g == null || today.equals(p.getString("later", ""))) {
            nm.cancel(GOALS_ID);
            return;
        }
        JSONArray items = g.optJSONArray("items");
        int n = 0;
        int ok = 0;
        int missing = 0;
        int progress = 0;
        String nextName = null;
        java.util.List<int[]> segs = new java.util.ArrayList<>();
        for (int i = 0; i < items.length(); i++) {
            JSONObject it = items.optJSONObject(i);
            if (it == null) continue;
            int target = Math.max(0, it.optInt("target"));
            int done = Math.max(0, Math.min(it.optInt("done"), target));
            n++;
            if (done >= target) ok++;
            else if (nextName == null) nextName = it.optString("name");
            missing += target - done;
            progress += done;
            if (target > 0) segs.add(new int[] {target, (int) it.optLong("color", 0xff1565c0L)});
        }
        boolean complete = ok == n;
        if (complete && today.equals(p.getString("done_shown", ""))) return;
        // piano riaperto (obiettivo aggiunto): il riepilogo tornerà quando sarà di nuovo completo
        if (!complete && p.contains("done_shown")) p.edit().remove("done_shown").apply();
        NotificationChannel goals = new NotificationChannel(CHANNEL_GOALS, "Obiettivi del giorno", NotificationManager.IMPORTANCE_DEFAULT);
        goals.setSound(null, null);
        goals.enableVibration(false);
        nm.createNotificationChannel(goals);
        String lines = goalsLines(g);
        String title = complete ? "Piano di oggi completato · " + n + " di " + n : "Piano di oggi · " + ok + " di " + n;
        String text = complete
            ? ""
            : (missing == 1 ? "Manca 1 domanda" : "Mancano " + missing + " domande") + " · ora: " + nextName;
        Notification.Builder b = new Notification.Builder(c, CHANNEL_GOALS)
            .setSmallIcon(smallIcon(c))
            .setContentTitle(title)
            .setContentText(text)
            .setContentIntent(openApp(c))
            .setOnlyAlertOnce(true)
            .setShowWhen(false);
        if (complete) {
            b.setAutoCancel(true).setStyle(new Notification.BigTextStyle().bigText(lines));
            p.edit().putString("done_shown", today).apply();
            nm.notify(GOALS_ID, b.build());
            return;
        }
        b.setOngoing(true);
        int max = 0;
        for (int[] s : segs) max += s[0];
        if (!NotifyBar.apply(c, b, title, text + "\n" + lines, progress, segs, 0xff1565c0, StudyNotify.moving(), 0)) {
            b.setStyle(new Notification.BigTextStyle().bigText(text + "\n" + lines));
            if (max > 0) b.setProgress(max, progress, false);
        }
        if (nextName != null) {
            b.addAction(new Notification.Action.Builder(null, "Studia: " + nextName, StudyNotify.button(c, "studia", 10)).build());
        }
        b.addAction(new Notification.Action.Builder(null, "Piano", StudyNotify.button(c, "piano", 11)).build());
        LocalDateTime now = LocalDateTime.now();
        if (now.getHour() * 60 + now.getMinute() >= evening(j)) {
            b.addAction(new Notification.Action.Builder(null, "Domani", alarmIntent(c, ACTION_LATER, 32)).build());
        }
        nm.notify(GOALS_ID, b.build());
    }

    /** Mezzo o abiti cambiati, studio iniziato o ai box: se la notifica del piano c'è, si aggiorna. */
    static void refreshGoals(Context c) {
        NotificationManager nm = c.getSystemService(NotificationManager.class);
        if (nm == null) return;
        for (android.service.notification.StatusBarNotification n : nm.getActiveNotifications()) {
            if (n.getId() == GOALS_ID) {
                showGoals(c);
                return;
            }
        }
    }

    /** «Domani»: per oggi la notifica degli obiettivi non torna. */
    static void goalsLater(Context c) {
        c.getSharedPreferences(GOALS_PREFS, Context.MODE_PRIVATE).edit().putString("later", LocalDate.now().toString()).apply();
        clearGoals(c);
    }

    static void clearGoals(Context c) {
        NotificationManager nm = c.getSystemService(NotificationManager.class);
        if (nm != null) nm.cancel(GOALS_ID);
    }
}
