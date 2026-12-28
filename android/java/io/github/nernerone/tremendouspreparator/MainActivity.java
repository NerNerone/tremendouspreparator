package io.github.nernerone.tremendouspreparator;

import android.Manifest;
import android.app.NativeActivity;
import android.app.NotificationManager;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Bundle;
import java.nio.charset.StandardCharsets;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * NativeActivity (UI in Rust/Slint) con in più il promemoria giornaliero:
 * chiede il permesso per le notifiche e riprogramma l'allarme ogni volta che
 * l'app va in secondo piano (così l'orario scelto in Impostazioni è sempre aggiornato).
 *
 * Pacchetto contenuti: il file scelto con il selettore (pickContentPack, chiamato da
 * Rust via JNI) o aperto con «Apri con Tremendous Preparator» viene copiato in
 * files/import/; la parte Rust lo trova lì, lo importa e lo cancella.
 */
public class MainActivity extends NativeActivity {

    private static final int PICK_PACK = 4242;
    private static final int PICK_PHOTO_USER = 4243;
    private static final int PICK_PHOTO_GROUP = 4244;
    private static final int PICK_FILE = 4245;
    private static final int SAVE_FILE = 4246;
    private static final int SAVE_TREE = 4247;
    /** file da salvare nella cartella scelta: righe «percorso\tnome\ttipo» */
    private String pendingFiles;
    /** file da salvare dove sceglie l'utente (selettore «Salva») */
    private String pendingSave;
    private BtLink bt;

    private BtLink bt() {
        if (bt == null) bt = new BtLink(this);
        return bt;
    }

