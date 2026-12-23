package io.github.nernerone.tremendouspreparator;

import android.app.KeyguardManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.app.usage.UsageEvents;
import android.app.usage.UsageStatsManager;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.content.pm.ServiceInfo;
import android.graphics.Color;
import android.graphics.PixelFormat;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.WindowManager;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.util.Calendar;
import java.util.HashSet;
import java.util.Set;

/**
 * Pedaggio: aprendo una delle app scelte (Instagram, TikTok…) un attimo di attesa, con «Non
 * aprire» in vista. «Apri lo stesso» c'è sempre. Guarda l'app davanti solo a schermo acceso; non
 * salva né manda da nessuna parte quali app si aprono. Durante la concentrazione sta fermo.
 */
public class TollService extends Service {
    private static final String PREFS = "toll";
    private static final String CHANNEL = "pedaggio";
    private static final int ID = 21;
    private static final long POLL_MS = 700;

    private final Handler handler = new Handler(Looper.getMainLooper());
    private String foreground = "";
    private long lastQuery;
    private View overlay;
    private String asking = "";
    /** App passata, finché resta davanti (e per un po' dopo). */
    private String passed = "";
    /** App rifiutata: gli eventi d'uso la danno davanti ancora per un attimo. */
    private String skip = "";
    private BroadcastReceiver screen;

    static SharedPreferences prefs(Context c) {
        return c.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }

    /** Dall'app: {"on":…, "apps":[…], "rest":[…]}. Accende o spegne il servizio. */
    static void set(Context c, String json) {
        try {
            org.json.JSONObject j = new org.json.JSONObject(json);
            org.json.JSONArray a = j.optJSONArray("apps");
            Set<String> apps = new HashSet<>();
            for (int i = 0; a != null && i < a.length(); i++) apps.add(a.getString(i));
            org.json.JSONArray r = j.optJSONArray("rest");
            StringBuilder rest = new StringBuilder();
            for (int i = 0; r != null && i < r.length(); i++) rest.append(r.getInt(i));
            prefs(c).edit().putBoolean("on", j.optBoolean("on") && !apps.isEmpty()).putStringSet("apps", apps)
                .putString("rest", rest.toString()).commit();
        } catch (Exception e) {
            return;
        }
        ensure(c);
    }

    static boolean wanted(Context c) {
        return prefs(c).getBoolean("on", false) && FocusService.hasUsageAccess(c) && FocusService.hasOverlay(c);
    }

