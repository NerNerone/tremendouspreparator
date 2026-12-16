package io.github.nernerone.tremendouspreparator;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.drawable.Icon;
import android.os.Handler;
import android.os.Looper;
import android.os.PowerManager;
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
 * Notifiche fisse dello studio. Su Android 16+ sono «aggiornamenti in tempo reale»
 * (ProgressStyle, come la navigazione di Maps), col proprio mezzo sulla barra.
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

    // il proprio mezzo sulla barra (Android 16+): fotogrammi disegnati dall'app in
    // files/notifica/mezzo-<k>.png; corre ripubblicando la notifica col fotogramma dopo, ai box
    // resta fermo. Con lo schermo spento non si ripubblica (batteria).
    private static final long FRAME_MS = 333;
    private static final Handler ANIM = new Handler(Looper.getMainLooper());
    private static String carKey = "";
    private static Icon[] carFrames;
    private static int frame;
    private static JSONObject last;
    private static Context app;
    private static final Runnable TICK = new Runnable() {
        @Override
        public void run() {
            try {
                tick();
            } catch (Exception e) {
                // un fotogramma perso: l'animazione si ferma, la notifica resta
            }
        }

        private void tick() {
            JSONObject j = last;
            Context c = app;
            Icon[] fr = carFrames;
            if (j == null || c == null || fr == null || !j.optBoolean("moving", false)) return;
            PowerManager pm = c.getSystemService(PowerManager.class);
            if (pm != null && !pm.isInteractive()) {
                ANIM.postDelayed(TICK, 2000);
                return;
            }
            NotificationManager nm = c.getSystemService(NotificationManager.class);
            if (nm == null) return;
            if (j.has("focus") && !FocusService.enforcing(c)) {
                // concentrazione finita nel frattempo: niente notifica rimessa dopo che il servizio l'ha tolta
                nm.cancel(FOCUS_ID);
                return;
            }
            frame = (frame + 1) % fr.length;
            if (j.has("focus")) {
                nm.notify(FOCUS_ID, buildFocus(c, j));
            } else {
                nm.notify(ID, build(c, j));
            }
            ANIM.postDelayed(TICK, FRAME_MS);
        }
    };

    /** Fotogrammi del mezzo indicati dallo stato (riletti solo se cambiano skin o colore). */
    private static void loadCar(Context c, JSONObject j) {
        String key = j.optString("car", "");
        int n = Math.max(0, Math.min(16, j.optInt("car_frames", 0)));
        if (key.isEmpty() || n == 0) {
            carKey = "";
            carFrames = null;
            return;
        }
        if (key.equals(carKey) && carFrames != null) return;
        Icon[] out = new Icon[n];
        for (int k = 0; k < n; k++) {
            Bitmap b = BitmapFactory.decodeFile(new File(c.getFilesDir(), "notifica/mezzo-" + k + ".png").getPath());
            if (b == null) {
                carKey = "";
                carFrames = null;
                return;
            }
            out[k] = Icon.createWithBitmap(b);
        }
        carKey = key;
        carFrames = out;
        frame = 0;
    }

    /** Mezzo che corre (in pista, Android 16+) o fermo: riparte o si ferma l'animazione. */
    private static void animate(Context c, JSONObject j) {
        ANIM.removeCallbacks(TICK);
        last = j;
        app = c.getApplicationContext();
        if (j != null && j.optBoolean("moving", false) && carFrames != null && android.os.Build.VERSION.SDK_INT >= 36) {
            ANIM.postDelayed(TICK, FRAME_MS);
        }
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
     * "segment", "color":argb, "car", "car_frames", "moving", "focus":{…}}. Stato 0 senza
     * "focus" = nessuna notifica. Sul thread principale (come l'animazione), così un fotogramma
     * in ritardo non ripubblica una notifica appena tolta.
     */
    static void show(Context c, String json) {
        final Context ctx = c.getApplicationContext();
        ANIM.post(() -> {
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
        if (j.has("focus")) {
            focusChannel(c);
            loadCar(c, j);
            saveFocus(c, json);
            nm.notify(FOCUS_ID, buildFocus(c, j));
            // la sessione è dentro la notifica della concentrazione
            nm.cancel(ID);
            animate(c, j);
            return;
        }
        // finita la concentrazione (se il servizio non l'ha già tolta)
        if (!FocusService.enforcing(c)) nm.cancel(FOCUS_ID);
        if (j.optInt("state", 0) == 0) {
            animate(c, null);
            nm.cancel(ID);
            return;
        }
        channel(c);
        loadCar(c, j);
        nm.notify(ID, build(c, j));
        animate(c, j);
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
        loadCar(c, j);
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
        // fino ad Android 15 sullo sfondo nel colore dell'app (notifica del servizio in primo
        // piano); dal 16 no, se no non diventa un aggiornamento in tempo reale
        if (android.os.Build.VERSION.SDK_INT < 36) b.setColorized(true);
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
            segs.add(new int[] {size, (int) g.optLong("color", color)});
            progress += Math.max(0, Math.min(size, g.optInt("done", 0)));
        }
        long start = f.optLong("start", 0);
        if (segs.isEmpty() && until > now && start > 0 && start < until) {
            int total = (int) Math.max(1, (until - start) / 60_000);
            segs.add(new int[] {total, color});
            progress = (int) Math.max(0, Math.min(total, (now - start) / 60_000));
        }
        int max = 0;
        for (int[] s : segs) max += s[0];
        Icon[] fr = carFrames;
        Icon car = fr == null ? null : fr[j.optBoolean("moving", false) ? frame % fr.length : 0];
        boolean styled = max > 0 && progressStyle(c, b, progress, segs, color, car);
        if (!styled) {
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
        promote(b);
        return b.build();
    }

    /** Android 16: promossa ad aggiornamento in tempo reale (barra di stato, schermata di blocco). */
    private static void promote(Notification.Builder b) {
        try {
            Notification.Builder.class.getMethod("setRequestPromotedOngoing", boolean.class).invoke(b, true);
        } catch (Exception e) {
            // versione precedente
        }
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
        Icon[] fr = carFrames;
        Icon car = fr == null ? null : fr[j.optBoolean("moving", false) ? frame % fr.length : 0];
        if (!progressStyle(c, b, progress, segs, color, car)) {
            b.setProgress(max, progress, false);
        }
        promote(b);
        return b.build();
    }

    /**
     * ProgressStyle (Android 16+), per riflessione: compila con la piattaforma attuale. Spicchi
     * {lunghezza, colore}; dopo l'avanzamento il sistema li sbiadisce. Mai «colorizzata»: le
     * notifiche colorate non diventano aggiornamenti in tempo reale.
     */
    private static boolean progressStyle(Context c, Notification.Builder b, int progress, List<int[]> parts, int color,
                                         Icon car) {
        if (android.os.Build.VERSION.SDK_INT < 36) return false;
        try {
            Class<?> ps = Class.forName("android.app.Notification$ProgressStyle");
            Class<?> seg = Class.forName("android.app.Notification$ProgressStyle$Segment");
            Object style = ps.getConstructor().newInstance();
            List<Object> segs = new ArrayList<>();
            for (int[] p : parts) {
                Object s = seg.getConstructor(int.class).newInstance(p[0]);
                seg.getMethod("setColor", int.class).invoke(s, p[1]);
                segs.add(s);
            }
            ps.getMethod("setProgressSegments", List.class).invoke(style, segs);
            ps.getMethod("setProgress", int.class).invoke(style, progress);
            ps.getMethod("setStyledByProgress", boolean.class).invoke(style, true);
            // il proprio mezzo (skin e colore scelti, muso nel verso della barra); senza i suoi
            // fotogrammi la monoposto stilizzata nel colore dell'app
            Icon tracker = car;
            if (tracker == null) {
                int res = c.getResources().getIdentifier("ic_car", "drawable", c.getPackageName());
                tracker = Icon.createWithResource(c, res != 0 ? res : smallIcon(c));
                tracker.setTint(color);
            }
            ps.getMethod("setProgressTrackerIcon", Icon.class).invoke(style, tracker);
            b.setStyle((Notification.Style) style);
            return true;
        } catch (Exception e) {
            return false;
        }
    }
}