    /**
     * Icone scure nella barra di stato quando sotto c'è un fondo chiaro (chiamato da Rust). Solo da
     * Android 15, dove la barra è trasparente sopra l'app: prima ha il colore scuro del sistema.
     */
    public void lightBars(final boolean light) {
        if (android.os.Build.VERSION.SDK_INT < 35) return;
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                android.view.WindowInsetsController c = getWindow().getInsetsController();
                if (c == null) return;
                int mask = android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS;
                c.setSystemBarsAppearance(light ? mask : 0, mask);
            }
        });
    }

    // Bluetooth tra telefoni vicini (chiamati da Rust via JNI, vedi BtLink)
    public void btListen() {
        bt().listen();
    }

    public void btScan() {
        bt().scan();
    }

    public void btConnect(String address) {
        bt().connect(address);
    }

    public void btSend(byte[] data) {
        bt().send(data);
    }

    public void btClose() {
        bt().close();
    }

    @Override
    protected void onCreate(Bundle state) {
        CrashLog.install(this);
        super.onCreate(state);
        Reminders.schedule(this);
        if (state == null) handleIntent(getIntent());
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        handleIntent(intent);
    }

    @Override
    protected void onResume() {
        super.onResume();
        // il servizio della concentrazione riparte se il sistema l'aveva fermato
        FocusService.ensure(this);
        // e il pedaggio: i permessi possono essere appena arrivati
        TollService.ensure(this);
        Reminders.dropOldChannels(this);
        // aperta l'app, il promemoria di oggi non serve più
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null) nm.cancel(Reminders.NOTIFICATION_ID);
    }

    @Override
    protected void onPause() {
        Reminders.schedule(this);
        Reminders.showGoals(this);
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        if (bt != null) bt.close();
        super.onDestroy();
    }

    /** Apre il selettore di file di sistema (chiamato dal thread Rust). */
    public void pickContentPack() {
        runOnUiThread(() -> {
            Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            i.setType("*/*");
            i.putExtra(Intent.EXTRA_MIME_TYPES, new String[] {"application/gzip", "application/x-gzip", "application/octet-stream", "application/json"});
            try {
                startActivityForResult(i, PICK_PACK);
            } catch (Exception e) {
                // resta il metodo «Apri con»
                android.widget.Toast.makeText(this, "Nessuna app per scegliere i file", android.widget.Toast.LENGTH_SHORT).show();
            }
        });
    }

    /** Selettore di un file qualsiasi per la pagina «Contenuti» (quiz, flashcard, libri, pacchetti). */
    public void pickContentFile() {
        runOnUiThread(() -> {
            Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            i.setType("*/*");
            try {
                startActivityForResult(i, PICK_FILE);
            } catch (Exception e) {
                android.widget.Toast.makeText(this, "Nessuna app per scegliere i file", android.widget.Toast.LENGTH_SHORT).show();
            }
        });
    }

    /** Salva un file dell'app dove sceglie l'utente; argomento «percorso\nnome proposto». */
    public void saveFile(String arg) {
        String[] parts = arg.split("\n", 2);
        if (parts.length < 2) return;
        runOnUiThread(() -> {
            // un salvataggio precedente rimasto a metà: il suo file temporaneo non serve più
            if (pendingSave != null && !pendingSave.equals(parts[0])) new File(pendingSave).delete();
            pendingSave = parts[0];
            String name = parts[1].toLowerCase(java.util.Locale.ROOT);
            String mime = name.endsWith(".gz") ? "application/gzip"
                    : name.endsWith(".json") ? "application/json"
                    : name.endsWith(".pdf") ? "application/pdf"
                    : "application/octet-stream";
            Intent i = new Intent(Intent.ACTION_CREATE_DOCUMENT);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            i.setType(mime);
            i.putExtra(Intent.EXTRA_TITLE, parts[1]);
            try {
                startActivityForResult(i, SAVE_FILE);
            } catch (Exception e) {
                new File(pendingSave).delete();
                pendingSave = null;
                android.widget.Toast.makeText(this, "Nessuna app per salvare i file", android.widget.Toast.LENGTH_SHORT).show();
            }
        });
    }

    /**
     * Salva più file dell'app in una cartella scelta dall'utente (per esempio le parti di un
     * PDF diviso); argomento: una riga «percorso\tnome\ttipo» per file.
     */
    private void dropPendingFiles(String list) {
        if (list == null) return;
        for (String line : list.split("\n")) {
            String[] f = line.split("\t");
            if (f.length >= 1 && !f[0].isEmpty()) {
                new File(f[0]).delete();
            }
        }
    }

    public void saveFilesToFolder(String arg) {
        runOnUiThread(() -> {
            if (pendingFiles != null && !pendingFiles.equals(arg)) {
                dropPendingFiles(pendingFiles);
            }
            pendingFiles = arg;
            Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);
            try {
                startActivityForResult(i, SAVE_TREE);
            } catch (Exception e) {
                dropPendingFiles(pendingFiles);
                pendingFiles = null;
                android.widget.Toast.makeText(this, "Nessuna app per salvare i file", android.widget.Toast.LENGTH_SHORT).show();
            }
        });
    }

    private void copyToTree(String list, Uri tree) {
        new Thread(() -> {
            int ok = 0;
            int all = 0;
            try {
                Uri parent = android.provider.DocumentsContract.buildDocumentUriUsingTree(tree,
                    android.provider.DocumentsContract.getTreeDocumentId(tree));
                for (String line : list.split("\n")) {
                    String[] f = line.split("\t");
                    if (f.length < 3) continue;
                    all++;
                    try {
                        Uri doc = android.provider.DocumentsContract.createDocument(getContentResolver(), parent, f[2], f[1]);
                        if (doc == null) continue;
                        try (InputStream in = new java.io.FileInputStream(f[0]);
                             OutputStream out = getContentResolver().openOutputStream(doc)) {
                            if (out == null) continue;
                            byte[] buf = new byte[1 << 16];
                            int n;
                            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
                            ok++;
                        }
                    } catch (Exception e) {
                        // questo file no, gli altri sì
                    }
                    new File(f[0]).delete();
                }
            } catch (Exception e) {
                // cartella non utilizzabile
            } finally {
                dropPendingFiles(list);
            }
            final String msg = ok == all ? ok + (ok == 1 ? " file salvato" : " file salvati")
                : "Salvati " + ok + " file su " + all;
            runOnUiThread(() -> android.widget.Toast.makeText(this, msg, android.widget.Toast.LENGTH_SHORT).show());
        }).start();
    }

    /** Apre il selettore di immagini: foto profilo ("user") o del gruppo ("group"). */
    public void pickPhoto(String kind) {
        runOnUiThread(() -> {
            Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            i.setType("image/*");
            try {
                startActivityForResult(i, "group".equals(kind) ? PICK_PHOTO_GROUP : PICK_PHOTO_USER);
            } catch (Exception e) {
                android.widget.Toast.makeText(this, "Nessuna app per scegliere i file", android.widget.Toast.LENGTH_SHORT).show();
            }
        });
    }

    /** Notifica fissa della sessione di studio (JSON dal lato Rust, vedi StudyNotify). */
    public void studyNotify(String json) {
        StudyNotify.show(this, json);
    }

    /** L'app ha ridisegnato il mezzo per le notifiche (armadietto cambiato). */
    public void notifyCar() {
        runOnUiThread(() -> {
            try {
                Reminders.refreshGoals(this);
            } catch (Exception e) {
                // resta la notifica di prima
            }
        });
    }

    /**
     * Permesso delle notifiche, chiesto quando servono (si comincia a studiare o si finisce un
     * quiz) e non al primo avvio: dopo due «no» Android non lo fa più chiedere.
     */
    public void askNotify() {
        runOnUiThread(() -> {
            if (android.os.Build.VERSION.SDK_INT >= 33
                    && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
                requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 1);
            }
        });
    }

    /** Notifica immediata (avvisi del gruppo di studio). */
    public void notifyNow(String text) {
        String[] parts = text.split("\n", 2);
        Reminders.notifyNow(this, parts[0], parts.length > 1 ? parts[1] : "");
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == SAVE_FILE && pendingSave != null
                && (resultCode != RESULT_OK || data == null || data.getData() == null)) {
            // salvataggio annullato: il file temporaneo (un backup può contenere chiavi) si cancella
            new File(pendingSave).delete();
            pendingSave = null;
            return;
        }
        if (requestCode == SAVE_TREE && pendingFiles != null
                && (resultCode != RESULT_OK || data == null || data.getData() == null)) {
            dropPendingFiles(pendingFiles);
            pendingFiles = null;
            return;
        }
        if (resultCode != RESULT_OK || data == null || data.getData() == null) return;
        if (requestCode == PICK_PACK) {
            receive(data.getData());
        } else if (requestCode == PICK_PHOTO_USER) {
            receive(data.getData(), "user", ".photo");
        } else if (requestCode == PICK_PHOTO_GROUP) {
            receive(data.getData(), "group", ".photo");
        } else if (requestCode == PICK_FILE) {
            receive(data.getData(), "file-" + System.currentTimeMillis() + "--" + displayName(data.getData()), "");
        } else if (requestCode == SAVE_FILE && pendingSave != null) {
            copyOut(pendingSave, data.getData());
            pendingSave = null;
        } else if (requestCode == SAVE_TREE && pendingFiles != null) {
            copyToTree(pendingFiles, data.getData());
            pendingFiles = null;
        }
    }

    private void handleIntent(Intent intent) {
        if (intent == null) return;
        String action = intent.getAction();
        if (action != null && action.startsWith(StudyNotify.ACTION_PREFIX)) {
            // pulsante delle notifiche: solo un verbo noto, che porta nell'app dove si decide
            if ((intent.getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0) return;
            String rest = action.substring(StudyNotify.ACTION_PREFIX.length());
            int dot = rest.indexOf('.');
            String verb = dot < 0 ? rest : rest.substring(0, dot);
            if (VERBS.contains(verb)) {
                saveAction(verb);
            }
            return;
        }
        Uri uri = null;
        if (Intent.ACTION_VIEW.equals(intent.getAction())) {
            uri = intent.getData();
            // invito a un gruppo di studio: verifica host e prefisso prima di passarlo a Rust per la conferma
            if (uri != null && "https".equalsIgnoreCase(uri.getScheme())) {
                String host = uri.getHost();
                String path = uri.getPath();
                if ("nernerone.github.io".equalsIgnoreCase(host)
                        && path != null && path.startsWith("/tremendouspreparator")) {
                    saveInvite(uri.toString());
                }
                return;
            }
        } else if (Intent.ACTION_SEND.equals(intent.getAction())) {
            uri = android.os.Build.VERSION.SDK_INT >= 33
                ? intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri.class)
                : legacyStream(intent);
        }
        // i file consegnati da altre app via intent vanno marcati come "intent-" per chiedere conferma
        if (uri != null && "content".equalsIgnoreCase(uri.getScheme())) {
            receive(uri, "intent", "");
        }
    }

    /** Quello che i pulsanti delle notifiche possono chiedere (`notify_action` in app/group.rs). */
    private static final java.util.List<String> VERBS = java.util.Arrays.asList(
        "studia", "box", "termina", "piano", "pausa", "obiettivo", "carte", "errori", "cinque", "tre");

    private void saveAction(String verb) {
        File dir = new File(getFilesDir(), "import");
        dir.mkdirs();
        String name = "notifica-" + System.currentTimeMillis() + ".action";
        File tmp = new File(dir, name + ".tmp");
        try (OutputStream out = new FileOutputStream(tmp)) {
            out.write(verb.getBytes(StandardCharsets.UTF_8));
        } catch (Exception e) {
            tmp.delete();
            return;
        }
        if (!tmp.renameTo(new File(dir, name))) tmp.delete();
    }

    private void saveInvite(String link) {
        File dir = new File(getFilesDir(), "import");
        dir.mkdirs();
        String name = "gruppo-" + System.currentTimeMillis() + ".invite";
        File tmp = new File(dir, name + ".tmp");
        try (OutputStream out = new FileOutputStream(tmp)) {
            out.write(link.getBytes(StandardCharsets.UTF_8));
        } catch (Exception e) {
            tmp.delete();
            return;
        }
        if (!tmp.renameTo(new File(dir, name))) tmp.delete();
    }

    /** Condivisione di sistema di un testo (invito al gruppo), chiamata da Rust via JNI. */
    /** Apre un indirizzo nel browser (segnalazione di un errore). */
    public void openUrl(String url) {
        if (url == null || (!url.startsWith("https://") && !url.startsWith("http://"))) return;
        runOnUiThread(() -> {
            try {
                startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            } catch (Exception e) {
                // nessun browser
            }
        });
    }

    public void shareText(String text) {
        runOnUiThread(() -> {
            Intent i = new Intent(Intent.ACTION_SEND);
            i.setType("text/plain");
            i.putExtra(Intent.EXTRA_TEXT, text);
            try {
                startActivity(Intent.createChooser(i, "Invita nel gruppo"));
            } catch (Exception e) {
                // nessuna app per condividere
            }
        });
    }

    /** Modalità concentrazione: fissa lo schermo sull'app mentre si studia (Android chiede conferma). */
    // ---------- modalità concentrazione (vedi FocusService) ----------

    /** Permessi e stato: {"usage":…, "overlay":…, "until":ms, "armed":…, "session":n, "pit_free":…, "allowed":[…]}. */
    public String focusState() {
        try {
            android.content.SharedPreferences p = FocusService.prefs(this);
            org.json.JSONObject j = new org.json.JSONObject();
            j.put("usage", FocusService.hasUsageAccess(this));
            j.put("restricted", FocusService.restrictedSettings(this));
            j.put("overlay", FocusService.hasOverlay(this));
            j.put("dnd_ok", FocusService.hasDndAccess(this));
            j.put("until", p.getLong("until", 0));
            j.put("armed", p.getBoolean("armed", false));
            j.put("session", p.getInt("session", 0));
            j.put("active", FocusService.enforcing(this));
            j.put("pit_free", p.getBoolean("pit_free", true));
            org.json.JSONArray a = new org.json.JSONArray();
            for (String s : p.getStringSet("allowed", new java.util.HashSet<>())) a.put(s);
            j.put("allowed", a);
            return j.toString();
        } catch (Exception e) {
            return "{}";
        }
    }

    /** App avviabili (tranne questa e quelle sempre permesse), con icona PNG 64 px in base64. */
    public String focusApps() {
        org.json.JSONArray out = new org.json.JSONArray();
        try {
            PackageManager pm = getPackageManager();
            Intent main = new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER);
            java.util.Set<String> always = FocusService.alwaysAllowed(this);
            java.util.Set<String> seen = new java.util.HashSet<>();
            int px = (int) (64 * getResources().getDisplayMetrics().density / 2);
            for (android.content.pm.ResolveInfo ri : pm.queryIntentActivities(main, 0)) {
                String pkg = ri.activityInfo.packageName;
                if (always.contains(pkg) || !seen.add(pkg)) continue;
                org.json.JSONObject j = new org.json.JSONObject();
                j.put("p", pkg);
                j.put("l", ri.loadLabel(pm).toString());
                try {
                    android.graphics.drawable.Drawable d = ri.loadIcon(pm);
                    android.graphics.Bitmap bm = android.graphics.Bitmap.createBitmap(px, px, android.graphics.Bitmap.Config.ARGB_8888);
                    android.graphics.Canvas cv = new android.graphics.Canvas(bm);
                    d.setBounds(0, 0, px, px);
                    d.draw(cv);
                    java.io.ByteArrayOutputStream bo = new java.io.ByteArrayOutputStream();
                    bm.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, bo);
                    j.put("i", android.util.Base64.encodeToString(bo.toByteArray(), android.util.Base64.NO_WRAP));
                } catch (Exception e) {
                    // senza icona
                }
                out.put(j);
            }
        } catch (Exception e) {
            // elenco vuoto
        }
        return out.toString();
    }

    /** Avvia o aggiorna la concentrazione: {"until":ms, "allowed":[…], "pit_free":…, "session":n}. */
    public void focusStart(String json) {
        try {
            org.json.JSONObject j = new org.json.JSONObject(json);
            java.util.Set<String> allowed = new java.util.HashSet<>();
            org.json.JSONArray a = j.optJSONArray("allowed");
            if (a != null) for (int i = 0; i < a.length(); i++) allowed.add(a.getString(i));
            FocusService.prefs(this).edit()
                .putLong("until", j.optLong("until", 0))
                // armato di base; non dopo «Termina» (l'app lo dice: «+15′» non deve riarmare)
                .putBoolean("armed", j.optBoolean("armed", true))
                .putBoolean("used", true)
                // lo stato vero della sessione (in pista o ai box) lo manda l'app: allungare il
                // blocco o cambiare l'interruttore dei box non deve rimettere in pista chi è ai box
                .putInt("session", j.optInt("session", FocusPolicy.STUDYING))
                .putBoolean("pit_free", j.optBoolean("pit_free", true))
                .putBoolean("dnd", j.optBoolean("dnd", false))
                .putStringSet("allowed", allowed)
                .apply();
            FocusService.ensure(this);
        } catch (Exception e) {
            // dati non validi
        }
    }

    /** Stato della sessione di studio ("0" ferma, "1" in pista, "2" pit stop): «Termina» disarma. */
    public void focusSession(String state) {
        int s;
        try {
            s = Integer.parseInt(state);
        } catch (Exception e) {
            return;
        }
        android.content.SharedPreferences.Editor ed = FocusService.prefs(this).edit().putInt("session", s);
        if (s == FocusPolicy.IDLE) ed.putBoolean("armed", false);
        ed.apply();
        FocusService.ensure(this);
    }

    /** Interruzione forzata dall'app (il malus lo applica Rust): fine del blocco, telefono libero. */
    public void focusBreak() {
        FocusService.prefs(this).edit().putLong("until", 0).putBoolean("armed", false).apply();
        FocusService.ensure(this);
    }

    /** Apre le impostazioni di un permesso: "usage", "overlay", "dnd" o "appinfo" (impostazioni limitate). */
    public void focusPermission(String kind) {
        runOnUiThread(() -> {
            Intent i;
            Uri pkg = Uri.parse("package:" + getPackageName());
            if ("usage".equals(kind)) {
                i = new Intent(android.provider.Settings.ACTION_USAGE_ACCESS_SETTINGS, pkg);
            } else if ("overlay".equals(kind)) {
                i = new Intent(android.provider.Settings.ACTION_MANAGE_OVERLAY_PERMISSION, pkg);
            } else if ("dnd".equals(kind)) {
                i = new Intent(android.provider.Settings.ACTION_NOTIFICATION_POLICY_ACCESS_SETTINGS);
            } else {
                i = new Intent(android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS, pkg);
            }
            try {
                startActivity(i);
            } catch (Exception e) {
                try {
                    // alcuni telefoni non accettano il pacchetto nell'indirizzo
                    startActivity(new Intent(i.getAction()));
                } catch (Exception e2) {
                    // nessuna schermata
                }
            }
        });
    }

    /** Pedaggio: {"on":…, "apps":[…], "rest":[…]} (vedi TollService). */
    public void tollSet(String json) {
        runOnUiThread(() -> TollService.set(this, json));
    }

    /** Apre un'app permessa (dal lanciatore dentro l'app). */
    public void launchApp(String pkg) {
        runOnUiThread(() -> FocusService.launch(this, pkg));
    }

    /** Apre il telefono (chiamate e numeri d'emergenza sono sempre possibili). */
    public void dialPhone() {
        runOnUiThread(() -> FocusService.dial(this));
    }

    /**
     * Colori di sistema (Material You): 5 tavolozze × 13 tonalità (accent1..3, neutral1..2;
     * 0, 10, 50, 100 … 900, 1000), lette da Rust per il tema e la monoposto.
     */
    @SuppressWarnings("deprecation")
    private static Uri legacyStream(Intent intent) {
        return intent.getParcelableExtra(Intent.EXTRA_STREAM);
    }

    public int[] systemTones() {
        // i colori di sistema (Material You) ci sono da Android 12
        if (android.os.Build.VERSION.SDK_INT < 31) return new int[0];
        int[][] ids = {
            {android.R.color.system_accent1_0, android.R.color.system_accent1_10, android.R.color.system_accent1_50,
             android.R.color.system_accent1_100, android.R.color.system_accent1_200, android.R.color.system_accent1_300,
             android.R.color.system_accent1_400, android.R.color.system_accent1_500, android.R.color.system_accent1_600,
             android.R.color.system_accent1_700, android.R.color.system_accent1_800, android.R.color.system_accent1_900,
             android.R.color.system_accent1_1000},
            {android.R.color.system_accent2_0, android.R.color.system_accent2_10, android.R.color.system_accent2_50,
             android.R.color.system_accent2_100, android.R.color.system_accent2_200, android.R.color.system_accent2_300,
             android.R.color.system_accent2_400, android.R.color.system_accent2_500, android.R.color.system_accent2_600,
             android.R.color.system_accent2_700, android.R.color.system_accent2_800, android.R.color.system_accent2_900,
             android.R.color.system_accent2_1000},
            {android.R.color.system_accent3_0, android.R.color.system_accent3_10, android.R.color.system_accent3_50,
             android.R.color.system_accent3_100, android.R.color.system_accent3_200, android.R.color.system_accent3_300,
             android.R.color.system_accent3_400, android.R.color.system_accent3_500, android.R.color.system_accent3_600,
             android.R.color.system_accent3_700, android.R.color.system_accent3_800, android.R.color.system_accent3_900,
             android.R.color.system_accent3_1000},
            {android.R.color.system_neutral1_0, android.R.color.system_neutral1_10, android.R.color.system_neutral1_50,
             android.R.color.system_neutral1_100, android.R.color.system_neutral1_200, android.R.color.system_neutral1_300,
             android.R.color.system_neutral1_400, android.R.color.system_neutral1_500, android.R.color.system_neutral1_600,
             android.R.color.system_neutral1_700, android.R.color.system_neutral1_800, android.R.color.system_neutral1_900,
             android.R.color.system_neutral1_1000},
            {android.R.color.system_neutral2_0, android.R.color.system_neutral2_10, android.R.color.system_neutral2_50,
             android.R.color.system_neutral2_100, android.R.color.system_neutral2_200, android.R.color.system_neutral2_300,
             android.R.color.system_neutral2_400, android.R.color.system_neutral2_500, android.R.color.system_neutral2_600,
             android.R.color.system_neutral2_700, android.R.color.system_neutral2_800, android.R.color.system_neutral2_900,
             android.R.color.system_neutral2_1000},
        };
        int[] out = new int[65];
        try {
            for (int p = 0; p < 5; p++) {
                for (int t = 0; t < 13; t++) out[p * 13 + t] = getResources().getColor(ids[p][t], null);
            }
        } catch (Exception e) {
            return new int[0];
        }
        return out;
    }

    /** Copia il file in files/import/ (prima .tmp, poi rinomina: Rust non legge mai a metà). */
    private void receive(Uri uri) {
        receive(uri, "pack", ".json.gz");
    }

    /** Nome del file scelto (per riconoscerne il tipo), ridotto a caratteri sicuri. */
    private String displayName(Uri uri) {
        String name = "file";
        try (android.database.Cursor c = getContentResolver().query(uri,
                new String[] {android.provider.OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst() && !c.isNull(0)) name = c.getString(0);
        } catch (Exception e) {
            // nome non disponibile
        }
        String clean = name.replaceAll("[^\\p{L}\\p{N}._ -]", "_").replace("..", "_").replaceAll("^\\.+", "");
        if (clean.isEmpty()) return "file";
        if (clean.getBytes(StandardCharsets.UTF_8).length <= 160) return clean;
        int dot = clean.lastIndexOf('.');
        String ext = (dot > 0 && dot < clean.length() - 1 && clean.length() - dot <= 16) ? clean.substring(dot) : "";
        String stem = ext.isEmpty() ? clean : clean.substring(0, dot);
        int maxStem = Math.max(1, 160 - ext.getBytes(StandardCharsets.UTF_8).length);
        int end = stem.length();
        while (end > 0 && stem.substring(0, end).getBytes(StandardCharsets.UTF_8).length > maxStem) {
            end = stem.offsetByCodePoints(end, -1);
        }
        String out = stem.substring(0, end) + ext;
        return out.isEmpty() ? "file" : out;
    }

    /** Copia un file dell'app nel documento scelto dall'utente. */
    private void copyOut(String path, Uri uri) {
        new Thread(() -> {
            try (InputStream in = new java.io.FileInputStream(path);
                 OutputStream out = getContentResolver().openOutputStream(uri, "wt")) {
                if (out == null) throw new java.io.IOException("destinazione non scrivibile");
                byte[] buf = new byte[1 << 16];
                int n;
                while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
                runOnUiThread(() -> android.widget.Toast.makeText(this, "File salvato", android.widget.Toast.LENGTH_SHORT).show());
            } catch (Exception e) {
                runOnUiThread(() -> android.widget.Toast.makeText(this, "Salvataggio non riuscito", android.widget.Toast.LENGTH_SHORT).show());
            }
            new File(path).delete();
        }).start();
    }

    private void receive(Uri uri, String prefix, String ext) {
        if (uri == null || "file".equalsIgnoreCase(uri.getScheme())) return;
        final File dir = new File(getFilesDir(), "import");
        new Thread(() -> {
            try {
                // blocca URI che puntano alla cartella privata dell'app
                String rawPath = uri.getPath();
                if (rawPath != null) {
                    String dataDir = getApplicationInfo().dataDir;
                    String filesDir = getFilesDir().getCanonicalPath();
                    String canon = new File(rawPath).getCanonicalPath();
                    if ((dataDir != null && canon.startsWith(dataDir)) || canon.startsWith(filesDir)) {
                        return;
                    }
                }
            } catch (Exception ignored) {
                // URI content:// non locale: ok
            }
            dir.mkdirs();
            // i file scelti in «Contenuti» hanno già nome e ora nel prefisso
            File dst = new File(dir, prefix.startsWith("file-") ? prefix : prefix + "-" + System.currentTimeMillis() + ext);
            File tmp = new File(dir, dst.getName() + ".tmp");
            try (InputStream in = getContentResolver().openInputStream(uri);
                 OutputStream out = new FileOutputStream(tmp)) {
                if (in == null) return;
                byte[] buf = new byte[1 << 16];
                long total = 0;
                int n;
                while ((n = in.read(buf)) > 0) {
                    total += n;
                    if (total > (256L << 20)) throw new java.io.IOException("file troppo grande");
                    out.write(buf, 0, n);
                }
            } catch (Exception e) {
                tmp.delete();
                runOnUiThread(() -> android.widget.Toast.makeText(this, "Impossibile importare il file", android.widget.Toast.LENGTH_SHORT).show());
                return;
            }
            if (!tmp.renameTo(dst)) tmp.delete();
        }).start();
    }
}