    /** Acceso solo se scelto e coi permessi dati. */
    static void ensure(Context c) {
        SharedPreferences p = prefs(c);
        Intent i = new Intent(c, TollService.class);
        try {
            if (!wanted(c)) {
                c.stopService(i);
                return;
            }
            // il processo è un altro: le scelte viaggiano nell'intent
            i.putExtra("apps", new java.util.ArrayList<>(p.getStringSet("apps", new HashSet<>())));
            i.putExtra("rest", p.getString("rest", ""));
            c.startForegroundService(i);
        } catch (Exception e) {
            // da sfondo può non essere permesso: riparte all'apertura dell'app
        }
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    /** Scelte e conteggio del giorno, solo di questo processo. */
    private SharedPreferences own() {
        return getSharedPreferences("toll_svc", Context.MODE_PRIVATE);
    }

    @Override
    public void onCreate() {
        super.onCreate();
        CrashLog.install(this);
        screen = new BroadcastReceiver() {
            @Override
            public void onReceive(Context c, Intent i) {
                handler.removeCallbacks(poll);
                if (Intent.ACTION_SCREEN_OFF.equals(i.getAction())) {
                    hideOverlay();
                } else {
                    startPoll();
                }
            }
        };
        IntentFilter f = new IntentFilter(Intent.ACTION_SCREEN_ON);
        f.addAction(Intent.ACTION_SCREEN_OFF);
        registerReceiver(screen, f);
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent != null && intent.hasExtra("apps")) {
            java.util.ArrayList<String> apps = intent.getStringArrayListExtra("apps");
            own().edit().putStringSet("apps", new HashSet<>(apps != null ? apps : new java.util.ArrayList<>()))
                .putString("rest", intent.getStringExtra("rest")).commit();
        }
        try {
            if (android.os.Build.VERSION.SDK_INT >= 34) {
                startForeground(ID, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
            } else {
                startForeground(ID, notification());
            }
        } catch (Exception e) {
            stopSelf();
            return START_NOT_STICKY;
        }
        startPoll();
        return START_STICKY;
    }

    private void startPoll() {
        handler.removeCallbacks(poll);
        PowerManager pm = getSystemService(PowerManager.class);
        if (pm != null && !pm.isInteractive()) return;
        lastQuery = System.currentTimeMillis() - 3000;
        handler.post(poll);
    }

    @Override
    public void onDestroy() {
        handler.removeCallbacks(poll);
        hideOverlay();
        if (screen != null) unregisterReceiver(screen);
        super.onDestroy();
    }

    /** Obbligatoria per un servizio che resta acceso: la meno invadente che c'è. */
    private Notification notification() {
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null) {
            NotificationChannel ch = new NotificationChannel(CHANNEL, "Pedaggio", NotificationManager.IMPORTANCE_MIN);
            ch.setShowBadge(false);
            nm.createNotificationChannel(ch);
        }
        Intent i = getPackageManager().getLaunchIntentForPackage(getPackageName());
        PendingIntent pi = i == null ? null
            : PendingIntent.getActivity(this, 19, i, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        return new Notification.Builder(this, CHANNEL)
            .setSmallIcon(StudyNotify.smallIcon(this))
            .setContentTitle("Pedaggio acceso")
            .setContentText("Si spegne in Impostazioni")
            .setContentIntent(pi)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .build();
    }

    private final Runnable poll = new Runnable() {
        @Override
        public void run() {
            try {
                check();
            } catch (Exception e) {
                // un controllo fallito non ferma il servizio
            }
            handler.postDelayed(this, POLL_MS);
        }
    };

    private void updateForeground() {
        UsageStatsManager usm = getSystemService(UsageStatsManager.class);
        if (usm == null) return;
        long now = System.currentTimeMillis();
        UsageEvents ev = usm.queryEvents(lastQuery - 1000, now);
        lastQuery = now;
        UsageEvents.Event e = new UsageEvents.Event();
        long last = 0;
        while (ev.hasNextEvent()) {
            ev.getNextEvent(e);
            if (e.getEventType() == UsageEvents.Event.ACTIVITY_RESUMED && e.getTimeStamp() >= last) {
                last = e.getTimeStamp();
                foreground = e.getPackageName();
            }
        }
    }

    private void check() {
        updateForeground();
        long now = System.currentTimeMillis();
        KeyguardManager km = getSystemService(KeyguardManager.class);
        boolean locked = km != null && km.isKeyguardLocked();
        // in concentrazione ci pensa già il blocco
        boolean focus = FocusService.enforcing(getSharedPreferences("focus_svc", Context.MODE_PRIVATE));
        if (locked || focus) {
            hideOverlay();
            return;
        }
        if (overlay != null) {
            // tornati alla schermata iniziale o in un'altra app: il riquadro non serve più
            if (!foreground.equals(asking)) hideOverlay();
            return;
        }
        if (foreground.equals(skip)) return;
        skip = "";
        SharedPreferences p = own();
        boolean toll = p.getStringSet("apps", new HashSet<>()).contains(foreground);
        if (toll && foreground.equals(passed)) {
            p.edit().putLong("seen." + foreground, now).apply();
            return;
        }
        passed = "";
        if (!toll) return;
        Calendar c = Calendar.getInstance();
        int day = (c.get(Calendar.DAY_OF_WEEK) + 5) % 7;
        int minute = c.get(Calendar.HOUR_OF_DAY) * 60 + c.get(Calendar.MINUTE);
        String today = c.get(Calendar.YEAR) + "-" + c.get(Calendar.DAY_OF_YEAR);
        int count = today.equals(p.getString("day", "")) ? p.getInt("count", 0) : 0;
        String r = p.getString("rest", "");
        int[] rest = new int[r == null ? 0 : r.length()];
        for (int i = 0; i < rest.length; i++) rest[i] = r.charAt(i) - '0';
        if (!TollPolicy.asks(true, day, minute, rest, count, p.getLong("seen." + foreground, 0), now)) {
            passed = foreground;
            return;
        }
        if (show(foreground)) p.edit().putString("day", today).putInt("count", count + 1).apply();
    }

    // ---------- riquadro ----------

    private int dp(float v) {
        return (int) TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, v, getResources().getDisplayMetrics());
    }

