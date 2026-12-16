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
 * Promemoria in quattro fasce (mattina, dopo pranzo, pomeriggio, sera) e notifica fissa con
 * gli obiettivi del giorno. L'app (Rust) scrive files/reminder.json con gli orari e i testi
 * pronti per oggi e domani (ReminderState::compute_slots in crates/prep-core/src/reminder.rs):
 * qui si programma l'allarme della prossima fascia e si mostra il testo di quella scattata.
 */
final class Reminders {
    static final String ACTION = "io.github.nernerone.tremendouspreparator.PROMEMORIA";
    static final String ACTION_CLEAR = "io.github.nernerone.tremendouspreparator.MEZZANOTTE";
    static final int NOTIFICATION_ID = 1;
    static final int GOALS_ID = 2;
    // canali nuovi ad alta importanza (quella di un canale esistente non si può più cambiare:
    // i vecchi «promemoria» e «obiettivi» finivano tra le notifiche silenziose)
    private static final String CHANNEL = "promemoria-alta";
    private static final String CHANNEL_GOALS = "obiettivi-alta";
    private static final String[] DEFAULT_TIMES = {"08:30", "13:45", "17:30", "21:00"};

    private Reminders() {}

    private static JSONObject config(Context c) {
        try {
            File f = new File(c.getFilesDir(), "reminder.json");
            return new JSONObject(new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8));
        } catch (Exception e) {
            return null; // app mai aperta o file illeggibile: valori predefiniti
        }
    }

    private static PendingIntent alarmIntent(Context c, String action, int code) {
        Intent i = new Intent(c, ReminderReceiver.class).setAction(action);
        return PendingIntent.getBroadcast(c, code, i, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    /** Orari delle fasce, in minuti dalla mezzanotte. */
    private static int[] times(JSONObject j) {
        JSONArray a = j == null ? null : j.optJSONArray("times");
        int n = a == null || a.length() == 0 ? DEFAULT_TIMES.length : a.length();
        int[] out = new int[n];
        for (int i = 0; i < n; i++) {
            String t = a == null || a.length() == 0 ? DEFAULT_TIMES[i] : a.optString(i, "12:00");
            try {
                String[] p = t.trim().split("[:.]");
                out[i] = Integer.parseInt(p[0]) * 60 + Integer.parseInt(p[1]);
            } catch (Exception e) {
                out[i] = 12 * 60;
            }
        }
        return out;
    }

    private static long at(LocalDateTime t) {
        return t.atZone(ZoneId.systemDefault()).toInstant().toEpochMilli();
    }

    /** Programma l'allarme della prossima fascia (e la pulizia di mezzanotte). */
    static void schedule(Context c) {
        AlarmManager am = c.getSystemService(AlarmManager.class);
        if (am == null) return;
        PendingIntent pi = alarmIntent(c, ACTION, 0);
        PendingIntent clear = alarmIntent(c, ACTION_CLEAR, 3);
        am.cancel(pi);
        am.cancel(clear);
        JSONObject j = config(c);
        if (j != null && !j.optBoolean("enabled", true)) return;
        LocalDateTime now = LocalDateTime.now();
        LocalDateTime best = null;
        for (int m : times(j)) {
            LocalDateTime t = now.toLocalDate().atTime(m / 60, m % 60);
            if (!t.isAfter(now.plusSeconds(30))) t = t.plusDays(1);
            if (best == null || t.isBefore(best)) best = t;
        }
        // inesatto ma consentito anche in Doze, e non richiede il permesso per gli allarmi esatti
        if (best != null) am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at(best), pi);
        if (openGoals(j) != null) {
            am.set(AlarmManager.RTC, at(now.toLocalDate().plusDays(1).atTime(0, 1)), clear);
        }
    }

    /** Fascia scattata adesso (l'ultima con orario passato da meno di 3 ore): {titolo, testo}. */
    static String[] dueSlot(JSONObject j, LocalDateTime now) {
        String today = now.toLocalDate().toString();
        int nowMin = now.getHour() * 60 + now.getMinute();
        int[] ts = times(j);
        int k = -1;
        for (int i = 0; i < ts.length; i++) {
            if (ts[i] <= nowMin && nowMin - ts[i] < 180 && (k < 0 || ts[i] > ts[k])) k = i;
        }
        if (k < 0) return null;
        JSONArray slots = j == null ? null : j.optJSONArray("slots");
        for (int i = 0; slots != null && i < slots.length(); i++) {
            JSONObject s = slots.optJSONObject(i);
            if (s == null || !today.equals(s.optString("date"))) continue;
            if (s.optInt("hour") * 60 + s.optInt("minute") != ts[k]) continue;
            String title = s.optString("title");
            return title.isEmpty() ? null : new String[] {title, s.optString("text")};
        }
        // l'app non è stata aperta di recente: testo generico per la fascia
        if (k == 0) return new String[] {"Buongiorno!", "Apri l'app e scegli gli obiettivi di oggi."};
        if (k == ts.length - 1) return new String[] {"Prima di chiudere la giornata", "Un quiz breve o le flashcard: bastano 10 minuti."};
        return new String[] {"Pausa studio?", "Un blocco da 10 domande richiede circa 15 minuti."};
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
        for (String old : new String[] {"promemoria", "obiettivi", "concentrazione"}) {
            try {
                nm.deleteNotificationChannel(old);
            } catch (Exception e) {
                // non c'era
            }
        }
    }

    /** Notifica della fascia scattata. */
    static void show(Context c) {
        JSONObject j = config(c);
        if (j != null && !j.optBoolean("enabled", true)) return;
        String[] msg = dueSlot(j, LocalDateTime.now());
        if (msg == null) return;
        NotificationManager nm = c.getSystemService(NotificationManager.class);
        if (nm == null) return;
        nm.createNotificationChannel(
            new NotificationChannel(CHANNEL, "Promemoria di studio", NotificationManager.IMPORTANCE_HIGH));
        Notification n = new Notification.Builder(c, CHANNEL)
            .setSmallIcon(smallIcon(c))
            .setContentTitle(msg[0])
            .setContentText(msg[1])
            .setStyle(new Notification.BigTextStyle().bigText(msg[1]))
            .setContentIntent(openApp(c))
            .setAutoCancel(true)
            .build();
        nm.notify(NOTIFICATION_ID, n);
    }

    private static final String CHANNEL_GROUP = "gruppo";
    private static final int GROUP_ID = 4310;

    /** Avviso del gruppo di studio («vieni a studiare»), subito. */
    static void notifyNow(Context c, String title, String text) {
        NotificationManager nm = c.getSystemService(NotificationManager.class);
        if (nm == null) return;
        nm.createNotificationChannel(
            new NotificationChannel(CHANNEL_GROUP, "Studio di gruppo", NotificationManager.IMPORTANCE_HIGH));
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
            ? "Tutti gli obiettivi di oggi fatti"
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
        if (!(max > 0 && goalsBar(c, b, progress, segs, text + "\n" + lines))) {
            b.setStyle(new Notification.BigTextStyle().bigText(text + "\n" + lines));
            if (max > 0) b.setProgress(max, progress, false);
        }
        if (nextName != null) {
            b.addAction(new Notification.Action.Builder(null, "Studia: " + nextName, StudyNotify.button(c, "studia", 10)).build());
        }
        b.addAction(new Notification.Action.Builder(null, "Piano", StudyNotify.button(c, "piano", 11)).build());
        // la sera: dall'ultimo promemoria della giornata (o dall'ora della sera, se prima)
        int evening = (j == null ? 21 : j.optInt("evening_hour", 21)) * 60 + (j == null ? 30 : j.optInt("evening_minute", 30));
        int last = 0;
        for (int m : times(j)) last = Math.max(last, m);
        evening = Math.min(evening, Math.max(last, 17 * 60));
        LocalDateTime now = LocalDateTime.now();
        if (now.getHour() * 60 + now.getMinute() >= evening) {
            b.addAction(new Notification.Action.Builder(null, "Domani", alarmIntent(c, ACTION_LATER, 32)).build());
        }
        nm.notify(GOALS_ID, b.build());
    }

    /** «Domani»: per oggi la notifica degli obiettivi non torna. */
    static void goalsLater(Context c) {
        c.getSharedPreferences(GOALS_PREFS, Context.MODE_PRIVATE).edit().putString("later", LocalDate.now().toString()).apply();
        clearGoals(c);
    }

    /** Barra a spicchi (Android 16+, per riflessione), col proprio mezzo fermo se c'è. */
    private static boolean goalsBar(Context c, Notification.Builder b, int progress, java.util.List<int[]> parts, String text) {
        if (android.os.Build.VERSION.SDK_INT < 36) return false;
        try {
            Class<?> ps = Class.forName("android.app.Notification$ProgressStyle");
            Class<?> seg = Class.forName("android.app.Notification$ProgressStyle$Segment");
            Object style = ps.getConstructor().newInstance();
            java.util.List<Object> segs = new java.util.ArrayList<>();
            for (int[] p : parts) {
                Object s = seg.getConstructor(int.class).newInstance(p[0]);
                seg.getMethod("setColor", int.class).invoke(s, p[1]);
                segs.add(s);
            }
            ps.getMethod("setProgressSegments", java.util.List.class).invoke(style, segs);
            ps.getMethod("setProgress", int.class).invoke(style, progress);
            ps.getMethod("setStyledByProgress", boolean.class).invoke(style, true);
            android.graphics.Bitmap car = android.graphics.BitmapFactory.decodeFile(
                new File(c.getFilesDir(), "notifica/mezzo-0.png").getPath());
            if (car != null) {
                ps.getMethod("setProgressTrackerIcon", android.graphics.drawable.Icon.class)
                    .invoke(style, android.graphics.drawable.Icon.createWithBitmap(car));
            }
            b.setContentText(text);
            b.setStyle((Notification.Style) style);
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    static void clearGoals(Context c) {
        NotificationManager nm = c.getSystemService(NotificationManager.class);
        if (nm != null) nm.cancel(GOALS_ID);
    }
}
