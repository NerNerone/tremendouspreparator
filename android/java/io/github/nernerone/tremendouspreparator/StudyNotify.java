package io.github.nernerone.tremendouspreparator;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.os.Handler;
import android.os.Looper;
import java.io.FileOutputStream;
import java.nio.charset.StandardCharsets;
import java.io.File;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;
import java.util.Locale;
import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Notifiche fisse dello studio, col proprio mezzo che corre sulla barra e ai box sta fermo (vedi
 * {@link NotifyBar}).
 * <ul>
 * <li>Sessione di studio ({@link #ID}, canale «studio»): cronometro, cosa si studia, segmenti da
 *     25 minuti, uno per scatto del ritmo.</li>
 * <li>Concentrazione ({@link #FOCUS_ID}, canale «concentrazione»): è anche la notifica del
 *     servizio in primo piano. Fine e conto alla rovescia, il piano di oggi (uno spicchio per
 *     obiettivo, nel colore della materia), la gara e i pulsanti. Finché c'è, quella della
 *     sessione è nascosta.</li>
 * </ul>
 * I pulsanti aprono solo l'app (MainActivity scrive il verbo in files/import/): pit stop e
 * «Termina» si confermano nella plancia, mai dalla notifica.
 */
final class StudyNotify {
    private StudyNotify() {}

    static final String CHANNEL = "studio";
    static final int ID = 4320;
    static final String FOCUS_CHANNEL = "concentrazione-fissa";
    static final int FOCUS_ID = 4321;
    /** Azione degli intent dei pulsanti: prefisso + verbo (+ indice, perché siano distinti). */
    static final String ACTION_PREFIX = "io.github.nernerone.tremendouspreparator.NOTIFICA.";
    /** Ultima notifica della concentrazione, per il servizio (altro processo) che la riparte. */
    private static final String FOCUS_FILE = "notifica/concentrazione.json";

    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    /** Si sta studiando (non ai box): il mezzo corre, anche sulla notifica del piano di oggi. */
    private static volatile boolean moving;

    static boolean moving() {
        return moving;
    }

    /** Canale visibile ma senza suono né vibrazione (aggiornamenti continui). */
    static void channel(Context c) {
        NotificationManager nm = c.getSystemService(NotificationManager.class);
        if (nm == null) return;
        NotificationChannel ch = new NotificationChannel(CHANNEL, "Sessione di studio", NotificationManager.IMPORTANCE_DEFAULT);
        ch.setSound(null, null);
        ch.enableVibration(false);
        ch.setShowBadge(false);
        nm.createNotificationChannel(ch);
    }

    /** Canale della concentrazione: fisso e silenzioso (anche il servizio lo crea, dopo un riavvio). */
    static void focusChannel(Context c) {
        NotificationManager nm = c.getSystemService(NotificationManager.class);
        if (nm == null) return;
        NotificationChannel ch = new NotificationChannel(FOCUS_CHANNEL, "Concentrazione", NotificationManager.IMPORTANCE_DEFAULT);
        ch.setSound(null, null);
        ch.enableVibration(false);
        ch.setShowBadge(false);
        nm.createNotificationChannel(ch);
    }

    static int smallIcon(Context c) {
        int icon = c.getResources().getIdentifier("ic_notify", "drawable", c.getPackageName());
        return icon != 0 ? icon : c.getApplicationInfo().icon;
    }

    private static PendingIntent open(Context c) {
        Intent i = c.getPackageManager().getLaunchIntentForPackage(c.getPackageName());
        if (i != null) i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED);
        return PendingIntent.getActivity(c, 7, i, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    /** Pulsante: apre l'app (MainActivity) con il verbo nell'azione; codici 20+ (0..7 già usati). */
    static PendingIntent button(Context c, String verb, int k) {
        Intent i = new Intent(c, MainActivity.class)
            .setAction(ACTION_PREFIX + verb + "." + k)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED);
        return PendingIntent.getActivity(c, 20 + k, i, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    /**
     * Stato dal lato Rust: {"state":0|1|2, "title", "text", "since":ms, "progress", "max",
     * "segment", "color":argb, "moving", "focus":{…}}. Stato 0 senza "focus" = nessuna notifica.
     */
    static void show(Context c, String json) {
        final Context ctx = c.getApplicationContext();
        MAIN.post(() -> {
            try {
                showNow(ctx, json);
            } catch (Exception e) {
                // stato illeggibile o notifica rifiutata: resta quella di prima
            }
        });
    }

    /** Notifica minima della concentrazione, se quella completa non si riesce a costruire. */
    static Notification focusPlain(Context c) {
        try {
            focusChannel(c);
        } catch (Exception e) {
            // canale già com'è
        }
        return new Notification.Builder(c, FOCUS_CHANNEL)
            .setSmallIcon(smallIcon(c))
            .setContentTitle("Concentrazione attiva")
            .setContentText("Solo Tremendous e le app scelte")
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .build();
    }

    private static void showNow(Context c, String json) {
        NotificationManager nm = c.getSystemService(NotificationManager.class);
        if (nm == null) return;
        JSONObject j;
        try {
            j = new JSONObject(json);
        } catch (Exception e) {
            return;
        }
        // concentrazione già finita (stato in ritardo): niente notifica che resta appesa
        if (j.has("focus") && !FocusService.enforcing(c)) j.remove("focus");
        boolean run = j.optBoolean("moving", false);
        if (run != moving) {
            moving = run;
            // anche sul piano di oggi il mezzo parte e si ferma
            Reminders.refreshGoals(c);
        }
        if (j.has("focus")) {
            focusChannel(c);
            saveFocus(c, json);
            nm.notify(FOCUS_ID, buildFocus(c, j));
            // la sessione è dentro la notifica della concentrazione
            nm.cancel(ID);
            return;
        }
        // finita la concentrazione (se il servizio non l'ha già tolta)
        if (!FocusService.enforcing(c)) nm.cancel(FOCUS_ID);
        if (j.optInt("state", 0) == 0) {
            nm.cancel(ID);
            return;
        }
        channel(c);
        nm.notify(ID, build(c, j));
    }

    private static void saveFocus(Context c, String json) {
        File f = new File(c.getFilesDir(), FOCUS_FILE);
        File tmp = new File(c.getFilesDir(), FOCUS_FILE + ".tmp");
        f.getParentFile().mkdirs();
        try (FileOutputStream out = new FileOutputStream(tmp)) {
            out.write(json.getBytes(StandardCharsets.UTF_8));
        } catch (Exception e) {
            tmp.delete();
            return;
        }
        if (!tmp.renameTo(f)) tmp.delete();
    }

    /**
     * Notifica con cui parte il servizio (altro processo, anche dopo un riavvio senza l'app):
     * l'ultima scritta dall'app se è della stessa concentrazione, altrimenti solo la fine.
     */
    static Notification focusForService(Context c, long until) {
        focusChannel(c);
        JSONObject j = null;
        try {
            byte[] b = java.nio.file.Files.readAllBytes(new File(c.getFilesDir(), FOCUS_FILE).toPath());
            j = new JSONObject(new String(b, StandardCharsets.UTF_8));
            JSONObject f = j.optJSONObject("focus");
            if (f == null || f.optLong("until", 0) != until) j = null;
        } catch (Exception e) {
            j = null;
        }
        if (j == null) {
            j = new JSONObject();
            try {
                String end = until > System.currentTimeMillis()
                    ? "Concentrazione · fino alle " + new SimpleDateFormat("HH:mm", Locale.ITALY).format(new Date(until))
                    : "Concentrazione · fino a «Termina»";
                JSONObject f = new JSONObject();
                f.put("title", end);
                f.put("lines", new JSONArray().put("Solo Tremendous e le app scelte"));
                f.put("until", until);
                f.put("actions", new JSONArray().put(new JSONArray().put("studia").put("Studia ora")));
                j.put("focus", f);
            } catch (Exception e) {
                // resta vuota
            }
        }
        return buildFocus(c, j);
    }

    static Notification buildFocus(Context c, JSONObject j) {
        JSONObject f = j.optJSONObject("focus");
        if (f == null) f = new JSONObject();
        int color = (int) j.optLong("color", 0xff1565c0L);
        long until = f.optLong("until", 0);
        long now = System.currentTimeMillis();
        StringBuilder text = new StringBuilder();
        JSONArray lines = f.optJSONArray("lines");
        for (int k = 0; lines != null && k < lines.length(); k++) {
            String line = lines.optString(k);
            // i minuti che mancano si rifanno qui: l'app può restare ferma a lungo
            if (k == 0 && until > now && line.startsWith("Ancora ")) {
                long m = Math.max(1, (until - now + 59_999) / 60_000);
                int dot = line.indexOf(" · ");
                line = (m == 1 ? "Ancora 1 minuto" : "Ancora " + m + " minuti") + (dot < 0 ? "" : line.substring(dot));
            }
            if (k > 0) text.append('\n');
            text.append(line);
        }
        String first = text.indexOf("\n") < 0 ? text.toString() : text.substring(0, text.indexOf("\n"));
        Notification.Builder b = new Notification.Builder(c, FOCUS_CHANNEL)
            .setSmallIcon(smallIcon(c))
            .setContentTitle(f.optString("title", "Concentrazione"))
            .setContentText(text.toString())
            .setContentIntent(open(c))
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setCategory(Notification.CATEGORY_PROGRESS)
            .setGroup(FOCUS_CHANNEL)
            .setColor(color);
        // sullo sfondo nel colore dell'app (notifica del servizio in primo piano): scritte e barra
        // in bianco o nero, quello che si legge meglio
        b.setColorized(true);
        int ink = android.graphics.Color.luminance(color) > 0.179f ? 0xff000000 : 0xffffffff;
        if (until > now) {
            // conto alla rovescia del sistema: non serve ripubblicare
            b.setShowWhen(true).setWhen(until).setUsesChronometer(true).setChronometerCountDown(true);
        } else {
            b.setShowWhen(false);
        }
        // barra: il piano di oggi (uno spicchio per obiettivo), altrimenti il tempo del blocco
        List<int[]> segs = new ArrayList<>();
        int progress = 0;
        JSONArray plan = f.optJSONArray("plan");
        for (int k = 0; plan != null && k < plan.length(); k++) {
            JSONObject g = plan.optJSONObject(k);
            if (g == null) continue;
            int size = Math.max(1, g.optInt("size", 1));
            segs.add(new int[] {size, ink});
            progress += Math.max(0, Math.min(size, g.optInt("done", 0)));
        }
        long start = f.optLong("start", 0);
        if (segs.isEmpty() && until > now && start > 0 && start < until) {
            int total = (int) Math.max(1, (until - start) / 60_000);
            segs.add(new int[] {total, ink});
            progress = (int) Math.max(0, Math.min(total, (now - start) / 60_000));
        }
        int max = 0;
        for (int[] s : segs) max += s[0];
        String title = f.optString("title", "Concentrazione");
        if (!NotifyBar.apply(c, b, title, text.toString(), progress, segs, ink, j.optBoolean("moving", false), ink)) {
            b.setStyle(new Notification.BigTextStyle().bigText(text.toString()));
            if (max > 0) b.setProgress(max, progress, false);
        }
        // sulla schermata di blocco: senza «Termina» e senza le righe (solo la prima)
        Notification.Builder pub = new Notification.Builder(c, FOCUS_CHANNEL)
            .setSmallIcon(smallIcon(c))
            .setContentTitle(f.optString("title", "Concentrazione"))
            .setContentText(first)
            .setContentIntent(open(c))
            .setOngoing(true)
            .setColor(color);
        JSONArray actions = f.optJSONArray("actions");
        for (int k = 0; actions != null && k < actions.length() && k < 3; k++) {
            JSONArray a = actions.optJSONArray(k);
            if (a == null) continue;
            String verb = a.optString(0, "");
            Notification.Action act = new Notification.Action.Builder(null, a.optString(1, ""), button(c, verb, k)).build();
            b.addAction(act);
            if (!"termina".equals(verb)) pub.addAction(act);
        }
        b.setPublicVersion(pub.build());
        return b.build();
    }

    static Notification build(Context c, JSONObject j) {
        int color = (int) j.optLong("color", 0xff1565c0L);
        long since = j.optLong("since", System.currentTimeMillis());
        int max = Math.max(1, j.optInt("max", 200));
        int progress = Math.max(0, Math.min(max, j.optInt("progress", 0)));
        int segment = Math.max(1, j.optInt("segment", 25));
        Notification.Builder b = new Notification.Builder(c, CHANNEL)
            .setSmallIcon(smallIcon(c))
            .setContentTitle(j.optString("title", "Sessione di studio"))
            .setContentText(j.optString("text", ""))
            .setContentIntent(open(c))
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setCategory(Notification.CATEGORY_PROGRESS)
            .setColor(color)
            .setShowWhen(true)
            .setWhen(since)
            .setUsesChronometer(true);
        List<int[]> segs = new ArrayList<>();
        for (int done = 0; done < max; done += segment) segs.add(new int[] {Math.min(segment, max - done), color});
        if (!NotifyBar.apply(c, b, j.optString("title", "Sessione di studio"), j.optString("text", ""), progress, segs, color,
                j.optBoolean("moving", false), 0)) {
            b.setProgress(max, progress, false);
        }
        return b.build();
    }
}