    private void hideOverlay() {
        handler.removeCallbacks(tick);
        if (overlay == null) return;
        try {
            getSystemService(WindowManager.class).removeView(overlay);
        } catch (Exception e) {
            // già tolto
        }
        overlay = null;
        asking = "";
    }

    private Button button(String text, int fill, int ink, View.OnClickListener l) {
        Button b = new Button(this);
        b.setText(text);
        b.setAllCaps(false);
        b.setTextColor(ink);
        b.setTextSize(TypedValue.COMPLEX_UNIT_SP, 16);
        b.setTypeface(Typeface.DEFAULT_BOLD);
        b.setStateListAnimator(null);
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(fill);
        bg.setCornerRadius(dp(28));
        b.setBackground(bg);
        b.setMinHeight(dp(56));
        b.setOnClickListener(l);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(56));
        lp.topMargin = dp(8);
        b.setLayoutParams(lp);
        return b;
    }

    private Button anyway;
    private int left;

    private final Runnable tick = new Runnable() {
        @Override
        public void run() {
            if (overlay == null || anyway == null) return;
            anyway.setText(left > 0 ? "Apri lo stesso · " + left : "Apri lo stesso");
            anyway.setEnabled(left <= 0);
            anyway.setAlpha(left > 0 ? 0.6f : 1f);
            if (left-- > 0) handler.postDelayed(this, 1000);
        }
    };

    private boolean show(String pkg) {
        PackageManager pm = getPackageManager();
        String name;
        try {
            name = pm.getApplicationLabel(pm.getApplicationInfo(pkg, 0)).toString();
        } catch (Exception e) {
            name = "Questa app";
        }
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setGravity(Gravity.CENTER);
        root.setBackgroundColor(0xF2111318);
        root.setPadding(dp(24), dp(48), dp(24), dp(48));
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        int w = Math.min(getResources().getDisplayMetrics().widthPixels - dp(48), dp(420));
        root.addView(box, new LinearLayout.LayoutParams(w, LinearLayout.LayoutParams.WRAP_CONTENT));

        TextView t = new TextView(this);
        t.setText(name + " può aspettare.");
        t.setTextColor(Color.WHITE);
        t.setTextSize(TypedValue.COMPLEX_UNIT_SP, 28);
        t.setTypeface(Typeface.DEFAULT_BOLD);
        t.setGravity(Gravity.CENTER);
        t.setPadding(0, 0, 0, dp(20));
        box.addView(t);

        box.addView(button("Non aprire", 0xFFA8C7FA, 0xFF062E6F, v -> {
            hideOverlay();
            skip = pkg;
            Intent h = new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            start(h);
        }));
        box.addView(button("3 domande", 0xFF2A2F3A, Color.WHITE, v -> {
            hideOverlay();
            skip = pkg;
            start(new Intent(this, MainActivity.class).setAction(StudyNotify.ACTION_PREFIX + "tre.0")
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        }));
        anyway = button("Apri lo stesso", 0x00000000, 0xFFC4C7C5, v -> {
            passed = pkg;
            own().edit().putLong("seen." + pkg, System.currentTimeMillis()).apply();
            hideOverlay();
        });
        box.addView(anyway);

        WindowManager.LayoutParams wp = new WindowManager.LayoutParams(
            WindowManager.LayoutParams.MATCH_PARENT, WindowManager.LayoutParams.MATCH_PARENT,
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE | WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN,
            PixelFormat.TRANSLUCENT);
        try {
            getSystemService(WindowManager.class).addView(root, wp);
        } catch (Exception e) {
            return false;
        }
        overlay = root;
        asking = pkg;
        left = TollPolicy.WAIT;
        tick.run();
        return true;
    }

    private void start(Intent i) {
        try {
            startActivity(i);
        } catch (Exception e) {
            // non permesso: resta dov'è
        }
    }
}
